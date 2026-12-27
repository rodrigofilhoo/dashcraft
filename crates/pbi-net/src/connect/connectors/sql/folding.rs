//! SQL Server query folding: compiles the longest foldable prefix of a
//! `QueryPlan` into one T-SQL statement.
//!
//! Recovered reference points (MashupEngine.dll string literals, EVIDENCE E-SQL-6):
//! row limits render as `top {0}`, paging as `offset {1} rows fetch first {0} rows only`,
//! date literals as `convert(date, '…')` / `convert(datetime2, '…')`, and
//! subqueries nest. Folding stops at the first step that has no translation;
//! the engine evaluates the remainder locally (`QueryPlan::suffix`).
//!
//! Deliberate difference: Power Query inlines literals into the SQL text; this
//! compiler binds every literal as a parameter (`@P1`, `@P2`…) so values never
//! become SQL text, and quotes identifiers with `[ ]` doubling `]`.

use crate::connect::query::{AggFn, BinOp, Expr, JoinKind, QueryPlan, Step};
use crate::connect::value::{DataType, Value};

pub fn quote_ident(s: &str) -> String {
    format!("[{}]", s.replace(']', "]]"))
}

pub fn quote_table(schema: &str, table: &str) -> String {
    format!("{}.{}", quote_ident(schema), quote_ident(table))
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldedQuery {
    pub sql: String,
    pub params: Vec<Value>,
    pub columns: Vec<String>,
    /// Number of plan steps represented by `sql`.
    pub folded_steps: usize,
}

#[derive(Debug, Clone)]
struct Sel {
    columns: Vec<(String, String)>, // (alias, sql expression)
    from: String,
    where_: Vec<String>,
    group_by: Vec<String>,
    order_by: Vec<String>,
    top: Option<usize>,
    offset: Option<usize>,
    distinct: bool,
    grouped: bool,
}

impl Sel {
    fn base(from: String, cols: &[String], alias: &str) -> Sel {
        Sel {
            columns: cols
                .iter()
                .map(|c| {
                    (
                        c.clone(),
                        format!("{}.{}", quote_ident(alias), quote_ident(c)),
                    )
                })
                .collect(),
            from,
            where_: vec![],
            group_by: vec![],
            order_by: vec![],
            top: None,
            offset: None,
            distinct: false,
            grouped: false,
        }
    }
    fn render(&self) -> String {
        let mut s = String::from("select ");
        if self.distinct {
            s.push_str("distinct ");
        }
        if let (Some(n), None) = (self.top, self.offset) {
            s.push_str(&format!("top {n} "));
        }
        let cols: Vec<String> = self
            .columns
            .iter()
            .map(|(a, e)| format!("{e} as {}", quote_ident(a)))
            .collect();
        s.push_str(&cols.join(", "));
        s.push_str(&format!(" from {}", self.from));
        if !self.where_.is_empty() {
            s.push_str(&format!(" where {}", self.where_.join(" and ")));
        }
        if !self.group_by.is_empty() {
            s.push_str(&format!(" group by {}", self.group_by.join(", ")));
        }
        if let Some(off) = self.offset {
            let order = if self.order_by.is_empty() {
                "(select 0)".to_string()
            } else {
                self.order_by.join(", ")
            };
            s.push_str(&format!(" order by {order} offset {off} rows"));
            if let Some(n) = self.top {
                s.push_str(&format!(" fetch first {n} rows only"));
            }
        } else if !self.order_by.is_empty() && self.top.is_some() {
            s.push_str(&format!(" order by {}", self.order_by.join(", ")));
        }
        s
    }
    /// Final statement: outermost ORDER BY is kept even without TOP.
    fn render_final(&self) -> String {
        let mut s = self.render();
        if self.offset.is_none() && self.top.is_none() && !self.order_by.is_empty() {
            s.push_str(&format!(" order by {}", self.order_by.join(", ")));
        }
        s
    }
    fn wrap(&self, n: &mut usize) -> Sel {
        *n += 1;
        let alias = if *n == 1 {
            "_".to_string()
        } else {
            format!("_{n}")
        };
        let names: Vec<String> = self.columns.iter().map(|(a, _)| a.clone()).collect();
        // ORDER BY inside a derived table is only legal with TOP/OFFSET; drop it otherwise.
        let mut inner = self.clone();
        if inner.top.is_none() && inner.offset.is_none() {
            inner.order_by.clear();
        }
        Sel::base(
            format!("({}) as {}", inner.render(), quote_ident(&alias)),
            &names,
            &alias,
        )
    }
    fn col(&self, name: &str) -> Option<&str> {
        self.columns
            .iter()
            .find(|(a, _)| a == name)
            .map(|(_, e)| e.as_str())
    }
}

fn sql_type(t: DataType) -> Option<&'static str> {
    Some(match t {
        DataType::Int64 => "bigint",
        DataType::Number => "float",
        DataType::Decimal => "decimal(38, 10)",
        DataType::Text => "nvarchar(max)",
        DataType::Date => "date",
        DataType::Time => "time",
        DataType::DateTime => "datetime2",
        DataType::Logical => "bit",
        _ => return None,
    })
}

