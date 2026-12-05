//! Visual calculations applied after a visual's DataView is queried.
//!
//! Reads `visual.extra["visualCalculations"]` (array of
//! `{ name, expression, formatString?, hidden? }`), evaluates each DAX
//! expression over the visual's [`DataView`] via
//! [`pbi_dax::evaluate_visual_calc`], and appends the resulting column or
//! series to the [`DataView`].

use std::sync::Arc;

use pbi_dax::{VisualCalcGrid, evaluate_visual_calc, format_value};
use pbi_engine::Value;
use pbi_model::{DataType, Visual};
use serde::{Deserialize, Serialize};

use super::QueryEnv;
use crate::dataview::{
    CellValue, ColumnMeta, DataView, DataViewKind, FieldRef, FieldRefKind, MatrixNode, ValueColumn,
};

/// One visual calculation stored on `visual.extra["visualCalculations"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualCalcSpec {
    pub name: String,
    pub expression: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format_string: Option<String>,
    #[serde(default)]
    pub hidden: bool,
}

/// Reads the visual calculations defined on `visual`.
pub fn specs_of(visual: &Visual) -> Vec<VisualCalcSpec> {
    let Some(prop) = visual.extra.get("visualCalculations") else {
        return Vec::new();
    };
    let json = prop.to_json();
    serde_json::from_value::<Vec<VisualCalcSpec>>(json).unwrap_or_default()
}

fn cell_from_value(val: Value, format_str: Option<&str>) -> CellValue {
    let formatted = match &val {
        Value::Blank => String::new(),
        other => format_value(other, format_str, "en-US"),
    };
    CellValue {
        raw: val,
        formatted,
        format: format_str.map(str::to_owned),
    }
}

fn new_meta(spec: &VisualCalcSpec, role: &str) -> ColumnMeta {
    ColumnMeta {
        display_name: spec.name.clone(),
        query_ref: format!("VisualCalc.{}", spec.name),
        source: FieldRef {
            kind: FieldRefKind::Measure,
            entity: None,
            property: Some(spec.name.clone()),
            aggregation: None,
            hierarchy: None,
            source_name: spec.expression.clone(),
        },
        data_type: Some(DataType::Double),
        is_measure: true,
        format_string: spec.format_string.clone(),
        expression: Some(spec.expression.clone()),
        sort: None,
        sort_order: None,
        roles: vec![role.to_owned()],
        hidden: spec.hidden,
    }
}

