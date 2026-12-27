//! Fuzzy matching operations (`Table.FuzzyNestedJoin`, `Table.FuzzyJoin`,
//! `Table.FuzzyGroup`, `Table.AddFuzzyClusterColumn`) built on
//! [`crate::mechanics::fuzzy`] with typo edit-distance penalties.

use std::collections::HashMap;
use std::sync::Arc;

use super::Builder;
use super::args::{arg, func_arg, list_arg, req_list, req_table, req_text};
use super::missing_column;
use super::table::{build, columns_of, table_value};
use super::table_ops::{Column, JoinKind, column_name, column_type, key_columns, null_cell};
use crate::constants::{
    CONTAINMENT_BIAS, EDIT_THRESHOLD, MAX_EDIT_RULES_PER_TOKEN, STATIC_TRANSFORMATION_PENALTY,
};
use crate::eval::interp::{Interp, convert_error};
use crate::mechanics::fuzzy::{Index, Options, tokenize};
use crate::merror::MError;
use crate::value::format::value_to_text;
use crate::value::ops::Forcer;
use crate::value::{Lazy, TableValue, TypeValue, Value};

pub(super) fn register(b: &mut Builder) {
    b.func(
        "Table.FuzzyNestedJoin",
        &[
            "table1",
            "key1",
            "table2",
            "key2",
            "newColumnName",
            "?joinKind",
            "?joinOptions",
        ],
        fuzzy_nested_join,
    );
    b.func(
        "Table.FuzzyJoin",
        &[
            "table1",
            "key1",
            "table2",
            "key2",
            "?joinKind",
            "?joinOptions",
        ],
        fuzzy_join,
    );
    b.func(
        "Table.FuzzyGroup",
        &["table", "key", "aggregatedColumns", "?options"],
        fuzzy_group,
    );
    b.func(
        "Table.AddFuzzyClusterColumn",
        &["table", "columnName", "newColumnName", "?options"],
        add_fuzzy_cluster_column,
    );
}

#[derive(Debug, Clone)]
struct FuzzyConfig {
    threshold: f64,
    ignore_case: bool,
    ignore_space: bool,
    number_of_matches: Option<usize>,
    similarity_column_name: Option<String>,
    transformations: Vec<(String, String)>,
}

impl Default for FuzzyConfig {
    fn default() -> Self {
        Self {
            threshold: crate::constants::FUZZY_THRESHOLD,
            ignore_case: crate::constants::FUZZY_IGNORE_CASE,
            ignore_space: crate::constants::FUZZY_IGNORE_SPACE,
            number_of_matches: None,
            similarity_column_name: None,
            transformations: Vec::new(),
        }
    }
}

impl FuzzyConfig {
    fn to_mechanics_options(&self) -> Options {
        Options {
            threshold: self.threshold,
            ignore_case: self.ignore_case,
            ignore_space: self.ignore_space,
            number_of_matches: self.number_of_matches.unwrap_or(usize::MAX),
            transformations: self.transformations.clone(),
        }
    }
}

