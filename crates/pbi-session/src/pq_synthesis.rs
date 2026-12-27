//! Deterministic FlashFill-style synthesis for Power Query "Column from Examples".

use std::collections::HashSet;

use indexmap::IndexMap;
use pbi_m::{Engine, EvalOptions, Value};
use serde::{Deserialize, Serialize};

use crate::error::SessionError;
use crate::pq::{m_string_literal, parse_let_steps};

const MAX_PREVIEW_ROWS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnExample {
    pub row_index: usize,
    pub expected: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnFromExamplesResult {
    pub inferred_m_expression: String,
    pub preview_values: Vec<Option<String>>,
    pub confidence: f64,
}

struct Candidate {
    m_expr: String,
    simplicity_score: f64,
}

fn col_ref(name: &str) -> String {
    format!("[{}]", name.replace(']', "]]"))
}

fn value_to_display(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::Text(s) => Some(s.to_string()),
        Value::Number(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                Some(format!("{}", *n as i64))
            } else {
                Some(format!("{n}"))
            }
        }
        Value::Logical(b) => Some(if *b { "true" } else { "false" }.to_owned()),
        Value::Date(d) => Some(d.format("%Y-%m-%d").to_string()),
        Value::DateTime(dt) => Some(dt.format("%Y-%m-%dT%H:%M:%S").to_string()),
        Value::DateTimeZone(dtz) => Some(dtz.to_rfc3339()),
        Value::Time(t) => Some(t.format("%H:%M:%S").to_string()),
        other => Some(format!("{other:?}")),
    }
}

fn to_title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut cap_next = true;
    for ch in s.chars() {
        if !ch.is_alphanumeric() {
            out.push(ch);
            cap_next = true;
        } else if cap_next {
            for up in ch.to_uppercase() {
                out.push(up);
            }
            cap_next = false;
        } else {
            for lo in ch.to_lowercase() {
                out.push(lo);
            }
        }
    }
    out
}