struct Ctx<'a> {
    sel: &'a Sel,
    params: &'a mut Vec<Value>,
}

impl Ctx<'_> {
    fn param(&mut self, v: &Value) -> String {
        self.params.push(v.clone());
        format!("@P{}", self.params.len())
    }
}

fn like_escape(s: &str) -> String {
    s.replace('[', "[[]")
        .replace('%', "[%]")
        .replace('_', "[_]")
}

/// Compile as a value expression.
fn value(e: &Expr, c: &mut Ctx) -> Option<String> {
    Some(match e {
        Expr::Col(n) => c.sel.col(n)?.to_string(),
        Expr::Lit(Value::Null) => "null".into(),
        Expr::Lit(
            v @ (Value::Int64(_)
            | Value::Number(_)
            | Value::Decimal(_)
            | Value::Text(_)
            | Value::Date(_)
            | Value::DateTime(_)
            | Value::Time(_)),
        ) => c.param(v),
        Expr::Lit(Value::Logical(b)) => {
            if *b {
                "1".into()
            } else {
                "0".into()
            }
        }
        Expr::Lit(_) => return None,
        Expr::Bin(a, op, b) => match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Concat => {
                let sym = match op {
                    BinOp::Add | BinOp::Concat => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    _ => "/",
                };
                format!("({} {sym} {})", value(a, c)?, value(b, c)?)
            }
            _ => format!(
                "(case when {p} then 1 when not ({p}) then 0 else null end)",
                p = pred(e, c)?
            ),
        },
        Expr::If(cond, a, b) => format!(
            "(case when {} then {} else {} end)",
            pred(cond, c)?,
            value(a, c)?,
            value(b, c)?
        ),
        Expr::Cast(a, t) => format!("convert({}, {})", sql_type(*t)?, value(a, c)?),
        Expr::Upper(a) => format!("upper({})", value(a, c)?),
        Expr::Not(_) | Expr::IsNull(_) | Expr::Contains(..) | Expr::StartsWith(..) => {
            format!("(case when {} then 1 else 0 end)", pred(e, c)?)
        }
        Expr::Opaque(..) => return None,
    })
}

/// Compile as a search condition (WHERE context).
fn pred(e: &Expr, c: &mut Ctx) -> Option<String> {
    Some(match e {
        Expr::Bin(a, BinOp::And, b) => format!("({} and {})", pred(a, c)?, pred(b, c)?),
        Expr::Bin(a, BinOp::Or, b) => format!("({} or {})", pred(a, c)?, pred(b, c)?),
        Expr::Bin(a, op @ (BinOp::Eq | BinOp::Ne), b)
            if matches!(**b, Expr::Lit(Value::Null)) || matches!(**a, Expr::Lit(Value::Null)) =>
        {
            let other = if matches!(**b, Expr::Lit(Value::Null)) {
                a
            } else {
                b
            };
            format!(
                "({} is {}null)",
                value(other, c)?,
                if *op == BinOp::Ne { "not " } else { "" }
            )
        }
        Expr::Bin(
            a,
            op @ (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge),
            b,
        ) => {
            let sym = match op {
                BinOp::Eq => "=",
                BinOp::Ne => "<>",
                BinOp::Lt => "<",
                BinOp::Le => "<=",
                BinOp::Gt => ">",
                _ => ">=",
            };
            let (x, y) = (value(a, c)?, value(b, c)?);
            if *op == BinOp::Ne {
                // M: null <> 1 is true; SQL: null <> 1 is unknown. Preserve M semantics.
                format!(
                    "({x} <> {y} or {x} is null and {y} is not null or {x} is not null and {y} is null)"
                )
            } else {
                format!("({x} {sym} {y})")
            }
        }
        Expr::Not(a) => format!("(not {})", pred(a, c)?),
        Expr::IsNull(a) => format!("({} is null)", value(a, c)?),
        Expr::Contains(a, s) => {
            let p = c.param(&Value::Text(format!("%{}%", like_escape(s))));
            format!("({} like {p})", value(a, c)?)
        }
        Expr::StartsWith(a, s) => {
            let p = c.param(&Value::Text(format!("{}%", like_escape(s))));
            format!("({} like {p})", value(a, c)?)
        }
        Expr::Col(_) | Expr::Lit(Value::Logical(_)) | Expr::If(..) | Expr::Cast(..) => {
            format!("({} = 1)", value(e, c)?)
        }
        _ => return None,
    })
}

