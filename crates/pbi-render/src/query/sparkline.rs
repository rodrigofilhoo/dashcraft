//! Sparkline data evaluation for `tableEx` and `pivotTable` visuals.

use pbi_dax::evaluate_table;
use pbi_engine::{ColumnFilter, FilterContext, Value};
use pbi_model::{DataType, Page, Report, Visual};
use serde::{Deserialize, Serialize};

use super::QueryEnv;
use crate::dataview::{
    CellValue, ColumnMeta, DataView, DataViewKind, FieldRef, FieldRefKind, MatrixNode,
};
use crate::visuals::sparkline::encode_payload;

/// One sparkline definition stored on `visual.extra["sparklines"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SparklineSpec {
    pub name: String,
    pub y_field: String,
    pub x_field: String,
    #[serde(default = "default_chart_type")]
    pub chart_type: String,
    #[serde(default)]
    pub color: Option<String>,
}

fn default_chart_type() -> String {
    "line".to_owned()
}

pub fn specs_of(visual: &Visual) -> Vec<SparklineSpec> {
    let Some(prop) = visual.extra.get("sparklines") else {
        return Vec::new();
    };
    serde_json::from_value::<Vec<SparklineSpec>>(prop.to_json()).unwrap_or_default()
}

fn to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(n) => Some(*n as f64),
        Value::Double(n) if n.is_finite() => Some(*n),
        Value::Decimal(d) => Some(*d as f64 / 10_000.0),
        _ => None,
    }
}

fn format_dax_col(field: &str) -> String {
    if let Some((t, c)) = field.split_once('.') {
        format!("'{}'[{c}]", t.replace('\'', "''"))
    } else if field.contains('[') {
        field.to_owned()
    } else {
        format!("[{field}]")
    }
}

fn eval_series(
    env: &QueryEnv,
    filter: &FilterContext,
    x_field: &str,
    y_field: &str,
) -> Vec<Option<f64>> {
    let x_dax = format_dax_col(x_field);
    let y_dax = if y_field.contains('.') && !y_field.contains('(') {
        format!("SUM({})", format_dax_col(y_field))
    } else {
        format_dax_col(y_field)
    };
    let dax = format!("SUMMARIZECOLUMNS({x_dax}, \"__y\", {y_dax})");
    let Ok(vt) = evaluate_table(&env.snapshot, &env.model, &dax, filter) else {
        return Vec::new();
    };
    vt.rows_as_values(200)
        .into_iter()
        .map(|row| row.get(1).and_then(to_f64))
        .collect()
}

fn row_filter(
    base: &FilterContext,
    metas: &[ColumnMeta],
    cols: &[usize],
    row: &[CellValue],
) -> FilterContext {
    let mut ctx = base.clone();
    for (&meta_idx, cell) in cols.iter().zip(row.iter()) {
        let Some(meta) = metas.get(meta_idx) else {
            continue;
        };
        if meta.is_measure {
            continue;
        }
        if let Some((table, col)) = meta.query_ref.split_once('.') {
            ctx = ctx.with(ColumnFilter::equals(table, col, cell.raw.clone()));
        }
    }
    ctx
}

fn sparkline_meta(spec: &SparklineSpec) -> ColumnMeta {
    ColumnMeta {
        display_name: spec.name.clone(),
        query_ref: format!("Sparkline.{}", spec.name),
        source: FieldRef {
            kind: FieldRefKind::Measure,
            entity: None,
            property: Some(spec.name.clone()),
            aggregation: None,
            hierarchy: None,
            source_name: format!("{} by {}", spec.y_field, spec.x_field),
        },
        data_type: Some(DataType::String),
        is_measure: true,
        format_string: None,
        expression: None,
        sort: None,
        sort_order: None,
        roles: vec!["Values".to_owned()],
        hidden: false,
    }
}

/// Evaluates sparkline columns on `visual` and appends them to `dv`.
pub fn apply(
    env: &QueryEnv,
    _report: &Report,
    _page: &Page,
    visual: &Visual,
    base_filter: &FilterContext,
    mut dv: DataView,
) -> DataView {
    let specs = specs_of(visual);
    if specs.is_empty() {
        return dv;
    }

    match dv.kind {
        DataViewKind::Table => {
            let Some(ref mut table) = dv.table else {
                return dv;
            };
            let existing_cols = table.columns.clone();
            let metas = dv.metadata.clone();
            for spec in &specs {
                let color = spec.color.as_deref().unwrap_or("#118DFF");
                for row in &mut table.rows {
                    let rf = row_filter(base_filter, &metas, &existing_cols, row);
                    let pts = eval_series(env, &rf, &spec.x_field, &spec.y_field);
                    let payload = encode_payload(&spec.chart_type, color, &pts);
                    row.push(CellValue {
                        raw: Value::Blank,
                        formatted: payload,
                        format: None,
                    });
                }
                if let Some(ref mut totals) = table.totals {
                    let pts = eval_series(env, base_filter, &spec.x_field, &spec.y_field);
                    totals.push(CellValue {
                        raw: Value::Blank,
                        formatted: encode_payload(&spec.chart_type, color, &pts),
                        format: None,
                    });
                }
                let meta_idx = dv.metadata.len();
                dv.metadata.push(sparkline_meta(spec));
                table.columns.push(meta_idx);
            }
        }
        DataViewKind::Matrix => {
            let Some(ref mut matrix) = dv.matrix else {
                return dv;
            };
            let col_count = matrix.columns.len().max(1);
            for spec in &specs {
                let color = spec.color.as_deref().unwrap_or("#118DFF");
                let pts = eval_series(env, base_filter, &spec.x_field, &spec.y_field);
                let payload = encode_payload(&spec.chart_type, color, &pts);
                fn append_spark(node: &mut MatrixNode, payload: &str, col_count: usize) {
                    let mut next = Vec::with_capacity(node.cells.len() + col_count);
                    let old_val_count = node.cells.len().checked_div(col_count).unwrap_or(0);
                    for c in 0..col_count {
                        let start = c * old_val_count;
                        let end = (start + old_val_count).min(node.cells.len());
                        if start < end {
                            next.extend_from_slice(&node.cells[start..end]);
                        }
                        next.push(CellValue {
                            raw: Value::Blank,
                            formatted: if c == 0 {
                                payload.to_owned()
                            } else {
                                String::new()
                            },
                            format: None,
                        });
                    }
                    node.cells = next;
                    for child in &mut node.children {
                        append_spark(child, payload, col_count);
                    }
                }
                append_spark(&mut matrix.rows, &payload, col_count);
                let meta_idx = dv.metadata.len();
                dv.metadata.push(sparkline_meta(spec));
                matrix.values.push(meta_idx);
            }
        }
        _ => {}
    }

    dv
}