fn parse_fuzzy_options(it: &Interp, v: &Value) -> Result<FuzzyConfig, MError> {
    let mut cfg = FuzzyConfig::default();
    let rec = match v.plain() {
        Value::Null => return Ok(cfg),
        Value::Record(r) => r,
        other => return Err(convert_error(other, "Record")),
    };

    if let Some(slot) = rec.get("Threshold") {
        let tv = it.force_slot(slot)?;
        if !tv.is_null() {
            let n = tv.as_number().ok_or_else(|| convert_error(&tv, "Number"))?;
            if !(0.0..=1.0).contains(&n) || n.is_nan() {
                return Err(MError::expression(
                    "Threshold must be a number between 0.0 and 1.0.",
                ));
            }
            cfg.threshold = n;
        }
    }
    if let Some(slot) = rec.get("IgnoreCase") {
        let bv = it.force_slot(slot)?;
        if !bv.is_null() {
            cfg.ignore_case = bv
                .as_logical()
                .ok_or_else(|| convert_error(&bv, "Logical"))?;
        }
    }
    if let Some(slot) = rec.get("IgnoreSpace") {
        let bv = it.force_slot(slot)?;
        if !bv.is_null() {
            cfg.ignore_space = bv
                .as_logical()
                .ok_or_else(|| convert_error(&bv, "Logical"))?;
        }
    }
    if let Some(slot) = rec.get("NumberOfMatches") {
        let nv = it.force_slot(slot)?;
        if !nv.is_null() {
            let n = nv.as_number().ok_or_else(|| convert_error(&nv, "Number"))?;
            if n.fract() != 0.0 || n < 1.0 {
                return Err(MError::expression(
                    "NumberOfMatches must be a positive integer.",
                ));
            }
            cfg.number_of_matches = Some(n as usize);
        }
    }
    if let Some(slot) = rec.get("SimilarityColumnName") {
        let sv = it.force_slot(slot)?;
        if !sv.is_null() {
            let s = sv.as_text().ok_or_else(|| convert_error(&sv, "Text"))?;
            if !s.is_empty() {
                cfg.similarity_column_name = Some(s.to_owned());
            }
        }
    }
    if let Some(slot) = rec.get("Culture") {
        let cv = it.force_slot(slot)?;
        if let Some(tag) = cv.as_text() {
            let _ = crate::culture::lookup_culture(Some(tag))?;
        }
    }
    if let Some(slot) = rec.get("TransformationTable") {
        let tv = it.force_slot(slot)?;
        if !tv.is_null() {
            let trans = tv.as_table().ok_or_else(|| convert_error(&tv, "Table"))?;
            let from_idx = trans.column_index("From").ok_or_else(|| {
                MError::expression("TransformationTable must contain 'From' and 'To' text columns.")
            })?;
            let to_idx = trans.column_index("To").ok_or_else(|| {
                MError::expression("TransformationTable must contain 'From' and 'To' text columns.")
            })?;
            for r in 0..trans.row_count() {
                it.tick()?;
                let f = trans
                    .cell(r, from_idx)
                    .map(|s| it.force_slot(s))
                    .transpose()?
                    .unwrap_or(Value::Null);
                let t = trans
                    .cell(r, to_idx)
                    .map(|s| it.force_slot(s))
                    .transpose()?
                    .unwrap_or(Value::Null);
                let (Some(fs), Some(ts)) = (f.as_text(), t.as_text()) else {
                    return Err(MError::expression(
                        "TransformationTable 'From' and 'To' columns must contain text.",
                    ));
                };
                cfg.transformations.push((fs.to_owned(), ts.to_owned()));
            }
        }
    }
    Ok(cfg)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    if ac.is_empty() {
        return bc.len();
    }
    if bc.is_empty() {
        return ac.len();
    }
    let mut prev: Vec<usize> = (0..=bc.len()).collect();
    let mut curr = vec![0usize; bc.len() + 1];
    for (i, &ca) in ac.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bc.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bc.len()]
}

fn directional_similarity_with_typos(left: &str, right: &str, idx: &Index, o: &Options) -> f64 {
    let mut l = tokenize(left, o);
    let r = tokenize(right, o);
    let mut penalty = 0.0;

    for (from, to) in &o.transformations {
        let f = tokenize(from, o).concat();
        let t = tokenize(to, o).concat();
        for tok in &mut l {
            if *tok == f && r.contains(&t) {
                *tok = t.clone();
                penalty += idx.weight(&t) * STATIC_TRANSFORMATION_PENALTY;
            }
        }
    }
    if l.is_empty() && r.is_empty() {
        return 1.0;
    }
    if l.is_empty() || r.is_empty() {
        return 0.0;
    }

    // Typo edit-distance matching for tokens not matched exactly or via transformation table.
    let mut matched_l = Vec::new();
    let mut edit_rules_used = 0usize;
    for tok in &l {
        if r.contains(tok) {
            matched_l.push(tok.clone());
            continue;
        }
        if edit_rules_used >= MAX_EDIT_RULES_PER_TOKEN {
            continue;
        }
        let mut best: Option<(String, f64, f64)> = None;
        for rtok in &r {
            let max_len = tok.chars().count().max(rtok.chars().count());
            if max_len == 0 {
                continue;
            }
            let dist = levenshtein(tok, rtok);
            let edit_sim = 1.0 - (dist as f64 / max_len as f64);
            if edit_sim >= EDIT_THRESHOLD {
                let d_norm = dist as f64 / max_len as f64;
                let first_diff = tok.chars().next() != rtok.chars().next();
                let p = 1.0 + if first_diff { 3.0 } else { 0.0 };
                let pen = idx.weight(rtok) * ((2.0_f64.powf(d_norm * p) - 1.0) / 2.0_f64.powf(p));
                if best.as_ref().is_none_or(|b| edit_sim > b.1) {
                    best = Some((rtok.clone(), edit_sim, pen));
                }
            }
        }
        if let Some((rtok, _, pen)) = best {
            matched_l.push(rtok);
            penalty += pen;
            edit_rules_used += 1;
        }
    }

    let ws = |v: &[String]| -> f64 { v.iter().map(|t| idx.weight(t)).sum() };
    let mut union = l.clone();
    for t in &r {
        if !union.contains(t) {
            union.push(t.clone());
        }
    }
    let wi = ws(&matched_l);
    let jacc = (wi / (ws(&union) + penalty)).clamp(0.0, 1.0);
    let cont = (wi / (ws(&l) + penalty)).clamp(0.0, 1.0);
    (CONTAINMENT_BIAS * cont + (1.0 - CONTAINMENT_BIAS) * jacc).clamp(0.0, 1.0)
}

