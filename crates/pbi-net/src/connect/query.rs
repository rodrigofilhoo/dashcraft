//! Query plan (the transformation steps applied to a source table) and the
//! local evaluator used for everything a source cannot fold.
//!
//! In Power Query, M table operations build a lazy `TableValue` chain; a
//! source-specific "optimizing query visitor" (`SqlViewOptimizingQueryVisitor`,
//! `OdbcOptimizingQueryVisitor`, `HandlersOptimizingQueryVisitor` — type names
//! verified in Microsoft.MashupEngine.dll) folds the longest supported prefix
//! and the remainder is evaluated locally. This module is the independent
//! equivalent of that contract: an explicit step list + a local interpreter.

use crate::connect::sdk::{ConnectorError, Result};
use crate::connect::types::{Culture, convert};
use crate::connect::value::{CellError, Column, DataType, Schema, Table, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BinOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Add,
    Sub,
    Mul,
    Div,
    Concat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Col(String),
    Lit(Value),
    Bin(Box<Expr>, BinOp, Box<Expr>),
    Not(Box<Expr>),
    IsNull(Box<Expr>),
    /// Text.Contains / Text.StartsWith style predicates.
    Contains(Box<Expr>, String),
    StartsWith(Box<Expr>, String),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Cast(Box<Expr>, DataType),
    /// Upper-case text: an example of a function some sources fold and some don't.
    Upper(Box<Expr>),
    /// A function with no SQL translation (e.g. a custom M function): forces local evaluation.
    Opaque(String, Box<Expr>),
}

