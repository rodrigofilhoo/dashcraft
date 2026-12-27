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
    RenameStep {
        step_name: String,
        new_name: String,
    },
    ReorderStep {
        step_name: String,
        new_index: usize,
    },
    // Structured Columns
    ExpandTableColumn {
        column: String,
        columns: Vec<String>,
        new_column_names: Option<Vec<String>>,
    },
    ExpandRecordColumn {
        column: String,
        field_names: Vec<String>,
        new_column_names: Option<Vec<String>>,
    },
    ExpandListColumn {
        column: String,
    },
    AggregateTableColumn {
        column: String,
        aggregations: Vec<PqTableAggregation>,
    },
    // Text
    ProperText {
        column: String,
    },
    CleanText {
        column: String,
    },
    AddPrefix {
        column: String,
        prefix: String,
    },
    AddSuffix {
        column: String,
        suffix: String,
    },
    ExtractLength {
        column: String,
    },
    ExtractFirstChars {
        column: String,
        count: usize,
    },
    ExtractLastChars {
        column: String,
        count: usize,
    },
    ExtractRange {
        column: String,
        start: usize,
        count: usize,
    },
    ExtractTextBeforeDelimiter {
        column: String,
        delimiter: String,
    },
    ExtractTextAfterDelimiter {
        column: String,
        delimiter: String,
    },
    ExtractTextBetweenDelimiters {
        column: String,
        start_delimiter: String,
        end_delimiter: String,
    },
    // Number
    Round {
        column: String,
        digits: Option<i64>,
    },
    Abs {
        column: String,
    },
    Floor {
        column: String,
    },
    Ceiling {
        column: String,
    },
    Sign {
        column: String,
    },
    Sqrt {
        column: String,
    },
    StandardMath {
        column: String,
        op: String,
        value: f64,
    },
    // Date / Time / Duration
    DateYear {
        column: String,
    },
    DateMonth {
        column: String,
    },
    DateMonthName {
        column: String,
    },
    DateQuarter {
        column: String,
    },
    DateWeekOfYear {
        column: String,
    },
    DateDay {
        column: String,
    },
    DateDayOfWeek {
        column: String,
    },
    DateDayOfWeekName {
        column: String,
    },
    DateStartOfMonth {
        column: String,
    },
    DateEndOfMonth {
        column: String,
    },
    DateAge {
        column: String,
    },
    TimeHour {
        column: String,
    },
    TimeMinute {
        column: String,
    },
    TimeSecond {
        column: String,
    },
    DurationTotalDays {
        column: String,
    },
    DurationTotalHours {
        column: String,
    },
    DurationTotalMinutes {
        column: String,
    },
    DurationTotalSeconds {
        column: String,
    },
    // Rows / Columns
    KeepBottomRows {
        count: usize,
    },
    RemoveBottomRows {
        count: usize,
    },
    RemoveAlternateRows {
        first_row: usize,
        number_to_remove: usize,
        number_to_keep: usize,
    },
    KeepErrors {
        columns: Vec<String>,
    },
    RemoveErrors {
        columns: Vec<String>,
    },
    FillDown {
        columns: Vec<String>,
    },
    FillUp {
        columns: Vec<String>,
    },
    Transpose,
    ReverseRows,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqTableAggregation {
    pub source_column: String,
    pub function: String,
    pub new_column_name: String,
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

    match transform {
        PqTransform::DeleteStep { step_name } => {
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
        PqTransform::RenameStep {
            step_name,
            new_name,
        } => {
            let trimmed = new_name.trim();
            if trimmed.is_empty() {
                return Err(SessionError::M(pbi_m::MError::expression(
                    "Step name cannot be empty.",
                )));
            }
            let Some(idx) = steps.iter().position(|s| s.name == *step_name) else {
                return Err(SessionError::M(pbi_m::MError::expression(format!(
                    "Step '{step_name}' not found."
                ))));
            };
            if steps
                .iter()
                .enumerate()
                .any(|(i, s)| i != idx && s.name == trimmed)
            {
                return Err(SessionError::M(pbi_m::MError::expression(format!(
                    "Step '{trimmed}' already exists."
                ))));
            }
            let old_ident = format_m_ident(step_name);
            let new_ident = format_m_ident(trimmed);
            steps[idx].name = trimmed.to_owned();
            for s in steps.iter_mut().skip(idx + 1) {
                s.formula = replace_step_ref(&s.formula, step_name, &old_ident, &new_ident);
            }
            let last_name = steps.last().map(|s| s.name.clone()).unwrap_or_default();
            return Ok(render_let_steps(&steps, &last_name));
        }
        PqTransform::ReorderStep {
            step_name,
            new_index,
        } => {
            let Some(old_idx) = steps.iter().position(|s| s.name == *step_name) else {
                return Err(SessionError::M(pbi_m::MError::expression(format!(
                    "Step '{step_name}' not found."
                ))));
            };
            let target_idx = (*new_index).min(steps.len().saturating_sub(1));
            if old_idx != target_idx {
                let item = steps.remove(old_idx);
                steps.insert(target_idx, item);
            }
            let last_name = steps.last().map(|s| s.name.clone()).unwrap_or_default();
            return Ok(render_let_steps(&steps, &last_name));
        }
        _ => {}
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
        PqTransform::ExpandTableColumn {
            column,
            columns,
            new_column_names,
        } => {
            let cols = m_string_list(columns);
            let col_lit = m_string_literal(column);
            let formula = match new_column_names {
                Some(names) if !names.is_empty() => format!(
                    "Table.ExpandTableColumn({prev}, {col_lit}, {{{cols}}}, {{{}}})",
                    m_string_list(names)
                ),
                _ => format!("Table.ExpandTableColumn({prev}, {col_lit}, {{{cols}}})"),
            };
            ("Expanded Table", formula)
        }
        PqTransform::ExpandRecordColumn {
            column,
            field_names,
            new_column_names,
        } => {
            let fields = m_string_list(field_names);
            let col_lit = m_string_literal(column);
            let formula = match new_column_names {
                Some(names) if !names.is_empty() => format!(
                    "Table.ExpandRecordColumn({prev}, {col_lit}, {{{fields}}}, {{{}}})",
                    m_string_list(names)
                ),
                _ => format!("Table.ExpandRecordColumn({prev}, {col_lit}, {{{fields}}})"),
            };
            ("Expanded Record", formula)
        }
        PqTransform::ExpandListColumn { column } => (
            "Expanded List",
            format!(
                "Table.ExpandListColumn({prev}, {})",
                m_string_literal(column)
            ),
        ),
        PqTransform::AggregateTableColumn {
            column,
            aggregations,
        } => {
            let specs = aggregations
                .iter()
                .map(|a| {
                    let fn_expr = match a.function.as_str() {
                        "sum" => "List.Sum",
                        "avg" | "average" => "List.Average",
                        "min" => "List.Min",
                        "max" => "List.Max",
                        "median" => "List.Median",
                        "count" => "List.Count",
                        "countNonNull" => "List.NonNullCount",
                        other => other,
                    };
                    format!(
                        "{{{}, {fn_expr}, {}}}",
                        m_string_literal(&a.source_column),
                        m_string_literal(&a.new_column_name)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            (
                "Aggregated",
                format!(
                    "Table.AggregateTableColumn({prev}, {}, {{{specs}}})",
                    m_string_literal(column)
                ),
            )
        }
        PqTransform::ProperText { column } => (
            "Capitalized Each Word",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Text.Proper, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::CleanText { column } => (
            "Cleaned Text",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Text.Clean, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::AddPrefix { column, prefix } => (
            "Added Prefix",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each {} & Text.From(_), type text}}}})",
                m_string_literal(column),
                m_string_literal(prefix)
            ),
        ),
        PqTransform::AddSuffix { column, suffix } => (
            "Added Suffix",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.From(_) & {}, type text}}}})",
                m_string_literal(column),
                m_string_literal(suffix)
            ),
        ),
        PqTransform::ExtractLength { column } => (
            "Extracted Length",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Text.Length, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::ExtractFirstChars { column, count } => (
            "Extracted First Characters",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.Start(_, {count}), type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::ExtractLastChars { column, count } => (
            "Extracted Last Characters",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.End(_, {count}), type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::ExtractRange {
            column,
            start,
            count,
        } => (
            "Extracted Text Range",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.Middle(_, {start}, {count}), type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::ExtractTextBeforeDelimiter { column, delimiter } => (
            "Extracted Text Before Delimiter",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.BeforeDelimiter(_, {}), type text}}}})",
                m_string_literal(column),
                m_string_literal(delimiter)
            ),
        ),
        PqTransform::ExtractTextAfterDelimiter { column, delimiter } => (
            "Extracted Text After Delimiter",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.AfterDelimiter(_, {}), type text}}}})",
                m_string_literal(column),
                m_string_literal(delimiter)
            ),
        ),
        PqTransform::ExtractTextBetweenDelimiters {
            column,
            start_delimiter,
            end_delimiter,
        } => (
            "Extracted Text Between Delimiters",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each Text.BetweenDelimiters(_, {}, {}), type text}}}})",
                m_string_literal(column),
                m_string_literal(start_delimiter),
                m_string_literal(end_delimiter)
            ),
        ),
        PqTransform::Round { column, digits } => {
            let expr = match digits {
                Some(d) => format!("each Number.Round(_, {d})"),
                None => "each Number.Round(_)".to_owned(),
            };
            (
                "Rounded",
                format!(
                    "Table.TransformColumns({prev}, {{{{{}, {expr}, type number}}}})",
                    m_string_literal(column)
                ),
            )
        }
        PqTransform::Abs { column } => (
            "Calculated Absolute Value",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Number.Abs, type number}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::Floor { column } => (
            "Rounded Down",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Number.RoundDown, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::Ceiling { column } => (
            "Rounded Up",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Number.RoundUp, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::Sign { column } => (
            "Calculated Sign",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Number.Sign, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::Sqrt { column } => (
            "Calculated Square Root",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Number.Sqrt, type number}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::StandardMath { column, op, value } => {
            let expr = match op.as_str() {
                "add" => format!("each _ + {value}"),
                "sub" | "subtract" => format!("each _ - {value}"),
                "mul" | "multiply" => format!("each _ * {value}"),
                "div" | "divide" => format!("each _ / {value}"),
                "mod" | "modulo" => format!("each Number.Mod(_, {value})"),
                "percent" | "percentage" => format!("each _ * ({value} / 100)"),
                _ => format!("each _ + {value}"),
            };
            (
                "Transformed Number",
                format!(
                    "Table.TransformColumns({prev}, {{{{{}, {expr}, type number}}}})",
                    m_string_literal(column)
                ),
            )
        }
        PqTransform::DateYear { column } => (
            "Extracted Year",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.Year, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateMonth { column } => (
            "Extracted Month",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.Month, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateMonthName { column } => (
            "Extracted Month Name",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.MonthName, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateQuarter { column } => (
            "Extracted Quarter",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.QuarterOfYear, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateWeekOfYear { column } => (
            "Extracted Week of Year",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.WeekOfYear, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateDay { column } => (
            "Extracted Day",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.Day, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateDayOfWeek { column } => (
            "Extracted Day of Week",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.DayOfWeek, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateDayOfWeekName { column } => (
            "Extracted Day Name",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.DayOfWeekName, type text}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateStartOfMonth { column } => (
            "Calculated Start of Month",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.StartOfMonth, type date}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateEndOfMonth { column } => (
            "Calculated End of Month",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Date.EndOfMonth, type date}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DateAge { column } => (
            "Calculated Age",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, each DateTime.LocalNow() - DateTime.From(_), type duration}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::TimeHour { column } => (
            "Extracted Hour",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Time.Hour, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::TimeMinute { column } => (
            "Extracted Minute",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Time.Minute, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::TimeSecond { column } => (
            "Extracted Second",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Time.Second, Int64.Type}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DurationTotalDays { column } => (
            "Calculated Total Days",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Duration.TotalDays, type number}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DurationTotalHours { column } => (
            "Calculated Total Hours",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Duration.TotalHours, type number}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DurationTotalMinutes { column } => (
            "Calculated Total Minutes",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Duration.TotalMinutes, type number}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::DurationTotalSeconds { column } => (
            "Calculated Total Seconds",
            format!(
                "Table.TransformColumns({prev}, {{{{{}, Duration.TotalSeconds, type number}}}})",
                m_string_literal(column)
            ),
        ),
        PqTransform::KeepBottomRows { count } => {
            ("Kept Last Rows", format!("Table.LastN({prev}, {count})"))
        }
        PqTransform::RemoveBottomRows { count } => (
            "Removed Bottom Rows",
            format!("Table.RemoveLastN({prev}, {count})"),
        ),
        PqTransform::RemoveAlternateRows {
            first_row,
            number_to_remove,
            number_to_keep,
        } => (
            "Removed Alternate Rows",
            format!(
                "Table.AlternateRows({prev}, {first_row}, {number_to_remove}, {number_to_keep})"
            ),
        ),
        PqTransform::KeepErrors { columns } => {
            let cols = m_string_list(columns);
            (
                "Kept Errors",
                format!("Table.SelectRowsWithErrors({prev}, {{{cols}}})"),
            )
        }
        PqTransform::RemoveErrors { columns } => {
            let cols = m_string_list(columns);
            (
                "Removed Errors",
                format!("Table.RemoveRowsWithErrors({prev}, {{{cols}}})"),
            )
        }
        PqTransform::FillDown { columns } => {
            let cols = m_string_list(columns);
            ("Filled Down", format!("Table.FillDown({prev}, {{{cols}}})"))
        }
        PqTransform::FillUp { columns } => {
            let cols = m_string_list(columns);
            ("Filled Up", format!("Table.FillUp({prev}, {{{cols}}})"))
        }
        PqTransform::Transpose => ("Transposed Table", format!("Table.Transpose({prev})")),
        PqTransform::ReverseRows => ("Reversed Rows", format!("Table.ReverseRows({prev})")),
        PqTransform::DeleteStep { .. }
        | PqTransform::RenameStep { .. }
        | PqTransform::ReorderStep { .. } => unreachable!(),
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

fn m_string_list(items: &[String]) -> String {
    items
        .iter()
        .map(|s| m_string_literal(s))
        .collect::<Vec<_>>()
        .join(", ")
}

fn replace_step_ref(formula: &str, raw_name: &str, old_ident: &str, new_ident: &str) -> String {
    if old_ident != raw_name {
        return formula.replace(old_ident, new_ident);
    }
    let mut out = String::with_capacity(formula.len());
    let mut rest = formula;
    while let Some(pos) = rest.find(old_ident) {
        let before = rest[..pos].chars().next_back();
        let after = rest[pos + old_ident.len()..].chars().next();
        let boundary_before =
            before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '.');
        let boundary_after =
            after.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '.');
        out.push_str(&rest[..pos]);
        if boundary_before && boundary_after {
            out.push_str(new_ident);
        } else {
            out.push_str(old_ident);
        }
        rest = &rest[pos + old_ident.len()..];
    }
    out.push_str(rest);
    out
}

fn append_let_step(
    m_text: &str,
    base_name: &str,
    build_formula: impl FnOnce(&str) -> String,
) -> Result<(String, String), SessionError> {
    let mut steps = parse_let_steps(m_text)?;
    if steps.is_empty() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Query has no steps.",
        )));
    }
    let prev = steps
        .last()
        .map(|s| format_m_ident(&s.name))
        .unwrap_or_else(|| "Source".to_owned());
    let existing: HashSet<String> = steps.iter().map(|s| s.name.clone()).collect();
    let step_name = unique_step_name(base_name, &existing);
    let formula = build_formula(&prev);
    steps.push(PqStep {
        name: step_name.clone(),
        formula,
        index: steps.len(),
    });
    Ok((step_name.clone(), render_let_steps(&steps, &step_name)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeJoinKind {
    LeftOuter,
    RightOuter,
    FullOuter,
    Inner,
    LeftAnti,
    RightAnti,
}

impl MergeJoinKind {
    #[must_use]
    pub fn as_m_enum(self) -> &'static str {
        match self {
            Self::LeftOuter => "JoinKind.LeftOuter",
            Self::RightOuter => "JoinKind.RightOuter",
            Self::FullOuter => "JoinKind.FullOuter",
            Self::Inner => "JoinKind.Inner",
            Self::LeftAnti => "JoinKind.LeftAnti",
            Self::RightAnti => "JoinKind.RightAnti",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FuzzyMergeOptions {
    pub threshold: Option<f64>,
    pub ignore_case: Option<bool>,
    pub ignore_space: Option<bool>,
    pub number_of_matches: Option<usize>,
    pub similarity_column_name: Option<String>,
    pub culture: Option<String>,
    pub transformation_table: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeSpec {
    pub left_query: String,
    pub right_query: String,
    pub left_keys: Vec<String>,
    pub right_keys: Vec<String>,
    pub join_kind: MergeJoinKind,
    pub new_column_name: Option<String>,
    pub fuzzy: Option<FuzzyMergeOptions>,
    pub as_new_query: bool,
}

/// Generates M for `Table.NestedJoin` or `Table.FuzzyNestedJoin` (all 6 join kinds).
/// Returns `(step_name, m_expression)`.
pub fn generate_merge_m(
    left_m_text: Option<&str>,
    spec: &MergeSpec,
) -> Result<(String, String), SessionError> {
    if spec.left_keys.is_empty() || spec.left_keys.len() != spec.right_keys.len() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Merge requires at least one matching pair of left and right key columns.",
        )));
    }
    let left_keys = m_string_list(&spec.left_keys);
    let right_keys = m_string_list(&spec.right_keys);
    let right_ident = format_m_ident(&spec.right_query);
    let new_col = spec
        .new_column_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&spec.right_query);
    let new_col_lit = m_string_literal(new_col);
    let join_kind = spec.join_kind.as_m_enum();

    let build_call = |left_ref: &str| {
        if let Some(fuzzy) = &spec.fuzzy {
            let mut opts = Vec::new();
            if let Some(t) = fuzzy.threshold {
                opts.push(format!("Threshold = {t}"));
            }
            if let Some(ic) = fuzzy.ignore_case {
                opts.push(format!("IgnoreCase = {ic}"));
            }
            if let Some(is) = fuzzy.ignore_space {
                opts.push(format!("IgnoreSpace = {is}"));
            }
            if let Some(n) = fuzzy.number_of_matches {
                opts.push(format!("NumberOfMatches = {n}"));
            }
            if let Some(sim) = fuzzy
                .similarity_column_name
                .as_deref()
                .filter(|s| !s.is_empty())
            {
                opts.push(format!("SimilarityColumnName = {}", m_string_literal(sim)));
            }
            if let Some(c) = fuzzy.culture.as_deref().filter(|s| !s.is_empty()) {
                opts.push(format!("Culture = {}", m_string_literal(c)));
            }
            if let Some(tt) = fuzzy
                .transformation_table
                .as_deref()
                .filter(|s| !s.is_empty())
            {
                opts.push(format!("TransformationTable = {}", format_m_ident(tt)));
            }
            if opts.is_empty() {
                format!(
                    "Table.FuzzyNestedJoin({left_ref}, {{{left_keys}}}, {right_ident}, {{{right_keys}}}, {new_col_lit}, {join_kind})"
                )
            } else {
                format!(
                    "Table.FuzzyNestedJoin({left_ref}, {{{left_keys}}}, {right_ident}, {{{right_keys}}}, {new_col_lit}, {join_kind}, [{}])",
                    opts.join(", ")
                )
            }
        } else {
            format!(
                "Table.NestedJoin({left_ref}, {{{left_keys}}}, {right_ident}, {{{right_keys}}}, {new_col_lit}, {join_kind})"
            )
        }
    };

    if spec.as_new_query {
        let left_ident = format_m_ident(&spec.left_query);
        let formula = build_call(&left_ident);
        let expr = format!("let\n    Source = {formula}\nin\n    Source");
        Ok(("Source".to_owned(), expr))
    } else {
        let m_text = left_m_text.ok_or_else(|| {
            SessionError::M(pbi_m::MError::expression(
                "In-place merge requires the left query's M expression.",
            ))
        })?;
        append_let_step(m_text, "Merged Queries", build_call)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendSpec {
    pub queries: Vec<String>,
    pub as_new_query: bool,
}

/// Generates M for `Table.Combine({Q1, Q2, ...})`.
pub fn generate_append_m(
    first_m_text: Option<&str>,
    spec: &AppendSpec,
) -> Result<(String, String), SessionError> {
    if spec.queries.len() < 2 {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Append requires at least two queries.",
        )));
    }
    if spec.as_new_query {
        let refs = spec
            .queries
            .iter()
            .map(|q| format_m_ident(q))
            .collect::<Vec<_>>()
            .join(", ");
        let expr = format!("let\n    Source = Table.Combine({{{refs}}})\nin\n    Source");
        Ok(("Source".to_owned(), expr))
    } else {
        let m_text = first_m_text.ok_or_else(|| {
            SessionError::M(pbi_m::MError::expression(
                "In-place append requires the primary query's M expression.",
            ))
        })?;
        let rest_refs: Vec<String> = spec
            .queries
            .iter()
            .skip(1)
            .map(|q| format_m_ident(q))
            .collect();
        append_let_step(m_text, "Appended Query", |prev| {
            format!("Table.Combine({{{prev}, {}}})", rest_refs.join(", "))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PivotAggregation {
    Sum,
    Count,
    Min,
    Max,
    Avg,
    Median,
    DontAggregate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PivotSpec {
    pub names_column: String,
    pub values_column: String,
    pub aggregation: PivotAggregation,
    pub pivot_values: Option<Vec<String>>,
}

/// Generates M for `Table.Pivot`.
pub fn generate_pivot_m(m_text: &str, spec: &PivotSpec) -> Result<(String, String), SessionError> {
    let names_lit = m_string_literal(&spec.names_column);
    let values_lit = m_string_literal(&spec.values_column);
    let agg_fn = match spec.aggregation {
        PivotAggregation::Sum => Some("List.Sum"),
        PivotAggregation::Count => Some("List.Count"),
        PivotAggregation::Min => Some("List.Min"),
        PivotAggregation::Max => Some("List.Max"),
        PivotAggregation::Avg => Some("List.Average"),
        PivotAggregation::Median => Some("List.Median"),
        PivotAggregation::DontAggregate => None,
    };
    append_let_step(m_text, "Pivoted Column", |prev| {
        let distinct_expr = match &spec.pivot_values {
            Some(vals) if !vals.is_empty() => format!("{{{}}}", m_string_list(vals)),
            _ => format!("List.Distinct(Table.Column({prev}, {names_lit}))"),
        };
        match agg_fn {
            Some(agg) => {
                format!("Table.Pivot({prev}, {distinct_expr}, {names_lit}, {values_lit}, {agg})")
            }
            None => format!("Table.Pivot({prev}, {distinct_expr}, {names_lit}, {values_lit})"),
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UnpivotMode {
    Selected,
    Other,
    OnlySelected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnpivotSpec {
    pub mode: UnpivotMode,
    pub columns: Vec<String>,
    pub attribute_name: Option<String>,
    pub value_name: Option<String>,
}

/// Generates M for `Table.Unpivot` / `Table.UnpivotOtherColumns`.
pub fn generate_unpivot_m(
    m_text: &str,
    spec: &UnpivotSpec,
) -> Result<(String, String), SessionError> {
    if spec.columns.is_empty() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Unpivot requires at least one column.",
        )));
    }
    let cols = m_string_list(&spec.columns);
    let attr = m_string_literal(
        spec.attribute_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Attribute"),
    );
    let val = m_string_literal(
        spec.value_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Value"),
    );
    let (step_base, fn_name) = match spec.mode {
        UnpivotMode::Other => ("Unpivoted Other Columns", "Table.UnpivotOtherColumns"),
        UnpivotMode::Selected | UnpivotMode::OnlySelected => ("Unpivoted Columns", "Table.Unpivot"),
    };
    append_let_step(m_text, step_base, |prev| {
        format!("{fn_name}({prev}, {{{cols}}}, {attr}, {val})")
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionalClause {
    pub column: String,
    pub operator: String,
    pub value: String,
    #[serde(default)]
    pub value_is_column: bool,
    pub output: String,
    #[serde(default)]
    pub output_is_column: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionalColumnSpec {
    pub new_column_name: String,
    pub clauses: Vec<ConditionalClause>,
    pub else_value: String,
    #[serde(default)]
    pub else_is_column: bool,
}

fn format_m_operand(raw: &str, is_column: bool) -> String {
    if is_column {
        format!("[{}]", raw.replace(']', "]]"))
    } else if raw.eq_ignore_ascii_case("null") {
        "null".to_owned()
    } else if raw.eq_ignore_ascii_case("true") {
        "true".to_owned()
    } else if raw.eq_ignore_ascii_case("false") {
        "false".to_owned()
    } else if raw.trim().parse::<f64>().is_ok() {
        raw.trim().to_owned()
    } else {
        m_string_literal(raw)
    }
}

/// Generates M for `Table.AddColumn(Prev, "NewCol", each if ... then ... else ...)`.
pub fn generate_conditional_column_m(
    m_text: &str,
    spec: &ConditionalColumnSpec,
) -> Result<(String, String), SessionError> {
    if spec.clauses.is_empty() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Conditional column requires at least one clause.",
        )));
    }
    let mut cond_expr = String::new();
    for (idx, c) in spec.clauses.iter().enumerate() {
        let col_ref = format!("[{}]", c.column.replace(']', "]]"));
        let rhs = format_m_operand(&c.value, c.value_is_column);
        let pred = match c.operator.as_str() {
            "equals" => format!("{col_ref} = {rhs}"),
            "notEquals" => format!("{col_ref} <> {rhs}"),
            "greaterThan" => format!("{col_ref} > {rhs}"),
            "greaterThanOrEqual" => format!("{col_ref} >= {rhs}"),
            "lessThan" => format!("{col_ref} < {rhs}"),
            "lessThanOrEqual" => format!("{col_ref} <= {rhs}"),
            "beginsWith" => format!("Text.StartsWith({col_ref}, {rhs})"),
            "endsWith" => format!("Text.EndsWith({col_ref}, {rhs})"),
            "contains" => format!("Text.Contains({col_ref}, {rhs})"),
            "notContains" => format!("not Text.Contains({col_ref}, {rhs})"),
            "isNull" => format!("{col_ref} = null"),
            "isNotNull" => format!("{col_ref} <> null"),
            other => {
                return Err(SessionError::M(pbi_m::MError::expression(format!(
                    "Unsupported conditional operator '{other}'."
                ))));
            }
        };
        let out = format_m_operand(&c.output, c.output_is_column);
        if idx == 0 {
            cond_expr.push_str(&format!("if {pred} then {out}"));
        } else {
            cond_expr.push_str(&format!(" else if {pred} then {out}"));
        }
    }
    let else_expr = format_m_operand(&spec.else_value, spec.else_is_column);
    cond_expr.push_str(&format!(" else {else_expr}"));

    let col_lit = m_string_literal(&spec.new_column_name);
    append_let_step(m_text, "Added Conditional Column", |prev| {
        format!("Table.AddColumn({prev}, {col_lit}, each {cond_expr})")
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexColumnSpec {
    pub new_column_name: Option<String>,
    pub start: i64,
    pub increment: i64,
}

/// Generates M for `Table.AddIndexColumn(Prev, "Index", start, increment, Int64.Type)`.
pub fn generate_index_column_m(
    m_text: &str,
    spec: &IndexColumnSpec,
) -> Result<(String, String), SessionError> {
    let col_name = spec
        .new_column_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Index");
    let col_lit = m_string_literal(col_name);
    append_let_step(m_text, "Added Index", |prev| {
        format!(
            "Table.AddIndexColumn({prev}, {col_lit}, {}, {}, Int64.Type)",
            spec.start, spec.increment
        )
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryDepNode {
    pub id: String,
    pub kind: String,
    pub load_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryDepEdge {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryDependencies {
    pub nodes: Vec<QueryDepNode>,
    pub edges: Vec<QueryDepEdge>,
}

fn extract_source_path_arg(m_text: &str, call_span: pbi_m::Span) -> Option<String> {
    let slice = m_text.get(call_span.start..call_span.end)?;
    let open = slice.find('(')?;
    let after = slice[open + 1..].trim_start();
    if let Some(rest) = after.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    out.push('"');
                } else {
                    return Some(out);
                }
            } else {
                out.push(c);
            }
        }
    }
    None
}

fn is_data_source_connector(callee: &str) -> Option<&'static str> {
    match callee {
        "File.Contents" => Some("file"),
        "Folder.Files" | "Folder.Contents" => Some("folder"),
        "Excel.Workbook" => Some("excel"),
        "Pdf.Tables" => Some("pdf"),
        "Csv.Document" => Some("csv"),
        "Parquet.Document" => Some("parquet"),
        "Json.Document" => Some("json"),
        "Xml.Tables" | "Xml.Document" => Some("xml"),
        "AzureStorage.Blobs" => Some("azureBlob"),
        "Web.Contents" => Some("web"),
        "Sql.Database" => Some("sql"),
        _ => None,
    }
}

/// Computes the Power Query dependency graph across M tables, shared expressions,
/// parameters, functions, and external data source calls.
pub fn compute_query_dependencies(model: &pbi_model::Model) -> QueryDependencies {
    let mut nodes: Vec<QueryDepNode> = Vec::new();
    let mut queries: Vec<(String, String)> = Vec::new();

    for e in &model.expressions {
        if e.kind != pbi_model::ExpressionKind::M {
            continue;
        }
        let kind = if e.is_parameter() {
            "parameter"
        } else if e.expression.trim_start().starts_with('(') {
            "function"
        } else {
            "expression"
        };
        nodes.push(QueryDepNode {
            id: e.name.clone(),
            kind: kind.to_owned(),
            load_enabled: false,
            query_group: e.query_group.clone(),
            source_kind: None,
            source_path: None,
        });
        queries.push((
            e.name.clone(),
            pbi_model::NamedExpression::full_expression(e),
        ));
    }

    for t in &model.tables {
        let mut m_expr = None;
        let mut qg = None;
        for p in &t.partitions {
            if let pbi_model::PartitionSource::M { expression } = &p.source {
                m_expr = Some(expression.clone());
                qg = p.query_group.clone();
                break;
            }
        }
        let Some(expr) = m_expr else {
            continue;
        };
        if !nodes.iter().any(|n| pbi_model::names_eq(&n.id, &t.name)) {
            nodes.push(QueryDepNode {
                id: t.name.clone(),
                kind: "table".to_owned(),
                load_enabled: true,
                query_group: qg,
                source_kind: None,
                source_path: None,
            });
            queries.push((t.name.clone(), expr));
        }
    }

    let query_names: Vec<String> = queries.iter().map(|(n, _)| n.clone()).collect();
    let mut edges: Vec<QueryDepEdge> = Vec::new();
    let mut seen_edges: HashSet<(String, String)> = HashSet::new();
    let mut seen_sources: HashSet<String> = HashSet::new();

    for (target_id, m_text) in &queries {
        let Ok(ast) = pbi_m::parse_expression(m_text) else {
            continue;
        };
        let free = pbi_m::free_names(&ast);
        for name in &free.free {
            if let Some(dep_name) = query_names
                .iter()
                .find(|q| pbi_model::names_eq(q, &name.text) && !pbi_model::names_eq(q, target_id))
            {
                let key = (dep_name.clone(), target_id.clone());
                if seen_edges.insert(key) {
                    edges.push(QueryDepEdge {
                        from: dep_name.clone(),
                        to: target_id.clone(),
                    });
                }
            }
        }
        for call in &free.calls {
            let Some(source_kind) = is_data_source_connector(&call.name.text) else {
                continue;
            };
            let source_path = extract_source_path_arg(m_text, call.span);
            let source_id = match &source_path {
                Some(p) => format!("source:{source_kind}:{p}"),
                None => format!("source:{source_kind}"),
            };
            if seen_sources.insert(source_id.clone()) {
                nodes.push(QueryDepNode {
                    id: source_id.clone(),
                    kind: "dataSource".to_owned(),
                    load_enabled: false,
                    query_group: None,
                    source_kind: Some(source_kind.to_owned()),
                    source_path,
                });
            }
            let key = (source_id.clone(), target_id.clone());
            if seen_edges.insert(key) {
                edges.push(QueryDepEdge {
                    from: source_id,
                    to: target_id.clone(),
                });
            }
        }
    }

    QueryDependencies { nodes, edges }
}