/// Symmetric fuzzy similarity (`max(sim(L, R), sim(R, L))`).
fn symmetric_similarity(left: &str, right: &str, idx: &Index, o: &Options) -> f64 {
    directional_similarity_with_typos(left, right, idx, o)
        .max(directional_similarity_with_typos(right, left, idx, o))
}

fn row_key_text(it: &Interp, t: &TableValue, row: usize, cols: &[usize]) -> Result<String, MError> {
    let mut parts = Vec::with_capacity(cols.len());
    for &c in cols {
        let val = t
            .cell(row, c)
            .map(|s| it.force_slot(s))
            .transpose()?
            .unwrap_or(Value::Null);
        parts.push(value_to_text(&val).unwrap_or_default());
    }
    Ok(parts.join(" "))
}

fn fuzzy_nested_join(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let left = req_table(args, 0)?;
    let k1 = key_columns(it, left, arg(args, 1))?;
    let right = req_table(args, 2)?;
    let k2 = key_columns(it, right, arg(args, 3))?;
    if k1.len() != k2.len() {
        return Err(MError::expression(
            "Both key lists must have the same number of columns.",
        ));
    }
    let new_col = req_text(args, 4)?;
    if left.column_index(new_col).is_some() {
        return Err(MError::expression(format!(
            "The column '{new_col}' already exists in the table."
        )));
    }
    let kind = JoinKind::from_arg(arg(args, 5), JoinKind::LeftOuter)?;
    if matches!(kind, JoinKind::RightAnti | JoinKind::FullOuter) {
        // Supported for exact joins; Desktop restricts some fuzzy join kinds or supports Left/Inner/Right/Full.
    }
    let cfg = parse_fuzzy_options(it, arg(args, 6))?;
    let mech_opts = cfg.to_mechanics_options();

    let mut left_keys = Vec::with_capacity(left.row_count());
    for r in 0..left.row_count() {
        it.tick()?;
        left_keys.push(row_key_text(it, left, r, &k1)?);
    }
    let mut right_keys = Vec::with_capacity(right.row_count());
    for r in 0..right.row_count() {
        it.tick()?;
        right_keys.push(row_key_text(it, right, r, &k2)?);
    }

    let ref_strs: Vec<&str> = right_keys.iter().map(String::as_str).collect();
    let idx = Index::new(&ref_strs, &mech_opts);

    let mut nested_cells: Vec<Lazy> = Vec::with_capacity(left.row_count());
    let mut keep_left_rows = Vec::new();
    let mut right_matched = vec![false; right.row_count()];

    for (lr, lk) in left_keys.iter().enumerate() {
        it.tick()?;
        let mut hits: Vec<(usize, f64)> = right_keys
            .iter()
            .enumerate()
            .filter_map(|(rr, rk)| {
                let sim = symmetric_similarity(lk, rk, &idx, &mech_opts);
                (sim >= cfg.threshold).then_some((rr, sim))
            })
            .collect();
        hits.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
        if let Some(limit) = cfg.number_of_matches {
            hits.truncate(limit);
        }

        for &(rr, _) in &hits {
            if let Some(flag) = right_matched.get_mut(rr) {
                *flag = true;
            }
        }

        let include_left = match kind {
            JoinKind::Inner | JoinKind::LeftSemi | JoinKind::RightSemi => !hits.is_empty(),
            JoinKind::LeftAnti => hits.is_empty(),
            JoinKind::RightAnti => false,
            JoinKind::LeftOuter | JoinKind::RightOuter | JoinKind::FullOuter => true,
        };
        if !include_left {
            continue;
        }
        keep_left_rows.push(lr);
        let match_indices: Vec<usize> = hits.iter().map(|&(rr, _)| rr).collect();
        let mut sub = right.take_rows(&match_indices);
        if let Some(sim_col) = &cfg.similarity_column_name {
            let mut cols = columns_of(&sub);
            let sim_cells: Vec<Lazy> = hits
                .iter()
                .map(|&(_, s)| Lazy::Value(Value::Number(s)))
                .collect();
            cols.push((
                Arc::<str>::from(sim_col.as_str()),
                TypeValue::primitive(crate::ast::PrimitiveType::Number),
                Arc::new(sim_cells),
            ));
            sub = build(it, cols)?;
        }
        nested_cells.push(Lazy::Value(Value::Table(sub)));
    }

    let mut cols: Vec<Column> = Vec::with_capacity(left.column_count() + 1);
    for c in 0..left.column_count() {
        let cells: Vec<Lazy> = keep_left_rows
            .iter()
            .map(|&r| left.cell(r, c).cloned().unwrap_or_else(null_cell))
            .collect();
        cols.push((column_name(left, c), column_type(left, c), Arc::new(cells)));
    }
    cols.push((
        Arc::<str>::from(new_col),
        TypeValue::primitive(crate::ast::PrimitiveType::Table),
        Arc::new(nested_cells),
    ));

    if matches!(
        kind,
        JoinKind::RightOuter | JoinKind::FullOuter | JoinKind::RightAnti
    ) {
        let unmatched_right: Vec<usize> = right_matched
            .iter()
            .enumerate()
            .filter_map(|(rr, &m)| (!m).then_some(rr))
            .collect();
        for rr in unmatched_right {
            for col in cols.iter_mut().take(left.column_count()) {
                Arc::make_mut(&mut col.2).push(null_cell());
            }
            let sub = right.take_rows(&[rr]);
            Arc::make_mut(&mut cols[left.column_count()].2).push(Lazy::Value(Value::Table(sub)));
        }
    }

    table_value(build(it, cols)?)
}

