//! Power Query Editor helpers: `let`-step parsing, step preview, column
//! profiling (quality & distribution), and structured M transformations.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use pbi_m::{Engine, EvalOptions, ExprKind, Value};
use serde::{Deserialize, Serialize};

use crate::error::SessionError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqStep {
    pub name: String,
    pub formula: String,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqColumnInfo {
    pub name: String,
    pub data_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqValueCount {
    pub value: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqColumnProfile {
    pub name: String,
    pub data_type: String,
    pub total_rows: usize,
    pub valid_count: usize,
    pub error_count: usize,
    pub empty_count: usize,
    pub distinct_count: usize,
    pub unique_count: usize,
    pub min: Option<String>,
    pub max: Option<String>,
    pub average: Option<f64>,
    pub top_values: Vec<PqValueCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqPreview {
    pub value_kind: String,
    pub columns: Vec<PqColumnInfo>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub total_rows_seen: usize,
    pub truncated: bool,
    pub profiles: Vec<PqColumnProfile>,
    pub scalar_text: Option<String>,
    pub evaluated_m: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PqTransform {
    PromoteHeaders,
    DemoteHeaders,
    ChangeType {
        column: String,
        m_type: String,
    },
    RenameColumn {
        old_name: String,
        new_name: String,
    },
    RemoveColumns {
        columns: Vec<String>,
    },
    KeepColumns {
        columns: Vec<String>,
    },
    KeepTopRows {
        count: usize,
    },
    RemoveTopRows {
        count: usize,
    },
    RemoveDuplicates {
        columns: Vec<String>,
    },
    SortRows {
        column: String,
        descending: bool,
    },
    FilterNotNull {
        column: String,
    },
    FilterEquals {
        column: String,
        value: String,
        is_number: bool,
    },
    ReplaceValue {
        column: String,
        old_value: String,
        new_value: String,
    },
    TrimText {
        column: String,
    },
    UpperText {
        column: String,
    },
    LowerText {
        column: String,
    },
    SplitColumn {
        column: String,
        delimiter: String,
        parts: usize,
    },
    GroupBy {
        group_columns: Vec<String>,
        agg_name: String,
        agg_column: Option<String>,
        agg_op: String,
    },
    AddCustomColumn {
        name: String,
        formula: String,
    },
    DeleteStep {
        step_name: String,
    },
}

/// Quotes an M identifier as `#"..."` if it is not a simple ASCII identifier.
pub fn format_m_ident(name: &str) -> String {
    let simple = !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    if simple && !is_m_keyword(name) {
        name.to_owned()
    } else {
        let escaped = name.replace('"', "\"\"");
        format!("#\"{escaped}\"")
    }
}

fn is_m_keyword(s: &str) -> bool {
    matches!(
        s,
        "and"
            | "as"
            | "each"
            | "else"
            | "error"
            | "false"
            | "if"
            | "in"
            | "is"
            | "let"
            | "meta"
            | "not"
            | "null"
            | "or"
            | "otherwise"
            | "section"
            | "shared"
            | "then"
            | "true"
            | "try"
            | "type"
    )
}

pub fn m_string_literal(s: &str) -> String {
    let escaped = s.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

/// Parses an M expression into its top-level `let` steps.
pub fn parse_let_steps(m_text: &str) -> Result<Vec<PqStep>, SessionError> {
    let expr = pbi_m::parse_expression(m_text).map_err(|e| {
        SessionError::M(pbi_m::MError::Syntax {
            query: None,
            message: e.message.clone(),
            span: e.span,
            line: 1,
            column: 1,
        })
    })?;
    match &expr.kind {
        ExprKind::Let { bindings, .. } => Ok(bindings
            .iter()
            .enumerate()
            .map(|(index, b)| {
                let formula = m_text
                    .get(b.value.span.start..b.value.span.end)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| pbi_m::print_expr(&b.value));
                PqStep {
                    name: b.name.text.clone(),
                    formula,
                    index,
                }
            })
            .collect()),
        _ => Ok(vec![PqStep {
            name: "Source".to_owned(),
            formula: m_text.trim().to_owned(),
            index: 0,
        }]),
    }
}

/// Rewrites an M `let` expression so it returns `step_name` instead of the original `in` body.
pub fn rewrite_step_body(m_text: &str, step_name: &str) -> Result<String, SessionError> {
    let steps = parse_let_steps(m_text)?;
    let Some(pos) = steps.iter().position(|s| s.name == step_name) else {
        return Err(SessionError::M(pbi_m::MError::expression(format!(
            "Step '{step_name}' not found in query."
        ))));
    };
    if steps.len() == 1 && !m_text.trim_start().starts_with("let") {
        return Ok(m_text.to_owned());
    }
    let mut out = String::from("let\n");
    for (i, s) in steps.iter().take(pos + 1).enumerate() {
        let comma = if i < pos { "," } else { "" };
        out.push_str(&format!(
            "    {} = {}{}\n",
            format_m_ident(&s.name),
            s.formula,
            comma
        ));
    }
    out.push_str(&format!("in\n    {}", format_m_ident(step_name)));
    Ok(out)
}

/// Evaluates an M query (or a specific step) and returns a preview + optional column profiles.
pub fn preview_m_query(
    m_text: &str,
    shared: &IndexMap<String, String>,
    step_name: Option<&str>,
    max_rows: usize,
    include_profiles: bool,
    eval_opts: EvalOptions,
) -> Result<PqPreview, SessionError> {
    let evaluated_m = match step_name {
        Some(step) if !step.is_empty() => rewrite_step_body(m_text, step)?,
        _ => m_text.to_owned(),
    };
    let engine = Engine::new(eval_opts);
    let val = engine.evaluate_query(&evaluated_m, shared)?;
    let limit = max_rows.clamp(1, 1_000);

    match val {
        Value::Table(table) => {
            let total_rows_seen = table.row_count();
            let col_names = table.column_names();
            let col_types = table.column_types();
            let columns: Vec<PqColumnInfo> = col_names
                .iter()
                .enumerate()
                .map(|(i, n)| PqColumnInfo {
                    name: n.to_string(),
                    data_type: col_types
                        .get(i)
                        .map(|t| format!("{t:?}"))
                        .unwrap_or_else(|| "Any".to_owned()),
                })
                .collect();

            let take = total_rows_seen.min(limit);
            let truncated = total_rows_seen > limit;
            let mut rows = Vec::with_capacity(take);
            for r in 0..take {
                let mut row_vals = Vec::with_capacity(columns.len());
                for c in 0..columns.len() {
                    let cell_val = table
                        .cell(r, c)
                        .and_then(|l| l.as_value())
                        .unwrap_or(&Value::Null);
                    row_vals.push(m_value_to_json(cell_val));
                }
                rows.push(row_vals);
            }

            let profiles = if include_profiles {
                compute_profiles(&columns, &rows)
            } else {
                Vec::new()
            };

            Ok(PqPreview {
                value_kind: "table".to_owned(),
                columns,
                rows,
                total_rows_seen,
                truncated,
                profiles,
                scalar_text: None,
                evaluated_m,
            })
        }
        Value::Record(rec) => {
            let mut rows = Vec::new();
            let keys = rec.keys();
            for k in keys.names().iter().take(limit) {
                let v = rec
                    .get(k)
                    .and_then(|l| l.as_value().cloned())
                    .unwrap_or(Value::Null);
                rows.push(vec![
                    serde_json::Value::String(k.to_string()),
                    m_value_to_json(&v),
                ]);
            }
            Ok(PqPreview {
                value_kind: "record".to_owned(),
                columns: vec![
                    PqColumnInfo {
                        name: "Name".to_owned(),
                        data_type: "Text".to_owned(),
                    },
                    PqColumnInfo {
                        name: "Value".to_owned(),
                        data_type: "Any".to_owned(),
                    },
                ],
                total_rows_seen: keys.names().len(),
                truncated: keys.names().len() > limit,
                rows,
                profiles: Vec::new(),
                scalar_text: None,
                evaluated_m,
            })
        }
        Value::List(list) => {
            let total = list.len();
            let take = total.min(limit);
            let mut rows = Vec::with_capacity(take);
            for i in 0..take {
                let v = list
                    .items()
                    .get(i)
                    .and_then(|l| l.as_value().cloned())
                    .unwrap_or(Value::Null);
                rows.push(vec![m_value_to_json(&v)]);
            }
            Ok(PqPreview {
                value_kind: "list".to_owned(),
                columns: vec![PqColumnInfo {
                    name: "List".to_owned(),
                    data_type: "Any".to_owned(),
                }],
                total_rows_seen: total,
                truncated: total > limit,
                rows,
                profiles: Vec::new(),
                scalar_text: None,
                evaluated_m,
            })
        }
        other => Ok(PqPreview {
            value_kind: "scalar".to_owned(),
            columns: Vec::new(),
            rows: Vec::new(),
            total_rows_seen: 0,
            truncated: false,
            profiles: Vec::new(),
            scalar_text: Some(format!("{other:?}")),
            evaluated_m,
        }),
    }
}

fn m_value_to_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Logical(b) => serde_json::Value::Bool(*b),
        Value::Number(n) => serde_json::Number::from_f64(*n)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        Value::Text(s) => serde_json::Value::String(s.to_string()),
        Value::Table(t) => {
            serde_json::Value::String(format!("[Table ({} cols)]", t.column_names().len()))
        }
        Value::Record(_) => serde_json::Value::String("[Record]".to_owned()),
        Value::List(_) => serde_json::Value::String("[List]".to_owned()),
        Value::Binary(b) => serde_json::Value::String(format!(
            "[Binary ({} bytes)]",
            b.bytes(1024 * 1024).map_or(0, |x| x.len())
        )),
        other => serde_json::Value::String(format!("{other:?}")),
    }
}

fn compute_profiles(
    columns: &[PqColumnInfo],
    rows: &[Vec<serde_json::Value>],
) -> Vec<PqColumnProfile> {
    let total_rows = rows.len();
    columns
        .iter()
        .enumerate()
        .map(|(col_idx, col)| {
            let mut valid_count = 0usize;
            let mut empty_count = 0usize;
            let mut freq: HashMap<String, usize> = HashMap::new();
            let mut num_sum = 0.0f64;
            let mut num_count = 0usize;
            let mut min_num: Option<f64> = None;
            let mut max_num: Option<f64> = None;
            let mut min_str: Option<String> = None;
            let mut max_str: Option<String> = None;

            for row in rows {
                let cell = row.get(col_idx).unwrap_or(&serde_json::Value::Null);
                match cell {
                    serde_json::Value::Null => {
                        empty_count += 1;
                    }
                    serde_json::Value::String(s) if s.is_empty() => {
                        empty_count += 1;
                    }
                    serde_json::Value::Number(n) => {
                        valid_count += 1;
                        let s = n.to_string();
                        *freq.entry(s).or_insert(0) += 1;
                        if let Some(f) = n.as_f64() {
                            num_sum += f;
                            num_count += 1;
                            min_num = Some(min_num.map_or(f, |m| m.min(f)));
                            max_num = Some(max_num.map_or(f, |m| m.max(f)));
                        }
                    }
                    other => {
                        valid_count += 1;
                        let s = match other {
                            serde_json::Value::String(st) => st.clone(),
                            serde_json::Value::Bool(b) => b.to_string(),
                            _ => other.to_string(),
                        };
                        min_str = Some(match &min_str {
                            Some(m) if m <= &s => m.clone(),
                            _ => s.clone(),
                        });
                        max_str = Some(match &max_str {
                            Some(m) if m >= &s => m.clone(),
                            _ => s.clone(),
                        });
                        *freq.entry(s).or_insert(0) += 1;
                    }
                }
            }

            let distinct_count = freq.len();
            let unique_count = freq.values().filter(|&&c| c == 1).count();
            let mut sorted: Vec<(String, usize)> = freq.into_iter().collect();
            sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let top_values = sorted
                .into_iter()
                .take(8)
                .map(|(value, count)| PqValueCount { value, count })
                .collect();

            let (min, max, average) = if num_count > 0 && min_str.is_none() {
                (
                    min_num.map(|v| format!("{v}")),
                    max_num.map(|v| format!("{v}")),
                    Some(num_sum / num_count as f64),
                )
            } else {
                (min_str, max_str, None)
            };

            PqColumnProfile {
                name: col.name.clone(),
                data_type: col.data_type.clone(),
                total_rows,
                valid_count,
                error_count: 0,
                empty_count,
                distinct_count,
                unique_count,
                min,
                max,
                average,
                top_values,
            }
        })
        .collect()
}

/// Applies a structured Power Query transformation step to an M expression.
pub fn apply_pq_transform(m_text: &str, transform: &PqTransform) -> Result<String, SessionError> {
    let mut steps = parse_let_steps(m_text)?;
    if steps.is_empty() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Query has no steps.",
        )));
    }

    if let PqTransform::DeleteStep { step_name } = transform {
        if steps.len() <= 1 {
            return Err(SessionError::M(pbi_m::MError::expression(
                "Cannot delete the only step in the query.",
            )));
        }
        let Some(idx) = steps.iter().position(|s| s.name == *step_name) else {
            return Err(SessionError::M(pbi_m::MError::expression(format!(
                "Step '{step_name}' not found."
            ))));
        };
        steps.remove(idx);
        let last_name = steps.last().map(|s| s.name.clone()).unwrap_or_default();
        return Ok(render_let_steps(&steps, &last_name));
    }

    let prev = steps
        .last()
        .map(|s| format_m_ident(&s.name))
        .unwrap_or_else(|| "Source".to_owned());
    let existing: HashSet<String> = steps.iter().map(|s| s.name.clone()).collect();

    let (base_name, formula) = match transform {
        PqTransform::PromoteHeaders => (
            "Promoted Headers",
            format!("Table.PromoteHeaders({prev}, [PromoteAllScalars=true])"),
        ),
        PqTransform::DemoteHeaders => ("Demoted Headers", format!("Table.DemoteHeaders({prev})")),
        PqTransform::ChangeType { column, m_type } => (
            "Changed Type",
            format!(
                "Table.TransformColumnTypes({prev}, {{{{{}, {}}}}})",
                m_string_literal(column),
                m_type
            ),
        ),
        PqTransform::RenameColumn { old_name, new_name } => (
            "Renamed Columns",
            format!(
                "Table.RenameColumns({prev}, {{{{{}, {}}}}})",
                m_string_literal(old_name),
                m_string_literal(new_name)
            ),
        ),
        PqTransform::RemoveColumns { columns } => {
            let list = columns
                .iter()
                .map(|c| m_string_literal(c))
                .collect::<Vec<_>>()
                .join(", ");
            (
                "Removed Columns",
                format!("Table.RemoveColumns({prev}, {{{list}}})"),
            )
        }
        PqTransform::KeepColumns { columns } => {
            let list = columns
                .iter()
                .map(|c| m_string_literal(c))
                .collect::<Vec<_>>()
                .join(", ");
            (
                "Removed Other Columns",
                format!("Table.SelectColumns({prev}, {{{list}}})"),
            )
        }
        PqTransform::KeepTopRows { count } => {
            ("Kept First Rows", format!("Table.FirstN({prev}, {count})"))
        }
        PqTransform::RemoveTopRows { count } => {
            ("Removed Top Rows", format!("Table.Skip({prev}, {count})"))
        }
        PqTransform::RemoveDuplicates { columns } => {
            if columns.is_empty() {
                ("Removed Duplicates", format!("Table.Distinct({prev})"))
            } else {
                let list = columns
                    .iter()
                    .map(|c| m_string_literal(c))
                    .collect::<Vec<_>>()
                    .join(", ");
                (
                    "Removed Duplicates",
                    format!("Table.Distinct({prev}, {{{list}}})"),
                )
            }
        }
        PqTransform::SortRows { column, descending } => {
            let ord = if *descending {
                "Order.Descending"
            } else {
                "Order.Ascending"
            };
            (
                "Sorted Rows",
                format!(
                    "Table.Sort({prev}, {{{{{}, {ord}}}}})",
                    m_string_literal(column)
                ),
            )
        }
        PqTransform::FilterNotNull { column } => (
            "Filtered Rows",
            format!(
                "Table.SelectRows({prev}, each ([{}] <> null and [{}] <> \"\"))",
                column.replace(']', "]]"),
                column.replace(']', "]]")
            ),
        ),
        PqTransform::FilterEquals {
            column,
            value,
            is_number,
        } => {
            let rhs = if *is_number {
                value.trim().to_owned()
            } else {
                m_string_literal(value)
            };
            (
                "Filtered Rows",
                format!(
                    "Table.SelectRows({prev}, each ([{}] = {rhs}))",
                    column.replace(']', "]]")
                ),
            )
        }
        PqTransform::ReplaceValue {
            column,
            old_value,
            new_value,
        } => (
            "Replaced Value",
            format!(
                "Table.ReplaceValue({prev}, {}, {}, Replacer.ReplaceText, {{{}}})",
                m_string_literal(old_value),
                m_string_literal(new_value),
                m_string_literal(column)
            ),
        ),
        PqTransform::TrimText { column } => (
            "Trimmed Text",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Text.Trim, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::UpperText { column } => (
            "Uppercased Text",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Text.Upper, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::LowerText { column } => (
            "Lowercased Text",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Text.Lower, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::SplitColumn {
            column,
            delimiter,
            parts,
        } => {
            let cols = (1..=(*parts).max(1))
                .map(|i| m_string_literal(&format!("{column}.{i}")))
                .collect::<Vec<_>>()
                .join(", ");
            (
                "Split Column by Delimiter",
                format!(
                    "Table.SplitColumn({prev}, {}, Splitter.SplitTextByDelimiter({}, QuoteStyle.Csv), {{{cols}}})",
                    m_string_literal(column),
                    m_string_literal(delimiter)
                ),
            )
        }
        PqTransform::GroupBy {
            group_columns,
            agg_name,
            agg_column,
            agg_op,
        } => {
            let keys = group_columns
                .iter()
                .map(|c| m_string_literal(c))
                .collect::<Vec<_>>()
                .join(", ");
            let col_ref = agg_column
                .as_deref()
                .map(|c| format!("[{}]", c.replace(']', "]]")))
                .unwrap_or_default();
            let agg_expr = match agg_op.as_str() {
                "sum" => format!("List.Sum({col_ref}), type nullable number"),
                "average" => format!("List.Average({col_ref}), type nullable number"),
                "min" => format!("List.Min({col_ref}), type any"),
                "max" => format!("List.Max({col_ref}), type any"),
                "countDistinct" => "Table.RowCount(Table.Distinct(_)), Int64.Type".to_owned(),
                _ => "Table.RowCount(_), Int64.Type".to_owned(),
            };
            (
                "Grouped Rows",
                format!(
                    "Table.Group({prev}, {{{keys}}}, {{{{{}, each {agg_expr}}}}})",
                    m_string_literal(agg_name)
                ),
            )
        }
        PqTransform::AddCustomColumn { name, formula } => (
            "Added Custom",
            format!(
                "Table.AddColumn({prev}, {}, each {formula})",
                m_string_literal(name)
            ),
        ),
        PqTransform::DeleteStep { .. } => unreachable!(),
    };

    let step_name = unique_step_name(base_name, &existing);
    steps.push(PqStep {
        name: step_name.clone(),
        formula,
        index: steps.len(),
    });
    Ok(render_let_steps(&steps, &step_name))
}

fn unique_step_name(base: &str, existing: &HashSet<String>) -> String {
    if !existing.contains(base) {
        return base.to_owned();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base} {n}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn render_let_steps(steps: &[PqStep], body_step: &str) -> String {
    let mut out = String::from("let\n");
    for (i, s) in steps.iter().enumerate() {
        let comma = if i + 1 < steps.len() { "," } else { "" };
        out.push_str(&format!(
            "    {} = {}{}\n",
            format_m_ident(&s.name),
            s.formula,
            comma
        ));
    }
    out.push_str(&format!("in\n    {}", format_m_ident(body_step)));
    out
}