fn agg_sql(func: AggFn, col: Option<&str>) -> Option<String> {
    Some(match (func, col) {
        (AggFn::CountRows, _) => "count_big(*)".into(),
        (AggFn::Count, Some(c)) => format!("count_big({c})"),
        (AggFn::CountDistinct, Some(c)) => format!("count_big(distinct {c})"),
        (AggFn::Sum, Some(c)) => format!("sum({c})"),
        (AggFn::Min, Some(c)) => format!("min({c})"),
        (AggFn::Max, Some(c)) => format!("max({c})"),
        (AggFn::Avg, Some(c)) => format!("avg(convert(float, {c}))"),
        _ => return None,
    })
}

/// Columns of other tables in the same database (needed to fold joins).
pub type SchemaResolver<'a> = dyn Fn(&[String]) -> Option<Vec<String>> + 'a;

/// Compile `plan` against base table `schema.table` whose columns are `base_cols`.
pub fn fold(
    schema: &str,
    table: &str,
    base_cols: &[String],
    plan: &QueryPlan,
    row_limit: Option<usize>,
    resolve: &SchemaResolver,
) -> FoldedQuery {
    let mut wraps = 0usize;
    let mut sel = Sel::base(
        format!(
            "{} as {}",
            quote_table(schema, table),
            quote_ident("$Table")
        ),
        base_cols,
        "$Table",
    );
    let mut params: Vec<Value> = vec![];
    let mut folded = 0;
    for step in &plan.steps {
        let snapshot = (sel.clone(), params.clone(), wraps);
        let ok = apply(&mut sel, step, &mut params, &mut wraps, resolve);
        if !ok {
            (sel, params, _) = snapshot;
            break;
        }
        folded += 1;
    }
    if folded == plan.steps.len() {
        if let Some(n) = row_limit {
            sel.top = Some(sel.top.map_or(n, |t| t.min(n)));
        }
    } else if let Some(n) = row_limit {
        // Preview with an unfoldable remainder: we cannot bound rows safely
        // unless the remainder is row-preserving; keep the limit for local use only.
        let _ = n;
    }
    FoldedQuery {
        sql: sel.render_final(),
        params,
        columns: sel.columns.iter().map(|(a, _)| a.clone()).collect(),
        folded_steps: folded,
    }
}