/// Applies any visual calculations on `visual` to `dv`.
pub fn apply(env: &QueryEnv, visual: &Visual, mut dv: DataView) -> DataView {
    let specs = specs_of(visual);
    if specs.is_empty() {
        return dv;
    }

    match dv.kind {
        DataViewKind::Table => {
            if let Some(ref mut table) = dv.table {
                for spec in &specs {
                    let columns: Vec<String> = table
                        .columns
                        .iter()
                        .filter_map(|&idx| dv.metadata.get(idx).map(|m| m.display_name.clone()))
                        .collect();
                    let rows: Vec<Vec<Value>> = table
                        .rows
                        .iter()
                        .map(|r| r.iter().map(|c| c.raw.clone()).collect())
                        .collect();
                    let levels = vec![1; rows.len()];
                    let parents = vec![None; rows.len()];
                    let grid = Arc::new(VisualCalcGrid {
                        columns,
                        rows,
                        levels,
                        parents,
                    });
                    let values = match evaluate_visual_calc(
                        &env.snapshot,
                        &env.model,
                        &spec.expression,
                        &grid,
                    ) {
                        Ok(v) => v,
                        Err(_) => vec![Value::Blank; grid.rows.len()],
                    };
                    let meta_idx = dv.metadata.len();
                    dv.metadata.push(new_meta(spec, "Values"));
                    table.columns.push(meta_idx);
                    for (row, val) in table.rows.iter_mut().zip(values) {
                        row.push(cell_from_value(val, spec.format_string.as_deref()));
                    }
                    if let Some(ref mut totals) = table.totals {
                        totals.push(cell_from_value(Value::Blank, spec.format_string.as_deref()));
                    }
                }
            }
        }
        DataViewKind::Categorical => {
            if let Some(ref mut cat) = dv.categorical {
                let row_count = cat.len();
                for spec in &specs {
                    let mut columns: Vec<String> = Vec::new();
                    for c in &cat.categories {
                        if let Some(m) = dv.metadata.get(c.meta_idx) {
                            columns.push(m.display_name.clone());
                        }
                    }
                    for v in &cat.values {
                        if let Some(m) = dv.metadata.get(v.meta_idx) {
                            columns.push(m.display_name.clone());
                        }
                    }
                    let mut rows = Vec::with_capacity(row_count);
                    for r in 0..row_count {
                        let mut row = Vec::with_capacity(columns.len());
                        for c in &cat.categories {
                            row.push(
                                c.values
                                    .get(r)
                                    .map(|cv| cv.raw.clone())
                                    .unwrap_or(Value::Blank),
                            );
                        }
                        for v in &cat.values {
                            row.push(
                                v.values
                                    .get(r)
                                    .map(|cv| cv.raw.clone())
                                    .unwrap_or(Value::Blank),
                            );
                        }
                        rows.push(row);
                    }
                    let grid = Arc::new(VisualCalcGrid {
                        columns,
                        rows,
                        levels: vec![1; row_count],
                        parents: vec![None; row_count],
                    });
                    let values = match evaluate_visual_calc(
                        &env.snapshot,
                        &env.model,
                        &spec.expression,
                        &grid,
                    ) {
                        Ok(v) => v,
                        Err(_) => vec![Value::Blank; row_count],
                    };
                    let meta_idx = dv.metadata.len();
                    dv.metadata.push(new_meta(spec, "Y"));
                    cat.values.push(ValueColumn {
                        meta_idx,
                        series: None,
                        values: values
                            .into_iter()
                            .map(|v| cell_from_value(v, spec.format_string.as_deref()))
                            .collect(),
                        highlights: None,
                    });
                }
            }
        }
        DataViewKind::Matrix => {
            if let Some(ref mut matrix) = dv.matrix {
                for (val_count, spec) in (matrix.values.len()..).zip(specs.iter()) {
                    let mut columns: Vec<String> = vec!["Row".to_owned()];
                    for &m_idx in &matrix.values {
                        if let Some(m) = dv.metadata.get(m_idx) {
                            columns.push(m.display_name.clone());
                        }
                    }
                    let mut rows: Vec<Vec<Value>> = Vec::new();
                    let mut levels: Vec<usize> = Vec::new();
                    let mut parents: Vec<Option<usize>> = Vec::new();

                    fn collect_nodes(
                        node: &MatrixNode,
                        parent: Option<usize>,
                        val_count: usize,
                        rows: &mut Vec<Vec<Value>>,
                        levels: &mut Vec<usize>,
                        parents: &mut Vec<Option<usize>>,
                    ) {
                        let idx = rows.len();
                        let lvl = node.level.map(|l| l + 1).unwrap_or(0);
                        let mut row = Vec::with_capacity(1 + val_count);
                        row.push(
                            node.value
                                .as_ref()
                                .map(|c| c.raw.clone())
                                .unwrap_or(Value::Blank),
                        );
                        for v in 0..val_count {
                            row.push(
                                node.cells
                                    .get(v)
                                    .map(|c| c.raw.clone())
                                    .unwrap_or(Value::Blank),
                            );
                        }
                        rows.push(row);
                        levels.push(lvl);
                        parents.push(parent);
                        for child in &node.children {
                            collect_nodes(child, Some(idx), val_count, rows, levels, parents);
                        }
                    }

                    collect_nodes(
                        &matrix.rows,
                        None,
                        val_count,
                        &mut rows,
                        &mut levels,
                        &mut parents,
                    );

                    let grid = Arc::new(VisualCalcGrid {
                        columns,
                        rows,
                        levels,
                        parents,
                    });
                    let values = match evaluate_visual_calc(
                        &env.snapshot,
                        &env.model,
                        &spec.expression,
                        &grid,
                    ) {
                        Ok(v) => v,
                        Err(_) => vec![Value::Blank; grid.rows.len()],
                    };

                    let col_count = matrix.columns.len().max(1);
                    let mut cursor = 0_usize;
                    fn write_nodes(
                        node: &mut MatrixNode,
                        values: &[Value],
                        cursor: &mut usize,
                        col_count: usize,
                        fmt: Option<&str>,
                    ) {
                        let val = values.get(*cursor).cloned().unwrap_or(Value::Blank);
                        *cursor += 1;
                        let mut next_cells = Vec::with_capacity(node.cells.len() + col_count);
                        let old_val_count = node.cells.len().checked_div(col_count).unwrap_or(0);
                        for c in 0..col_count {
                            let start = c * old_val_count;
                            let end = (start + old_val_count).min(node.cells.len());
                            if start < end {
                                next_cells.extend_from_slice(&node.cells[start..end]);
                            }
                            next_cells.push(cell_from_value(
                                if c == 0 { val.clone() } else { Value::Blank },
                                fmt,
                            ));
                        }
                        node.cells = next_cells;
                        for child in &mut node.children {
                            write_nodes(child, values, cursor, col_count, fmt);
                        }
                    }

                    write_nodes(
                        &mut matrix.rows,
                        &values,
                        &mut cursor,
                        col_count,
                        spec.format_string.as_deref(),
                    );
                    let meta_idx = dv.metadata.len();
                    dv.metadata.push(new_meta(spec, "Values"));
                    matrix.values.push(meta_idx);
                }
            }
        }
        DataViewKind::Empty | DataViewKind::Single => {}
    }

    dv
}