/// Synthesizes an M row expression (`each ...`) from user-provided row examples
/// and evaluates it on up to 200 preview rows of `m_text`.
pub fn infer_column_from_examples(
    m_text: &str,
    shared: &IndexMap<String, String>,
    eval_opts: EvalOptions,
    source_columns: Option<&[String]>,
    examples: &[ColumnExample],
) -> Result<ColumnFromExamplesResult, SessionError> {
    if examples.is_empty() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Column from Examples requires at least one example.",
        )));
    }

    let engine = Engine::new(eval_opts);
    let val = engine.evaluate_query(m_text, shared)?;
    let Some(table) = val.as_table() else {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Column from Examples requires a table-valued query.",
        )));
    };

    let row_count = table.row_count().min(MAX_PREVIEW_ROWS);
    if row_count == 0 {
        return Err(SessionError::M(pbi_m::MError::expression(
            "Cannot infer column from an empty table.",
        )));
    }
    for ex in examples {
        if ex.row_index >= row_count {
            return Err(SessionError::M(pbi_m::MError::expression(format!(
                "Example rowIndex {} is out of range (preview has {row_count} rows).",
                ex.row_index
            ))));
        }
    }

    let all_cols = table.column_names();
    let candidate_cols: Vec<(usize, String)> = all_cols
        .iter()
        .enumerate()
        .filter(|(_, name)| {
            source_columns
                .filter(|sc| !sc.is_empty())
                .is_none_or(|sc| sc.iter().any(|s| s.eq_ignore_ascii_case(name)))
        })
        .map(|(i, n)| (i, n.to_string()))
        .collect();

    if candidate_cols.is_empty() {
        return Err(SessionError::M(pbi_m::MError::expression(
            "No matching source columns found for Column from Examples.",
        )));
    }

    // Collect string representations for example rows per candidate column.
    let cell_str = |row: usize, col: usize| -> Option<String> {
        table
            .cell(row, col)
            .and_then(|l| l.as_value())
            .and_then(value_to_display)
    };
    let cell_val = |row: usize, col: usize| -> Option<Value> {
        table.cell(row, col).and_then(|l| l.as_value().cloned())
    };

    let mut candidates: Vec<Candidate> = Vec::new();
    let mut seen_exprs: HashSet<String> = HashSet::new();
    let mut push_cand = |m_expr: String, simplicity_score: f64| {
        if seen_exprs.insert(m_expr.clone()) {
            candidates.push(Candidate {
                m_expr,
                simplicity_score,
            });
        }
    };

    // 1. Single-column transforms.
    for &(col_idx, ref col_name) in &candidate_cols {
        let cr = col_ref(col_name);

        // Direct copy
        if examples
            .iter()
            .all(|ex| cell_str(ex.row_index, col_idx).as_deref() == Some(ex.expected.as_str()))
        {
            push_cand(cr.clone(), 0.98);
        }

        // Trim / Upper / Lower / Proper
        if examples.iter().all(|ex| {
            cell_str(ex.row_index, col_idx)
                .map(|s| s.trim().to_owned())
                .as_deref()
                == Some(ex.expected.as_str())
        }) {
            push_cand(format!("Text.Trim(Text.From({cr}))"), 0.94);
        }
        if examples.iter().all(|ex| {
            cell_str(ex.row_index, col_idx)
                .map(|s| s.to_uppercase())
                .as_deref()
                == Some(ex.expected.as_str())
        }) {
            push_cand(format!("Text.Upper(Text.From({cr}))"), 0.93);
        }
        if examples.iter().all(|ex| {
            cell_str(ex.row_index, col_idx)
                .map(|s| s.to_lowercase())
                .as_deref()
                == Some(ex.expected.as_str())
        }) {
            push_cand(format!("Text.Lower(Text.From({cr}))"), 0.93);
        }
        if examples.iter().all(|ex| {
            cell_str(ex.row_index, col_idx)
                .map(|s| to_title_case(&s))
                .as_deref()
                == Some(ex.expected.as_str())
        }) {
            push_cand(format!("Text.Proper(Text.From({cr}))"), 0.91);
        }

        // Delimiter extractions
        let delims = [
            " ", "-", "_", "/", "@", ".", ",", ":", ";", "|", "(", ")", "[", "]",
        ];
        for d in delims {
            if examples.iter().all(|ex| {
                cell_str(ex.row_index, col_idx).is_some_and(|s| {
                    s.split_once(d)
                        .is_some_and(|(before, _)| before == ex.expected)
                })
            }) {
                push_cand(
                    format!(
                        "Text.BeforeDelimiter(Text.From({cr}), {})",
                        m_string_literal(d)
                    ),
                    0.90,
                );
            }
            if examples.iter().all(|ex| {
                cell_str(ex.row_index, col_idx).is_some_and(|s| {
                    s.split_once(d)
                        .is_some_and(|(_, after)| after == ex.expected)
                })
            }) {
                push_cand(
                    format!(
                        "Text.AfterDelimiter(Text.From({cr}), {})",
                        m_string_literal(d)
                    ),
                    0.90,
                );
            }
        }
        for &d1 in &delims[..8] {
            for &d2 in &delims[..8] {
                if examples.iter().all(|ex| {
                    cell_str(ex.row_index, col_idx).is_some_and(|s| {
                        s.split_once(d1).is_some_and(|(_, rest)| {
                            rest.split_once(d2)
                                .is_some_and(|(mid, _)| mid == ex.expected)
                        })
                    })
                }) {
                    push_cand(
                        format!(
                            "Text.BetweenDelimiters(Text.From({cr}), {}, {})",
                            m_string_literal(d1),
                            m_string_literal(d2)
                        ),
                        0.87,
                    );
                }
            }
        }

        // Fixed substring: Start / End / Middle
        let first_ex = &examples[0];
        let exp_chars = first_ex.expected.chars().count();
        if exp_chars > 0 {
            if examples.iter().all(|ex| {
                cell_str(ex.row_index, col_idx).is_some_and(|s| {
                    let prefix: String = s.chars().take(exp_chars).collect();
                    prefix == ex.expected
                })
            }) {
                push_cand(format!("Text.Start(Text.From({cr}), {exp_chars})"), 0.88);
            }
            if examples.iter().all(|ex| {
                cell_str(ex.row_index, col_idx).is_some_and(|s| {
                    let chars: Vec<char> = s.chars().collect();
                    chars.len() >= exp_chars
                        && chars[chars.len() - exp_chars..].iter().collect::<String>()
                            == ex.expected
                })
            }) {
                push_cand(format!("Text.End(Text.From({cr}), {exp_chars})"), 0.88);
            }
            if let Some(first_src) = cell_str(first_ex.row_index, col_idx) {
                let first_chars: Vec<char> = first_src.chars().collect();
                let exp_vec: Vec<char> = first_ex.expected.chars().collect();
                if first_chars.len() >= exp_vec.len() {
                    for start in 1..=(first_chars.len() - exp_vec.len()) {
                        if first_chars[start..start + exp_vec.len()] == exp_vec[..]
                            && examples.iter().all(|ex| {
                                cell_str(ex.row_index, col_idx).is_some_and(|s| {
                                    let c: Vec<char> = s.chars().collect();
                                    c.len() >= start + exp_vec.len()
                                        && c[start..start + exp_vec.len()]
                                            .iter()
                                            .collect::<String>()
                                            == ex.expected
                                })
                            })
                        {
                            push_cand(
                                format!("Text.Middle(Text.From({cr}), {start}, {exp_chars})"),
                                0.85,
                            );
                            break;
                        }
                    }
                }
            }
        }

        // Date / DateTime extractions
        if matches!(
            cell_val(first_ex.row_index, col_idx),
            Some(Value::Date(_) | Value::DateTime(_) | Value::DateTimeZone(_))
        ) {
            push_cand(format!("Text.From(Date.Year({cr}))"), 0.89);
            push_cand(format!("Text.From(Date.Month({cr}))"), 0.89);
            push_cand(format!("Date.MonthName({cr})"), 0.89);
            push_cand(format!("Text.From(Date.Day({cr}))"), 0.89);
            push_cand(format!("Date.ToText({cr}, \"yyyy-MM\")"), 0.86);
            push_cand(format!("Date.ToText({cr}, \"yyyy-MM-dd\")"), 0.86);
        }

        // Numeric rounding & simple constant arithmetic
        if let Some(Value::Number(first_n)) = cell_val(first_ex.row_index, col_idx)
            && let Ok(exp_n) = first_ex.expected.trim().parse::<f64>()
        {
            for digits in [0, 1, 2] {
                let factor = 10_f64.powi(digits);
                if (first_n * factor).round() / factor == exp_n {
                    push_cand(format!("Text.From(Number.Round({cr}, {digits}))"), 0.86);
                }
            }
            let diff = exp_n - first_n;
            if diff != 0.0 && diff.is_finite() {
                let op = if diff > 0.0 {
                    format!("{cr} + {diff}")
                } else {
                    format!("{cr} - {}", diff.abs())
                };
                push_cand(format!("Text.From({op})"), 0.82);
            }
            if first_n != 0.0 {
                let ratio = exp_n / first_n;
                if ratio != 1.0 && ratio.is_finite() && (ratio * 1000.0).fract().abs() < 1e-9 {
                    push_cand(format!("Text.From({cr} * {ratio})"), 0.82);
                }
            }
        }
    }

    // 2. Pairwise column concatenation and arithmetic.
    for &(col_a, ref name_a) in &candidate_cols {
        for &(col_b, ref name_b) in &candidate_cols {
            if col_a == col_b {
                continue;
            }
            let cr_a = col_ref(name_a);
            let cr_b = col_ref(name_b);
            let first_ex = &examples[0];
            if let (Some(va), Some(vb)) = (
                cell_str(first_ex.row_index, col_a),
                cell_str(first_ex.row_index, col_b),
            ) && let Some(rest) = first_ex.expected.strip_prefix(&va)
                && let Some(sep) = rest.strip_suffix(&vb)
                && sep.len() <= 8
                && examples.iter().all(|ex| {
                    matches!(
                        (cell_str(ex.row_index, col_a), cell_str(ex.row_index, col_b)),
                        (Some(a), Some(b)) if format!("{a}{sep}{b}") == ex.expected
                    )
                })
            {
                if sep.is_empty() {
                    push_cand(format!("Text.From({cr_a}) & Text.From({cr_b})"), 0.89);
                } else {
                    push_cand(
                        format!(
                            "Text.Combine({{Text.From({cr_a}), Text.From({cr_b})}}, {})",
                            m_string_literal(sep)
                        ),
                        0.89,
                    );
                }
            }

            if let (Some(Value::Number(_)), Some(Value::Number(_))) = (
                cell_val(first_ex.row_index, col_a),
                cell_val(first_ex.row_index, col_b),
            ) {
                push_cand(format!("Text.From({cr_a} + {cr_b})"), 0.84);
                push_cand(format!("Text.From({cr_a} - {cr_b})"), 0.84);
                push_cand(format!("Text.From({cr_a} * {cr_b})"), 0.84);
            }
        }
    }

    // 3. Simple conditional `if ... then ... else ...` when examples map to 2 distinct outputs.
    let distinct_outputs: Vec<&str> = {
        let mut set = Vec::new();
        for ex in examples {
            if !set.contains(&ex.expected.as_str()) {
                set.push(ex.expected.as_str());
            }
        }
        set
    };
    if distinct_outputs.len() == 2 && examples.len() >= 2 {
        let (out_a, out_b) = (distinct_outputs[0], distinct_outputs[1]);
        for &(col_idx, ref col_name) in &candidate_cols {
            let cr = col_ref(col_name);
            let group_a: HashSet<String> = examples
                .iter()
                .filter(|ex| ex.expected == out_a)
                .filter_map(|ex| cell_str(ex.row_index, col_idx))
                .collect();
            let group_b: HashSet<String> = examples
                .iter()
                .filter(|ex| ex.expected == out_b)
                .filter_map(|ex| cell_str(ex.row_index, col_idx))
                .collect();
            if group_a.len() == 1
                && group_a.is_disjoint(&group_b)
                && !group_b.is_empty()
                && let Some(target_val) = group_a.iter().next()
            {
                push_cand(
                    format!(
                        "if Text.From({cr}) = {} then {} else {}",
                        m_string_literal(target_val),
                        m_string_literal(out_a),
                        m_string_literal(out_b)
                    ),
                    0.78,
                );
            }
        }
    }

    // Evaluate each candidate through the real M engine on the preview table
    // and pick the highest-scoring one that matches all examples.
    candidates.sort_by(|a, b| {
        b.simplicity_score
            .partial_cmp(&a.simplicity_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let base_let = build_preview_base_m(m_text, row_count)?;
    for cand in candidates {
        let eval_m = format!(
            "let\n    __base = ({base_let}),\n    __added = Table.AddColumn(__base, \"__cfe__\", each {})\nin\n    Table.Column(__added, \"__cfe__\")",
            cand.m_expr
        );
        let Ok(Value::List(list)) = engine.evaluate_query(&eval_m, shared) else {
            continue;
        };
        let preview_values: Vec<Option<String>> = list
            .items()
            .iter()
            .take(row_count)
            .map(|l| l.as_value().and_then(value_to_display))
            .collect();
        let all_match = examples.iter().all(|ex| {
            preview_values.get(ex.row_index).and_then(|v| v.as_deref())
                == Some(ex.expected.as_str())
        });
        if all_match {
            let non_null = preview_values.iter().filter(|v| v.is_some()).count();
            let coverage = non_null as f64 / row_count.max(1) as f64;
            let ex_boost = (examples.len().min(5) as f64) * 0.01;
            let confidence = (cand.simplicity_score * 0.85 + coverage * 0.1 + ex_boost).min(0.99);
            return Ok(ColumnFromExamplesResult {
                inferred_m_expression: cand.m_expr,
                preview_values,
                confidence,
            });
        }
    }

    // Fallback: if all examples have the exact same constant value, return that constant.
    if examples
        .iter()
        .all(|ex| ex.expected == examples[0].expected)
    {
        let lit = m_string_literal(&examples[0].expected);
        let preview_values = vec![Some(examples[0].expected.clone()); row_count];
        return Ok(ColumnFromExamplesResult {
            inferred_m_expression: lit,
            preview_values,
            confidence: 0.5,
        });
    }

    Err(SessionError::M(pbi_m::MError::expression(
        "Could not synthesize an M expression matching all provided examples.",
    )))
}

fn build_preview_base_m(m_text: &str, row_count: usize) -> Result<String, SessionError> {
    let steps = parse_let_steps(m_text)?;
    if steps.len() <= 1 && !m_text.trim_start().starts_with("let") {
        return Ok(format!("Table.FirstN(({m_text}), {row_count})"));
    }
    Ok(format!("Table.FirstN(({m_text}), {row_count})"))
}