fn apply(
    sel: &mut Sel,
    step: &Step,
    params: &mut Vec<Value>,
    wraps: &mut usize,
    resolve: &SchemaResolver,
) -> bool {
    let limited = sel.top.is_some() || sel.offset.is_some();
    match step {
        Step::SelectColumns(cols) => {
            if sel.distinct {
                *sel = sel.wrap(wraps);
            }
            let mut out = vec![];
            for c in cols {
                match sel.col(c) {
                    Some(e) => out.push((c.clone(), e.to_string())),
                    None => return false,
                }
            }
            sel.columns = out;
        }
        Step::RenameColumns(pairs) => {
            if !sel.order_by.is_empty() || sel.grouped {
                // order/group refer to expressions, not aliases, so renaming is safe
            }
            for (from, to) in pairs {
                match sel.columns.iter_mut().find(|(a, _)| a == from) {
                    Some(col) => col.0 = to.clone(),
                    None => return false,
                }
            }
        }
        Step::Filter(e) => {
            if limited || sel.grouped || sel.distinct {
                *sel = sel.wrap(wraps);
            }
            let mut cx = Ctx { sel, params };
            match pred(e, &mut cx) {
                Some(p) => sel.where_.push(p),
                None => return false,
            }
        }
        Step::Sort(keys) => {
            if limited {
                *sel = sel.wrap(wraps);
            }
            let mut ob = vec![];
            for (k, asc) in keys {
                match sel.col(k) {
                    Some(e) => ob.push(format!("{e}{}", if *asc { "" } else { " desc" })),
                    None => return false,
                }
            }
            sel.order_by = ob;
        }
        Step::Take(n) => {
            sel.top = Some(sel.top.map_or(*n, |t| t.min(*n)));
        }
        Step::Skip(n) => {
            if sel.top.is_some() {
                *sel = sel.wrap(wraps);
            }
            sel.offset = Some(sel.offset.unwrap_or(0) + n);
        }
        Step::Distinct => {
            if limited {
                *sel = sel.wrap(wraps);
            }
            sel.distinct = true;
        }
        Step::AddColumn(name, e) => {
            if sel.distinct || sel.grouped {
                *sel = sel.wrap(wraps);
            }
            let mut cx = Ctx { sel, params };
            match value(e, &mut cx) {
                Some(v) => sel.columns.push((name.clone(), v)),
                None => return false,
            }
        }
        Step::TransformType(changes) => {
            for (c, t) in changes {
                let Some(ty) = sql_type(*t) else { return false };
                match sel.columns.iter_mut().find(|(a, _)| a == c) {
                    Some(col) => col.1 = format!("convert({ty}, {})", col.1),
                    None => return false,
                }
            }
        }
        Step::Group(keys, aggs) => {
            if limited || sel.grouped || sel.distinct {
                *sel = sel.wrap(wraps);
            }
            let mut cols = vec![];
            let mut gb = vec![];
            for k in keys {
                match sel.col(k) {
                    Some(e) => {
                        cols.push((k.clone(), e.to_string()));
                        gb.push(e.to_string());
                    }
                    None => return false,
                }
            }
            for a in aggs {
                let col = match &a.column {
                    Some(c) => match sel.col(c) {
                        Some(e) => Some(e.to_string()),
                        None => return false,
                    },
                    None => None,
                };
                match agg_sql(a.func, col.as_deref()) {
                    Some(s) => cols.push((a.name.clone(), s)),
                    None => return false,
                }
            }
            sel.columns = cols;
            sel.group_by = gb;
            sel.order_by.clear();
            sel.grouped = true;
        }
        Step::Join {
            right_item,
            left_keys,
            right_keys,
            kind,
            prefix,
        } => {
            let Some(right_cols) = resolve(right_item) else {
                return false;
            };
            let [rs, rt] = right_item.as_slice() else {
                return false;
            };
            *sel = sel.wrap(wraps);
            let outer = format!("[_{}]", *wraps);
            let inner = quote_ident("$Inner");
            let mut on = vec![];
            for (l, r) in left_keys.iter().zip(right_keys) {
                let Some(le) = sel.col(l) else { return false };
                if !right_cols.contains(r) {
                    return false;
                }
                on.push(format!("{le} = {inner}.{}", quote_ident(r)));
            }
            let _ = outer;
            let jk = match kind {
                JoinKind::Inner => "inner join",
                JoinKind::LeftOuter => "left outer join",
            };
            sel.from = format!(
                "{} {jk} {} as {inner} on {}",
                sel.from,
                quote_table(rs, rt),
                on.join(" and ")
            );
            for c in right_cols {
                sel.columns.push((
                    format!("{prefix}{c}"),
                    format!("{inner}.{}", quote_ident(&c)),
                ));
            }
        }
        Step::PromoteHeaders
        | Step::StopFolding
        | Step::AutoHeadersAndTypes(_)
        | Step::MergeQuery { .. }
        | Step::AppendQuery(_) => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::query::Agg;

    fn cols() -> Vec<String> {
        ["id", "name", "amount", "region"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }
    fn no_join(_: &[String]) -> Option<Vec<String>> {
        None
    }

    #[test]
    fn projection_filter_sort_top() {
        let p = QueryPlan::new()
            .then(Step::SelectColumns(vec!["id".into(), "amount".into()]))
            .then(Step::Filter(Expr::bin(
                Expr::col("amount"),
                BinOp::Gt,
                Expr::lit(Value::Int64(100)),
            )))
            .then(Step::Sort(vec![("amount".into(), false)]))
            .then(Step::Take(10));
        let f = fold("dbo", "Sales", &cols(), &p, None, &no_join);
        assert_eq!(f.folded_steps, 4);
        assert_eq!(
            f.sql,
            "select top 10 [$Table].[id] as [id], [$Table].[amount] as [amount] from [dbo].[Sales] as [$Table] where ([$Table].[amount] > @P1) order by [$Table].[amount] desc"
        );
        assert_eq!(f.params, vec![Value::Int64(100)]);
    }

    #[test]
    fn injection_is_impossible_via_values_and_identifiers() {
        let p = QueryPlan::new().then(Step::Filter(Expr::bin(
            Expr::col("name"),
            BinOp::Eq,
            Expr::lit(Value::text("x'; drop table t;--")),
        )));
        let f = fold("dbo", "we]ird", &cols(), &p, None, &no_join);
        assert!(!f.sql.contains("drop table"));
        assert!(f.sql.contains("[we]]ird]"));
        assert_eq!(f.params, vec![Value::text("x'; drop table t;--")]);
    }

    #[test]
    fn group_then_filter_nests() {
        let p = QueryPlan::new()
            .then(Step::Group(
                vec!["region".into()],
                vec![Agg {
                    name: "total".into(),
                    func: AggFn::Sum,
                    column: Some("amount".into()),
                }],
            ))
            .then(Step::Filter(Expr::bin(
                Expr::col("total"),
                BinOp::Ge,
                Expr::lit(Value::Int64(5)),
            )));
        let f = fold("dbo", "Sales", &cols(), &p, Some(100), &no_join);
        assert_eq!(f.folded_steps, 2);
        assert!(f.sql.starts_with("select top 100 [_].[region] as [region], [_].[total] as [total] from (select [$Table].[region] as [region], sum([$Table].[amount]) as [total] from [dbo].[Sales] as [$Table] group by [$Table].[region]) as [_] where"), "{}", f.sql);
    }

    #[test]
    fn paging_uses_offset_fetch() {
        let p = QueryPlan::new()
            .then(Step::Sort(vec![("id".into(), true)]))
            .then(Step::Skip(20))
            .then(Step::Take(10));
        let f = fold("dbo", "Sales", &cols(), &p, None, &no_join);
        assert!(
            f.sql
                .ends_with("order by [$Table].[id] offset 20 rows fetch first 10 rows only"),
            "{}",
            f.sql
        );
    }

    #[test]
    fn unfoldable_step_stops_folding() {
        let p = QueryPlan::new()
            .then(Step::Filter(Expr::IsNull(Box::new(Expr::col("region")))))
            .then(Step::AddColumn(
                "x".into(),
                Expr::Opaque("Custom.Fn".into(), Box::new(Expr::col("name"))),
            ))
            .then(Step::Take(5));
        let f = fold("dbo", "Sales", &cols(), &p, None, &no_join);
        assert_eq!(f.folded_steps, 1);
        assert!(f.sql.contains("is null"));
        assert!(!f.sql.contains("top"));
    }

    #[test]
    fn join_distinct_types_and_conditionals() {
        let resolve = |item: &[String]| {
            if item == ["dbo".to_string(), "Region".to_string()] {
                Some(vec!["code".to_string(), "label".to_string()])
            } else {
                None
            }
        };
        let p = QueryPlan::new()
            .then(Step::Join {
                right_item: vec!["dbo".into(), "Region".into()],
                left_keys: vec!["region".into()],
                right_keys: vec!["code".into()],
                kind: JoinKind::LeftOuter,
                prefix: "r.".into(),
            })
            .then(Step::TransformType(vec![(
                "amount".into(),
                DataType::Decimal,
            )]))
            .then(Step::AddColumn(
                "big".into(),
                Expr::If(
                    Box::new(Expr::bin(
                        Expr::col("amount"),
                        BinOp::Gt,
                        Expr::lit(Value::Int64(1000)),
                    )),
                    Box::new(Expr::lit(Value::text("Y"))),
                    Box::new(Expr::lit(Value::text("N"))),
                ),
            ))
            .then(Step::SelectColumns(vec!["r.label".into(), "big".into()]))
            .then(Step::Distinct);
        let f = fold("dbo", "Sales", &cols(), &p, None, &resolve);
        assert_eq!(f.folded_steps, 5, "{}", f.sql);
        assert!(f.sql.contains("left outer join [dbo].[Region] as [$Inner]"));
        assert!(f.sql.contains("case when"));
        assert!(f.sql.starts_with("select distinct"));
        assert_eq!(f.columns, vec!["r.label", "big"]);
    }
}