fn fuzzy_join(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _left = req_table(args, 0)?;
    let right = req_table(args, 2)?;
    let tmp_col = "__fuzzy_join_nested__";
    let nested_args = [
        arg(args, 0).clone(),
        arg(args, 1).clone(),
        arg(args, 2).clone(),
        arg(args, 3).clone(),
        Value::text(tmp_col),
        arg(args, 4).clone(),
        arg(args, 5).clone(),
    ];
    let nested = fuzzy_nested_join(it, &nested_args)?;
    let Value::Table(nt) = nested else {
        return Ok(nested);
    };
    let expand_cols: Vec<String> = right.column_names().iter().map(|s| s.to_string()).collect();
    let expand_list = Value::list(expand_cols.iter().map(|s| Value::text(s.as_str())));
    let expand_args = [Value::Table(nt), Value::text(tmp_col), expand_list];
    super::table_ops::expand_table_column(it, &expand_args)
}

fn fuzzy_group(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let t = req_table(args, 0)?;
    let key_cols = key_columns(it, t, arg(args, 1))?;
    let agg_specs = req_list(args, 2)?;
    let cfg = parse_fuzzy_options(it, arg(args, 3))?;
    let mech_opts = cfg.to_mechanics_options();

    let mut row_keys = Vec::with_capacity(t.row_count());
    for r in 0..t.row_count() {
        it.tick()?;
        row_keys.push(row_key_text(it, t, r, &key_cols)?);
    }
    let ref_strs: Vec<&str> = row_keys.iter().map(String::as_str).collect();
    let idx = Index::new(&ref_strs, &mech_opts);

    // Greedy clustering: each unassigned row starts a cluster and absorbs matching rows.
    let mut assigned = vec![false; t.row_count()];
    let mut clusters: Vec<(usize, Vec<usize>)> = Vec::new();
    for i in 0..t.row_count() {
        it.tick()?;
        if assigned[i] {
            continue;
        }
        assigned[i] = true;
        let mut members = vec![i];
        for j in (i + 1)..t.row_count() {
            if !assigned[j]
                && symmetric_similarity(&row_keys[i], &row_keys[j], &idx, &mech_opts)
                    >= cfg.threshold
            {
                assigned[j] = true;
                members.push(j);
            }
        }
        clusters.push((i, members));
    }

    let mut aggregates: Vec<(Arc<str>, crate::value::FunctionValue, TypeValue)> = Vec::new();
    for spec in super::args::items(it, agg_specs)? {
        let spec_list = spec.as_list().ok_or_else(|| convert_error(&spec, "List"))?;
        let items = super::args::items(it, spec_list)?;
        if items.len() < 2 {
            return Err(MError::expression(
                "Table.FuzzyGroup expects {columnName, selector, ?type} pairs.",
            ));
        }
        let name = items[0]
            .as_text()
            .ok_or_else(|| convert_error(&items[0], "Text"))?;
        let fn_val = items[1]
            .as_function()
            .ok_or_else(|| convert_error(&items[1], "Function"))?
            .clone();
        let ty = items
            .get(2)
            .and_then(|v| v.as_type().cloned())
            .unwrap_or_else(TypeValue::any);
        aggregates.push((Arc::<str>::from(name), fn_val, ty));
    }

    let mut cols: Vec<Column> = Vec::with_capacity(key_cols.len() + aggregates.len());
    for &kc in &key_cols {
        let cells: Vec<Lazy> = clusters
            .iter()
            .map(|(rep, _)| t.cell(*rep, kc).cloned().unwrap_or_else(null_cell))
            .collect();
        cols.push((column_name(t, kc), column_type(t, kc), Arc::new(cells)));
    }
    for (name, f, ty) in aggregates {
        let mut cells = Vec::with_capacity(clusters.len());
        for (_, rows) in &clusters {
            it.tick()?;
            let sub = t.take_rows(rows);
            let res = it.call(&f, &[Value::Table(sub)])?;
            cells.push(Lazy::Value(res));
        }
        cols.push((name, ty, Arc::new(cells)));
    }
    table_value(build(it, cols)?)
}