impl Expr {
    pub fn col(n: &str) -> Expr {
        Expr::Col(n.into())
    }
    pub fn lit(v: Value) -> Expr {
        Expr::Lit(v)
    }
    pub fn bin(a: Expr, op: BinOp, b: Expr) -> Expr {
        Expr::Bin(Box::new(a), op, Box::new(b))
    }
    pub fn columns(&self, out: &mut Vec<String>) {
        match self {
            Expr::Col(c) => out.push(c.clone()),
            Expr::Lit(_) => {}
            Expr::Bin(a, _, b) => {
                a.columns(out);
                b.columns(out)
            }
            Expr::Not(a)
            | Expr::IsNull(a)
            | Expr::Contains(a, _)
            | Expr::StartsWith(a, _)
            | Expr::Cast(a, _)
            | Expr::Upper(a)
            | Expr::Opaque(_, a) => a.columns(out),
            Expr::If(a, b, c) => {
                a.columns(out);
                b.columns(out);
                c.columns(out)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AggFn {
    Sum,
    Count,
    CountRows,
    Min,
    Max,
    Avg,
    CountDistinct,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Agg {
    pub name: String,
    pub func: AggFn,
    pub column: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JoinKind {
    Inner,
    LeftOuter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Step {
    SelectColumns(Vec<String>),
    RenameColumns(Vec<(String, String)>),
    Filter(Expr),
    Sort(Vec<(String, bool)>), // (column, ascending)
    Skip(usize),
    Take(usize),
    Distinct,
    AddColumn(String, Expr),
    TransformType(Vec<(String, DataType)>),
    Group(Vec<String>, Vec<Agg>),
    /// Join against another table of the same source (folds to SQL JOIN when
    /// both sides live on the same server/database).
    Join {
        right_item: Vec<String>,
        left_keys: Vec<String>,
        right_keys: Vec<String>,
        kind: JoinKind,
        prefix: String,
    },
    PromoteHeaders,
    /// Promote headers when the first row looks like a header, then detect column types
    /// (what the Power Query UI adds automatically after a flat-file / sheet source).
    AutoHeadersAndTypes(crate::connect::types::Culture),
    /// Table.Buffer / Table.StopFolding: everything after this runs locally.
    StopFolding,
    /// Merge with another *query* (possibly another source): never folds,
    /// subject to the privacy firewall.
    MergeQuery {
        query: String,
        left_keys: Vec<String>,
        right_keys: Vec<String>,
        kind: JoinKind,
        prefix: String,
    },
    /// Append another query's rows (columns matched by name).
    AppendQuery(String),
}

/// Resolver key prefix used for query references (vs. same-source items).
pub const QUERY_REF: &str = "@query";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QueryPlan {
    pub steps: Vec<Step>,
}

impl QueryPlan {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn then(mut self, s: Step) -> Self {
        self.steps.push(s);
        self
    }
    pub fn suffix(&self, from: usize) -> QueryPlan {
        QueryPlan {
            steps: self.steps[from.min(self.steps.len())..].to_vec(),
        }
    }
}

// ---------------------------------------------------------------- local evaluation

fn truthy(v: &Value) -> bool {
    matches!(v, Value::Logical(true))
}

pub fn eval_expr(e: &Expr, schema: &Schema, row: &[Value]) -> Value {
    match e {
        Expr::Col(c) => schema
            .index_of(c)
            .map(|i| row[i].clone())
            .unwrap_or_else(|| {
                err(
                    "Expression.Error",
                    &format!("The column '{c}' of the table wasn't found."),
                )
            }),
        Expr::Lit(v) => v.clone(),
        Expr::Not(a) => match eval_expr(a, schema, row) {
            Value::Logical(b) => Value::Logical(!b),
            Value::Null => Value::Null,
            _ => err("Expression.Error", "not requires a logical"),
        },
        Expr::IsNull(a) => Value::Logical(eval_expr(a, schema, row).is_null()),
        Expr::Contains(a, s) => match eval_expr(a, schema, row) {
            Value::Text(t) => Value::Logical(t.contains(s.as_str())),
            Value::Null => Value::Null,
            v => Value::Logical(v.to_string().contains(s.as_str())),
        },
        Expr::StartsWith(a, s) => match eval_expr(a, schema, row) {
            Value::Text(t) => Value::Logical(t.starts_with(s.as_str())),
            Value::Null => Value::Null,
            v => Value::Logical(v.to_string().starts_with(s.as_str())),
        },
        Expr::If(c, a, b) => {
            if truthy(&eval_expr(c, schema, row)) {
                eval_expr(a, schema, row)
            } else {
                eval_expr(b, schema, row)
            }
        }
        Expr::Cast(a, t) => convert(&eval_expr(a, schema, row), *t, Culture::EnUs),
        Expr::Upper(a) => match eval_expr(a, schema, row) {
            Value::Text(t) => Value::Text(t.to_uppercase()),
            v => v,
        },
        Expr::Opaque(_, a) => eval_expr(a, schema, row),
        Expr::Bin(a, op, b) => {
            let x = eval_expr(a, schema, row);
            let y = eval_expr(b, schema, row);
            bin(&x, op, &y)
        }
    }
}

fn err(reason: &str, msg: &str) -> Value {
    Value::Error(Box::new(CellError {
        reason: reason.into(),
        message: msg.into(),
    }))
}

fn bin(x: &Value, op: &BinOp, y: &Value) -> Value {
    use std::cmp::Ordering::*;
    match op {
        BinOp::And => match (x, y) {
            (Value::Logical(a), Value::Logical(b)) => Value::Logical(*a && *b),
            (Value::Logical(false), _) | (_, Value::Logical(false)) => Value::Logical(false),
            _ => Value::Null,
        },
        BinOp::Or => match (x, y) {
            (Value::Logical(a), Value::Logical(b)) => Value::Logical(*a || *b),
            (Value::Logical(true), _) | (_, Value::Logical(true)) => Value::Logical(true),
            _ => Value::Null,
        },
        // M semantics: comparisons with null: = and <> are defined, ordering yields null.
        BinOp::Eq => Value::Logical(x.cmp_total(y) == Equal && x.is_null() == y.is_null()),
        BinOp::Ne => Value::Logical(!(x.cmp_total(y) == Equal && x.is_null() == y.is_null())),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            if x.is_null() || y.is_null() {
                return Value::Null;
            }
            let o = x.cmp_total(y);
            Value::Logical(match op {
                BinOp::Lt => o == Less,
                BinOp::Le => o != Greater,
                BinOp::Gt => o == Greater,
                _ => o != Less,
            })
        }
        BinOp::Concat => {
            if x.is_null() || y.is_null() {
                Value::Null
            } else {
                Value::Text(format!("{x}{y}"))
            }
        }
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
            if x.is_null() || y.is_null() {
                return Value::Null;
            }
            if let (Value::Int64(a), Value::Int64(b)) = (x, y) {
                match op {
                    BinOp::Add => {
                        return a
                            .checked_add(*b)
                            .map(Value::Int64)
                            .unwrap_or(Value::Number(*a as f64 + *b as f64));
                    }
                    BinOp::Sub => {
                        return a
                            .checked_sub(*b)
                            .map(Value::Int64)
                            .unwrap_or(Value::Number(*a as f64 - *b as f64));
                    }
                    BinOp::Mul => {
                        return a
                            .checked_mul(*b)
                            .map(Value::Int64)
                            .unwrap_or(Value::Number(*a as f64 * *b as f64));
                    }
                    _ => {}
                }
            }
            match (x.as_f64(), y.as_f64()) {
                (Some(a), Some(b)) => Value::Number(match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    _ => a / b, // M: 1/0 = +infinity, not an error
                }),
                _ => err(
                    "Expression.Error",
                    &format!("We cannot apply operator to {x} and {y}"),
                ),
            }
        }
    }
}

/// Resolve a joined table (for local join evaluation).
pub type JoinResolver<'a> = dyn Fn(&[String]) -> Result<Table> + 'a;

pub fn apply_step(t: Table, step: &Step, resolve: &JoinResolver) -> Result<Table> {
    Ok(match step {
        Step::StopFolding => t,
        Step::PromoteHeaders => crate::connect::types::promote_headers_owned(t),
        Step::SelectColumns(cols) => {
            let idx: Vec<usize> = cols
                .iter()
                .map(|c| {
                    t.schema.index_of(c).ok_or_else(|| {
                        ConnectorError::Expression(format!(
                            "The column '{c}' of the table wasn't found."
                        ))
                    })
                })
                .collect::<Result<_>>()?;
            let schema = Schema::new(idx.iter().map(|&i| t.schema.columns[i].clone()).collect());
            let rows = t
                .rows
                .into_iter()
                .map(|r| idx.iter().map(|&i| r[i].clone()).collect())
                .collect();
            Table::new(schema, rows)
        }
        Step::RenameColumns(pairs) => {
            let mut t = t;
            for (from, to) in pairs {
                let i = t.schema.index_of(from).ok_or_else(|| {
                    ConnectorError::Expression(format!(
                        "The column '{from}' of the table wasn't found."
                    ))
                })?;
                t.schema.columns[i].name = to.clone();
            }
            t
        }
        Step::Filter(e) => {
            let schema = t.schema.clone();
            let rows = t
                .rows
                .into_iter()
                .filter(|r| truthy(&eval_expr(e, &schema, r)))
                .collect();
            Table::new(schema, rows)
        }
        Step::Sort(keys) => {
            let idx: Vec<(usize, bool)> = keys
                .iter()
                .filter_map(|(c, asc)| t.schema.index_of(c).map(|i| (i, *asc)))
                .collect();
            let mut t = t;
            t.rows.sort_by(|a, b| {
                for (i, asc) in &idx {
                    let o = a[*i].cmp_total(&b[*i]);
                    if o != std::cmp::Ordering::Equal {
                        return if *asc { o } else { o.reverse() };
                    }
                }
                std::cmp::Ordering::Equal
            });
            t
        }
        Step::Skip(n) => {
            let mut t = t;
            let n = (*n).min(t.rows.len());
            t.rows.drain(..n);
            t
        }
        Step::Take(n) => {
            let mut t = t;
            t.rows.truncate(*n);
            t
        }
        Step::Distinct => {
            let mut seen = std::collections::HashSet::new();
            let mut t = t;
            t.rows.retain(|r| seen.insert(format!("{r:?}")));
            t
        }
        Step::AddColumn(name, e) => {
            let mut t = t;
            let schema = t.schema.clone();
            for r in t.rows.iter_mut() {
                let v = eval_expr(e, &schema, r);
                r.push(v);
            }
            t.schema
                .columns
                .push(Column::new(name.clone(), DataType::Any));
            t
        }
        Step::TransformType(changes) => {
            let mut t = t;
            for (c, dt) in changes {
                let i = t.schema.index_of(c).ok_or_else(|| {
                    ConnectorError::Expression(format!(
                        "The column '{c}' of the table wasn't found."
                    ))
                })?;
                t.schema.columns[i].data_type = *dt;
                for r in t.rows.iter_mut() {
                    r[i] = convert(&r[i], *dt, Culture::EnUs);
                }
            }
            t
        }
        Step::Group(keys, aggs) => group(&t, keys, aggs)?,
        Step::Join {
            right_item,
            left_keys,
            right_keys,
            kind,
            prefix,
        } => {
            let right = resolve(right_item)?;
            join(&t, &right, left_keys, right_keys, *kind, prefix)?
        }
        Step::MergeQuery {
            query,
            left_keys,
            right_keys,
            kind,
            prefix,
        } => {
            let right = resolve(&[QUERY_REF.to_string(), query.clone()])?;
            join(&t, &right, left_keys, right_keys, *kind, prefix)?
        }
        Step::AppendQuery(query) => {
            let other = resolve(&[QUERY_REF.to_string(), query.clone()])?;
            let mut t = t;
            for c in &other.schema.columns {
                if t.schema.index_of(&c.name).is_none() {
                    t.schema
                        .columns
                        .push(Column::new(c.name.clone(), DataType::Any));
                    for r in t.rows.iter_mut() {
                        r.push(Value::Null);
                    }
                }
            }
            let map: Vec<Option<usize>> = t
                .schema
                .columns
                .iter()
                .map(|c| other.schema.index_of(&c.name))
                .collect();
            for r in other.rows {
                t.rows.push(
                    map.iter()
                        .map(|m| m.map(|i| r[i].clone()).unwrap_or(Value::Null))
                        .collect(),
                );
            }
            t
        }
        Step::AutoHeadersAndTypes(culture) => {
            let t = if crate::connect::types::looks_like_header(&t, *culture) {
                crate::connect::types::promote_headers_owned(t)
            } else {
                t
            };
            crate::connect::types::apply_detected_types_owned(t, *culture)
        }
    })
}

pub fn run_local(mut t: Table, plan: &QueryPlan, resolve: &JoinResolver) -> Result<Table> {
    for s in &plan.steps {
        t = apply_step(t, s, resolve)?;
    }
    Ok(t)
}

fn group(t: &Table, keys: &[String], aggs: &[Agg]) -> Result<Table> {
    let kidx: Vec<usize> = keys
        .iter()
        .map(|k| {
            t.schema
                .index_of(k)
                .ok_or_else(|| ConnectorError::Expression(format!("column {k} not found")))
        })
        .collect::<Result<_>>()?;
    let mut order: Vec<Vec<Value>> = vec![];
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (ri, r) in t.rows.iter().enumerate() {
        let k: Vec<Value> = kidx.iter().map(|&i| r[i].clone()).collect();
        let ks = format!("{k:?}");
        groups
            .entry(ks)
            .or_insert_with(|| {
                order.push(k.clone());
                vec![]
            })
            .push(ri);
    }
    let mut cols: Vec<Column> = kidx.iter().map(|&i| t.schema.columns[i].clone()).collect();
    for a in aggs {
        cols.push(Column::new(
            a.name.clone(),
            match a.func {
                AggFn::Count | AggFn::CountRows | AggFn::CountDistinct => DataType::Int64,
                _ => DataType::Number,
            },
        ));
    }
    let mut rows = vec![];
    for k in order {
        let members = &groups[&format!("{k:?}")];
        let mut row = k.clone();
        for a in aggs {
            let ci = a.column.as_ref().and_then(|c| t.schema.index_of(c));
            let vals: Vec<&Value> = match ci {
                Some(i) => members
                    .iter()
                    .map(|&m| &t.rows[m][i])
                    .filter(|v| !v.is_null())
                    .collect(),
                None => vec![],
            };
            let nums: Vec<f64> = vals.iter().filter_map(|v| v.as_f64()).collect();
            row.push(match a.func {
                AggFn::CountRows => Value::Int64(members.len() as i64),
                AggFn::Count => Value::Int64(vals.len() as i64),
                AggFn::CountDistinct => {
                    let s: std::collections::HashSet<String> =
                        vals.iter().map(|v| format!("{v:?}")).collect();
                    Value::Int64(s.len() as i64)
                }
                AggFn::Sum => {
                    if nums.is_empty() {
                        Value::Null
                    } else {
                        Value::Number(nums.iter().sum())
                    }
                }
                AggFn::Avg => {
                    if nums.is_empty() {
                        Value::Null
                    } else {
                        Value::Number(nums.iter().sum::<f64>() / nums.len() as f64)
                    }
                }
                AggFn::Min => vals
                    .iter()
                    .min_by(|a, b| a.cmp_total(b))
                    .map(|v| (*v).clone())
                    .unwrap_or(Value::Null),
                AggFn::Max => vals
                    .iter()
                    .max_by(|a, b| a.cmp_total(b))
                    .map(|v| (*v).clone())
                    .unwrap_or(Value::Null),
            });
        }
        rows.push(row);
    }
    Ok(Table::new(Schema::new(cols), rows))
}

fn join(
    l: &Table,
    r: &Table,
    lk: &[String],
    rk: &[String],
    kind: JoinKind,
    prefix: &str,
) -> Result<Table> {
    let li: Vec<usize> = lk
        .iter()
        .map(|k| {
            l.schema
                .index_of(k)
                .ok_or_else(|| ConnectorError::Expression(format!("column {k} not found")))
        })
        .collect::<Result<_>>()?;
    let ri: Vec<usize> = rk
        .iter()
        .map(|k| {
            r.schema
                .index_of(k)
                .ok_or_else(|| ConnectorError::Expression(format!("column {k} not found")))
        })
        .collect::<Result<_>>()?;
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for (n, row) in r.rows.iter().enumerate() {
        let key: Vec<&Value> = ri.iter().map(|&i| &row[i]).collect();
        if key.iter().any(|v| v.is_null()) {
            continue;
        }
        index.entry(format!("{key:?}")).or_default().push(n);
    }
    let mut cols = l.schema.columns.clone();
    for c in &r.schema.columns {
        cols.push(Column {
            name: format!("{prefix}{}", c.name),
            ..c.clone()
        });
    }
    let mut rows = vec![];
    for row in &l.rows {
        let key: Vec<&Value> = li.iter().map(|&i| &row[i]).collect();
        match index.get(&format!("{key:?}")) {
            Some(ms) => {
                for &m in ms {
                    let mut out = row.clone();
                    out.extend(r.rows[m].iter().cloned());
                    rows.push(out);
                }
            }
            None if kind == JoinKind::LeftOuter => {
                let mut out = row.clone();
                out.extend(std::iter::repeat_n(Value::Null, r.column_count()));
                rows.push(out);
            }
            None => {}
        }
    }
    Ok(Table::new(Schema::new(cols), rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Table {
        Table::new(
            Schema::new(vec![
                Column::new("id", DataType::Int64),
                Column::new("cat", DataType::Text),
                Column::new("amt", DataType::Number),
            ]),
            vec![
                vec![Value::Int64(1), Value::text("a"), Value::Number(10.0)],
                vec![Value::Int64(2), Value::text("b"), Value::Number(5.0)],
                vec![Value::Int64(3), Value::text("a"), Value::Null],
                vec![Value::Int64(4), Value::Null, Value::Number(1.0)],
            ],
        )
    }
    fn none(_: &[String]) -> Result<Table> {
        Err(ConnectorError::NotSupported("join".into()))
    }

    #[test]
    fn filter_sort_take() {
        let p = QueryPlan::new()
            .then(Step::Filter(Expr::bin(
                Expr::col("amt"),
                BinOp::Gt,
                Expr::lit(Value::Number(2.0)),
            )))
            .then(Step::Sort(vec![("amt".into(), true)]))
            .then(Step::Take(1));
        let t = run_local(sample(), &p, &none).unwrap();
        assert_eq!(
            t.rows,
            vec![vec![Value::Int64(2), Value::text("b"), Value::Number(5.0)]]
        );
    }

    #[test]
    fn null_semantics() {
        let p = QueryPlan::new().then(Step::Filter(Expr::bin(
            Expr::col("cat"),
            BinOp::Eq,
            Expr::lit(Value::Null),
        )));
        assert_eq!(run_local(sample(), &p, &none).unwrap().row_count(), 1);
        let p = QueryPlan::new().then(Step::Filter(Expr::bin(
            Expr::col("amt"),
            BinOp::Lt,
            Expr::lit(Value::Number(100.0)),
        )));
        assert_eq!(
            run_local(sample(), &p, &none).unwrap().row_count(),
            3,
            "null < 100 is null -> filtered out"
        );
    }

    #[test]
    fn group_and_join() {
        let p = QueryPlan::new().then(Step::Group(
            vec!["cat".into()],
            vec![
                Agg {
                    name: "total".into(),
                    func: AggFn::Sum,
                    column: Some("amt".into()),
                },
                Agg {
                    name: "n".into(),
                    func: AggFn::CountRows,
                    column: None,
                },
            ],
        ));
        let t = run_local(sample(), &p, &none).unwrap();
        assert_eq!(
            t.rows[0],
            vec![Value::text("a"), Value::Number(10.0), Value::Int64(2)]
        );
        let right = sample();
        let resolve = move |_: &[String]| Ok(right.clone());
        let p = QueryPlan::new().then(Step::Join {
            right_item: vec!["x".into()],
            left_keys: vec!["cat".into()],
            right_keys: vec!["cat".into()],
            kind: JoinKind::LeftOuter,
            prefix: "r.".into(),
        });
        let t = run_local(sample(), &p, &resolve).unwrap();
        assert_eq!(t.row_count(), 2 * 2 + 1 + 1); // a x a (4), b x b (1), null-key row kept (1)
        assert_eq!(t.column_count(), 6);
    }
}