fn add_fuzzy_cluster_column(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let t = req_table(args, 0)?;
    let col_name = req_text(args, 1)?;
    let ci = t
        .column_index(col_name)
        .ok_or_else(|| missing_column(col_name))?;
    let new_col = req_text(args, 2)?;
    if t.column_index(new_col).is_some() {
        return Err(MError::expression(format!(
            "The column '{new_col}' already exists in the table."
        )));
    }
    let cfg = parse_fuzzy_options(it, arg(args, 3))?;
    let mech_opts = cfg.to_mechanics_options();

    let mut texts = Vec::with_capacity(t.row_count());
    let mut freq: HashMap<String, usize> = HashMap::new();
    for r in 0..t.row_count() {
        it.tick()?;
        let val = t
            .cell(r, ci)
            .map(|s| it.force_slot(s))
            .transpose()?
            .unwrap_or(Value::Null);
        let s = value_to_text(&val).unwrap_or_default();
        *freq.entry(s.clone()).or_insert(0) += 1;
        texts.push(s);
    }
    let ref_strs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let idx = Index::new(&ref_strs, &mech_opts);

    // Pick highest-frequency representative for each cluster.
    let mut order: Vec<usize> = (0..texts.len()).collect();
    order.sort_by(|&a, &b| {
        freq.get(&texts[b])
            .cmp(&freq.get(&texts[a]))
            .then(a.cmp(&b))
    });
    let mut rep_for_row = vec![None::<usize>; texts.len()];
    for &i in &order {
        it.tick()?;
        if rep_for_row[i].is_some() {
            continue;
        }
        rep_for_row[i] = Some(i);
        for j in 0..texts.len() {
            if rep_for_row[j].is_none()
                && symmetric_similarity(&texts[i], &texts[j], &idx, &mech_opts) >= cfg.threshold
            {
                rep_for_row[j] = Some(i);
            }
        }
    }

    let mut cols = columns_of(t);
    let cluster_cells: Vec<Lazy> = rep_for_row
        .into_iter()
        .map(|rep| {
            rep.and_then(|r| t.cell(r, ci).cloned())
                .unwrap_or_else(null_cell)
        })
        .collect();
    cols.push((
        Arc::<str>::from(new_col),
        column_type(t, ci),
        Arc::new(cluster_cells),
    ));
    let _ = list_arg;
    let _ = func_arg;
    table_value(build(it, cols)?)
}
