//! Multi-dialect SQL & OData query folding compilers.
//!
//! Reuses [`crate::connect::query::QueryPlan`] and [`FoldedQuery`] so PostgreSQL,
//! MySQL, Snowflake, BigQuery, Databricks, and OData v4 share the same safe
//! parameter-binding and strict identifier-quoting guarantees as SQL Server.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::connect::connectors::sql::folding::{self, FoldedQuery};
use crate::connect::query::{AggFn, BinOp, Expr, JoinKind, QueryPlan, Step};
use crate::connect::value::{DataType, Value};

/// Target SQL dialect for query folding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SqlDialect {
    TSql,
    Postgres,
    MySql,
    Snowflake,
    BigQuery,
    Databricks,
}

impl SqlDialect {
    #[must_use]
    pub fn quote_ident(self, ident: &str) -> String {
        match self {
            Self::TSql => format!("[{}]", ident.replace(']', "]]")),
            Self::Postgres | Self::Snowflake => format!("\"{}\"", ident.replace('"', "\"\"")),
            Self::MySql | Self::BigQuery | Self::Databricks => {
                format!("`{}`", ident.replace('`', "``"))
            }
        }
    }

    #[must_use]
    pub fn quote_table(self, schema: Option<&str>, table: &str) -> String {
        match schema.filter(|s| !s.trim().is_empty()) {
            Some(s) => format!("{}.{}", self.quote_ident(s), self.quote_ident(table)),
            None => self.quote_ident(table),
        }
    }

    #[must_use]
    pub fn param_placeholder(self, index_1_based: usize) -> String {
        match self {
            Self::TSql => format!("@P{index_1_based}"),
            Self::Postgres => format!("${index_1_based}"),
            Self::MySql | Self::Snowflake | Self::BigQuery | Self::Databricks => "?".to_owned(),
        }
    }

    fn concat_expr(self, left: &str, right: &str) -> String {
        match self {
            Self::TSql => format!("({left} + {right})"),
            Self::MySql => format!("concat({left}, {right})"),
            Self::Postgres | Self::Snowflake | Self::BigQuery | Self::Databricks => {
                format!("({left} || {right})")
            }
        }
    }

    fn cast_type(self, dt: DataType) -> Option<&'static str> {
        match self {
            Self::TSql => match dt {
                DataType::Text => Some("nvarchar(max)"),
                DataType::Int64 => Some("bigint"),
                DataType::Number => Some("float"),
                DataType::Decimal => Some("decimal(38, 10)"),
                DataType::Logical => Some("bit"),
                DataType::Date => Some("date"),
                DataType::Time => Some("time"),
                DataType::DateTime => Some("datetime2"),
                _ => None,
            },
            Self::Postgres => match dt {
                DataType::Text => Some("text"),
                DataType::Int64 => Some("bigint"),
                DataType::Number => Some("double precision"),
                DataType::Decimal => Some("numeric"),
                DataType::Logical => Some("boolean"),
                DataType::Date => Some("date"),
                DataType::Time => Some("time"),
                DataType::DateTime => Some("timestamp"),
                _ => None,
            },
            Self::MySql => match dt {
                DataType::Text => Some("char"),
                DataType::Int64 => Some("signed"),
                DataType::Number => Some("double"),
                DataType::Decimal => Some("decimal(38, 10)"),
                DataType::Logical => Some("unsigned"),
                DataType::Date => Some("date"),
                DataType::Time => Some("time"),
                DataType::DateTime => Some("datetime"),
                _ => None,
            },
            Self::Snowflake | Self::Databricks => match dt {
                DataType::Text => Some("string"),
                DataType::Int64 => Some("bigint"),
                DataType::Number => Some("double"),
                DataType::Decimal => Some("decimal(38, 10)"),
                DataType::Logical => Some("boolean"),
                DataType::Date => Some("date"),
                DataType::Time => Some("time"),
                DataType::DateTime => Some("timestamp"),
                _ => None,
            },
            Self::BigQuery => match dt {
                DataType::Text => Some("STRING"),
                DataType::Int64 => Some("INT64"),
                DataType::Number => Some("FLOAT64"),
                DataType::Decimal => Some("NUMERIC"),
                DataType::Logical => Some("BOOL"),
                DataType::Date => Some("DATE"),
                DataType::Time => Some("TIME"),
                DataType::DateTime => Some("DATETIME"),
                _ => None,
            },
        }
    }
}

#[derive(Debug, Clone)]
struct DialectSel {
    dialect: SqlDialect,
    columns: Vec<(String, String)>,
    from: String,
    where_: Vec<String>,
    group_by: Vec<String>,
    order_by: Vec<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    distinct: bool,
    grouped: bool,
}

impl DialectSel {
    fn base(dialect: SqlDialect, from: String, cols: &[String], alias: &str) -> Self {
        Self {
            dialect,
            columns: cols
                .iter()
                .map(|c| {
                    (
                        c.clone(),
                        format!("{}.{}", dialect.quote_ident(alias), dialect.quote_ident(c)),
                    )
                })
                .collect(),
            from,
            where_: Vec::new(),
            group_by: Vec::new(),
            order_by: Vec::new(),
            limit: None,
            offset: None,
            distinct: false,
            grouped: false,
        }
    }

    fn render(&self, is_outermost: bool) -> String {
        let mut s = String::from("select ");
        if self.distinct {
            s.push_str("distinct ");
        }
        let cols: Vec<String> = self
            .columns
            .iter()
            .map(|(a, e)| format!("{e} as {}", self.dialect.quote_ident(a)))
            .collect();
        s.push_str(&cols.join(", "));
        s.push_str(&format!(" from {}", self.from));
        if !self.where_.is_empty() {
            s.push_str(&format!(" where {}", self.where_.join(" and ")));
        }
        if !self.group_by.is_empty() {
            s.push_str(&format!(" group by {}", self.group_by.join(", ")));
        }
        if !self.order_by.is_empty()
            && (is_outermost || self.limit.is_some() || self.offset.is_some())
        {
            s.push_str(&format!(" order by {}", self.order_by.join(", ")));
        }
        if let Some(lim) = self.limit {
            s.push_str(&format!(" limit {lim}"));
        }
        if let Some(off) = self.offset {
            s.push_str(&format!(" offset {off}"));
        }
        s
    }

    fn wrap(&self, n: &mut usize) -> Self {
        *n += 1;
        let alias = if *n == 1 {
            "_".to_owned()
        } else {
            format!("_{n}")
        };
        let names: Vec<String> = self.columns.iter().map(|(a, _)| a.clone()).collect();
        Self::base(
            self.dialect,
            format!(
                "({}) as {}",
                self.render(false),
                self.dialect.quote_ident(&alias)
            ),
            &names,
            &alias,
        )
    }

    fn expr_for(&self, col: &str) -> Option<&str> {
        self.columns
            .iter()
            .find(|(a, _)| a == col)
            .map(|(_, e)| e.as_str())
    }
}

fn compile_expr(
    dialect: SqlDialect,
    expr: &Expr,
    sel: &DialectSel,
    params: &mut Vec<Value>,
) -> Option<String> {
    Some(match expr {
        Expr::Col(c) => sel.expr_for(c)?.to_owned(),
        Expr::Lit(v) => match v {
            Value::Null => "null".to_owned(),
            Value::Logical(b) => match dialect {
                SqlDialect::TSql => if *b { "1" } else { "0" }.to_owned(),
                _ => if *b { "true" } else { "false" }.to_owned(),
            },
            _ => {
                params.push(v.clone());
                dialect.param_placeholder(params.len())
            }
        },
        Expr::Not(inner) => format!("not ({})", compile_expr(dialect, inner, sel, params)?),
        Expr::IsNull(inner) => {
            format!("({}) is null", compile_expr(dialect, inner, sel, params)?)
        }
        Expr::Upper(inner) => format!("upper({})", compile_expr(dialect, inner, sel, params)?),
        Expr::Cast(inner, dt) => {
            let ty = dialect.cast_type(*dt)?;
            format!(
                "cast({} as {ty})",
                compile_expr(dialect, inner, sel, params)?
            )
        }
        Expr::Contains(inner, needle) => {
            let e = compile_expr(dialect, inner, sel, params)?;
            params.push(Value::Text(format!("%{}%", escape_like(needle))));
            let ph = dialect.param_placeholder(params.len());
            format!("{e} like {ph} escape '\\'")
        }
        Expr::StartsWith(inner, prefix) => {
            let e = compile_expr(dialect, inner, sel, params)?;
            params.push(Value::Text(format!("{}%", escape_like(prefix))));
            let ph = dialect.param_placeholder(params.len());
            format!("{e} like {ph} escape '\\'")
        }
        Expr::If(c, t, f) => format!(
            "case when {} then {} else {} end",
            compile_expr(dialect, c, sel, params)?,
            compile_expr(dialect, t, sel, params)?,
            compile_expr(dialect, f, sel, params)?
        ),
        Expr::Bin(a, op, b) => {
            let l = compile_expr(dialect, a, sel, params)?;
            let r = compile_expr(dialect, b, sel, params)?;
            match op {
                BinOp::Eq => format!("({l} = {r})"),
                BinOp::Ne => format!("({l} <> {r})"),
                BinOp::Lt => format!("({l} < {r})"),
                BinOp::Le => format!("({l} <= {r})"),
                BinOp::Gt => format!("({l} > {r})"),
                BinOp::Ge => format!("({l} >= {r})"),
                BinOp::And => format!("({l} and {r})"),
                BinOp::Or => format!("({l} or {r})"),
                BinOp::Add => format!("({l} + {r})"),
                BinOp::Sub => format!("({l} - {r})"),
                BinOp::Mul => format!("({l} * {r})"),
                BinOp::Div => format!("({l} / {r})"),
                BinOp::Concat => dialect.concat_expr(&l, &r),
            }
        }
        Expr::Opaque(_, _) => return None,
    })
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Compiles the longest foldable prefix of `plan` for any [`SqlDialect`].
#[must_use]
pub fn compile_for_dialect(
    dialect: SqlDialect,
    schema: Option<&str>,
    table: &str,
    base_cols: &[String],
    plan: &QueryPlan,
) -> FoldedQuery {
    if dialect == SqlDialect::TSql {
        return folding::fold(
            schema.unwrap_or("dbo"),
            table,
            base_cols,
            plan,
            None,
            &|_| None,
        );
    }

    let mut n = 0usize;
    let mut params = Vec::new();
    let mut sel = DialectSel::base(
        dialect,
        format!(
            "{} as {}",
            dialect.quote_table(schema, table),
            dialect.quote_ident("_0")
        ),
        base_cols,
        "_0",
    );
    let mut folded = 0usize;

    for step in &plan.steps {
        let saved_params = params.len();
        let ok = match step {
            Step::SelectColumns(cols) => {
                if sel.limit.is_some() || sel.offset.is_some() {
                    sel = sel.wrap(&mut n);
                }
                let mut next = Vec::with_capacity(cols.len());
                let mut valid = true;
                for c in cols {
                    if let Some(expr) = sel.expr_for(c) {
                        next.push((c.clone(), expr.to_owned()));
                    } else {
                        valid = false;
                        break;
                    }
                }
                if valid {
                    sel.columns = next;
                }
                valid
            }
            Step::RenameColumns(pairs) => {
                for (old, new_name) in pairs {
                    if let Some(entry) = sel.columns.iter_mut().find(|(a, _)| a == old) {
                        entry.0 = new_name.clone();
                    }
                }
                true
            }
            Step::Filter(expr) => {
                if sel.grouped || sel.limit.is_some() || sel.offset.is_some() || sel.distinct {
                    sel = sel.wrap(&mut n);
                }
                if let Some(sql_expr) = compile_expr(dialect, expr, &sel, &mut params) {
                    sel.where_.push(sql_expr);
                    true
                } else {
                    false
                }
            }
            Step::Sort(keys) => {
                if sel.limit.is_some() || sel.offset.is_some() {
                    sel = sel.wrap(&mut n);
                }
                let mut ob = Vec::with_capacity(keys.len());
                let mut valid = true;
                for (col, asc) in keys {
                    if let Some(expr) = sel.expr_for(col) {
                        ob.push(format!("{expr} {}", if *asc { "asc" } else { "desc" }));
                    } else {
                        valid = false;
                        break;
                    }
                }
                if valid {
                    sel.order_by = ob;
                }
                valid
            }
            Step::Take(k) => {
                sel.limit = Some(sel.limit.map_or(*k, |prev| prev.min(*k)));
                true
            }
            Step::Skip(k) => {
                if sel.limit.is_some() {
                    sel = sel.wrap(&mut n);
                }
                sel.offset = Some(sel.offset.unwrap_or(0) + *k);
                true
            }
            Step::Distinct => {
                if sel.limit.is_some() || sel.offset.is_some() {
                    sel = sel.wrap(&mut n);
                }
                sel.distinct = true;
                true
            }
            Step::AddColumn(name, expr) => {
                if sel.grouped || sel.limit.is_some() || sel.offset.is_some() || sel.distinct {
                    sel = sel.wrap(&mut n);
                }
                if let Some(sql_expr) = compile_expr(dialect, expr, &sel, &mut params) {
                    sel.columns.push((name.clone(), sql_expr));
                    true
                } else {
                    false
                }
            }
            Step::TransformType(pairs) => {
                if sel.grouped || sel.limit.is_some() || sel.offset.is_some() || sel.distinct {
                    sel = sel.wrap(&mut n);
                }
                let mut valid = true;
                for (col, dt) in pairs {
                    let Some(ty) = dialect.cast_type(*dt) else {
                        valid = false;
                        break;
                    };
                    if let Some((_, expr)) = sel.columns.iter_mut().find(|(a, _)| a == col) {
                        *expr = format!("cast({expr} as {ty})");
                    }
                }
                valid
            }
            Step::Group(keys, aggs) => {
                if sel.grouped || sel.limit.is_some() || sel.offset.is_some() || sel.distinct {
                    sel = sel.wrap(&mut n);
                }
                let mut new_cols = Vec::new();
                let mut gb = Vec::new();
                let mut valid = true;
                for k in keys {
                    if let Some(expr) = sel.expr_for(k) {
                        new_cols.push((k.clone(), expr.to_owned()));
                        gb.push(expr.to_owned());
                    } else {
                        valid = false;
                        break;
                    }
                }
                if valid {
                    for agg in aggs {
                        let agg_sql = match (agg.func, agg.column.as_deref()) {
                            (AggFn::CountRows, _) => Some("count(*)".to_owned()),
                            (AggFn::Sum, Some(c)) => sel.expr_for(c).map(|e| format!("sum({e})")),
                            (AggFn::Min, Some(c)) => sel.expr_for(c).map(|e| format!("min({e})")),
                            (AggFn::Max, Some(c)) => sel.expr_for(c).map(|e| format!("max({e})")),
                            (AggFn::Avg, Some(c)) => sel.expr_for(c).map(|e| format!("avg({e})")),
                            (AggFn::Count, Some(c)) => {
                                sel.expr_for(c).map(|e| format!("count({e})"))
                            }
                            (AggFn::CountDistinct, Some(c)) => {
                                sel.expr_for(c).map(|e| format!("count(distinct {e})"))
                            }
                            _ => None,
                        };
                        if let Some(expr) = agg_sql {
                            new_cols.push((agg.name.clone(), expr));
                        } else {
                            valid = false;
                            break;
                        }
                    }
                }
                if valid {
                    sel.columns = new_cols;
                    sel.group_by = gb;
                    sel.grouped = true;
                }
                valid
            }
            Step::Join {
                right_item,
                left_keys,
                right_keys,
                kind,
                prefix,
            } => {
                sel = sel.wrap(&mut n);
                n += 1;
                let r_alias = format!("_r{n}");
                let join_kw = match kind {
                    JoinKind::Inner => "inner join",
                    JoinKind::LeftOuter => "left outer join",
                };
                let mut on_parts = Vec::new();
                let mut valid = left_keys.len() == right_keys.len() && !left_keys.is_empty();
                for (lk, rk) in left_keys.iter().zip(right_keys.iter()) {
                    if let Some(le) = sel.expr_for(lk) {
                        on_parts.push(format!(
                            "{le} = {}.{}",
                            dialect.quote_ident(&r_alias),
                            dialect.quote_ident(rk)
                        ));
                    } else {
                        valid = false;
                        break;
                    }
                }
                if valid {
                    let (rs, rt) = match right_item.as_slice() {
                        [s, t] => (Some(s.as_str()), t.as_str()),
                        [t] => (None, t.as_str()),
                        _ => (None, "right"),
                    };
                    let r_tbl = dialect.quote_table(rs, rt);
                    sel.from = format!(
                        "{} {join_kw} {r_tbl} as {} on {}",
                        sel.from,
                        dialect.quote_ident(&r_alias),
                        on_parts.join(" and ")
                    );
                    for rk in right_keys {
                        sel.columns.push((
                            format!("{prefix}.{rk}"),
                            format!(
                                "{}.{}",
                                dialect.quote_ident(&r_alias),
                                dialect.quote_ident(rk)
                            ),
                        ));
                    }
                }
                valid
            }
            _ => false,
        };

        if !ok {
            params.truncate(saved_params);
            break;
        }
        folded += 1;
    }

    FoldedQuery {
        sql: sel.render(true),
        params,
        columns: sel.columns.into_iter().map(|(a, _)| a).collect(),
        folded_steps: folded,
    }
}

// ---------------------------------------------------------------------------
// OData v4 URL Query Folding ($select, $filter, $orderby, $top, $skip)
// ---------------------------------------------------------------------------

const ODATA_QUERY_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~')
    .remove(b'$')
    .remove(b'=')
    .remove(b'&')
    .remove(b',')
    .remove(b' ')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldedODataQuery {
    pub url: String,
    pub query_options: Vec<(String, String)>,
    pub folded_steps: usize,
}

fn odata_lit(v: &Value) -> Option<String> {
    Some(match v {
        Value::Null => "null".to_owned(),
        Value::Logical(b) => if *b { "true" } else { "false" }.to_owned(),
        Value::Int64(i) => i.to_string(),
        Value::Number(n) if n.is_finite() => n.to_string(),
        Value::Decimal(d) => d.clone(),
        Value::Text(s) => format!("'{}'", s.replace('\'', "''")),
        Value::Date(d) => d.format("%Y-%m-%d").to_string(),
        Value::DateTime(dt) => dt.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        _ => return None,
    })
}

fn odata_expr(expr: &Expr) -> Option<String> {
    Some(match expr {
        Expr::Col(c) => c.clone(),
        Expr::Lit(v) => odata_lit(v)?,
        Expr::Not(inner) => format!("not ({})", odata_expr(inner)?),
        Expr::IsNull(inner) => format!("{} eq null", odata_expr(inner)?),
        Expr::Contains(inner, needle) => {
            format!(
                "contains({}, '{}')",
                odata_expr(inner)?,
                needle.replace('\'', "''")
            )
        }
        Expr::StartsWith(inner, prefix) => {
            format!(
                "startswith({}, '{}')",
                odata_expr(inner)?,
                prefix.replace('\'', "''")
            )
        }
        Expr::Bin(a, op, b) => {
            let l = odata_expr(a)?;
            let r = odata_expr(b)?;
            let op_str = match op {
                BinOp::Eq => "eq",
                BinOp::Ne => "ne",
                BinOp::Lt => "lt",
                BinOp::Le => "le",
                BinOp::Gt => "gt",
                BinOp::Ge => "ge",
                BinOp::And => "and",
                BinOp::Or => "or",
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                BinOp::Mul => "mul",
                BinOp::Div => "div",
                BinOp::Concat => return None,
            };
            format!("({l} {op_str} {r})")
        }
        _ => return None,
    })
}

/// Compiles the longest foldable prefix of `plan` into OData v4 query options.
#[must_use]
pub fn compile_odata(base_url: &str, plan: &QueryPlan) -> FoldedODataQuery {
    let mut select: Option<Vec<String>> = None;
    let mut filters: Vec<String> = Vec::new();
    let mut orderby: Vec<String> = Vec::new();
    let mut top: Option<usize> = None;
    let mut skip: Option<usize> = None;
    let mut folded = 0usize;

    for step in &plan.steps {
        let ok = match step {
            Step::SelectColumns(cols) => {
                select = Some(cols.clone());
                true
            }
            Step::Filter(expr) => {
                if let Some(f) = odata_expr(expr) {
                    filters.push(f);
                    true
                } else {
                    false
                }
            }
            Step::Sort(keys) => {
                orderby = keys
                    .iter()
                    .map(|(c, asc)| format!("{c} {}", if *asc { "asc" } else { "desc" }))
                    .collect();
                true
            }
            Step::Take(k) => {
                top = Some(top.map_or(*k, |p| p.min(*k)));
                true
            }
            Step::Skip(k) => {
                skip = Some(skip.unwrap_or(0) + *k);
                true
            }
            _ => false,
        };
        if !ok {
            break;
        }
        folded += 1;
    }

    let mut opts = Vec::new();
    if let Some(cols) = select {
        opts.push(("$select".to_owned(), cols.join(",")));
    }
    if !filters.is_empty() {
        opts.push(("$filter".to_owned(), filters.join(" and ")));
    }
    if !orderby.is_empty() {
        opts.push(("$orderby".to_owned(), orderby.join(",")));
    }
    if let Some(t) = top {
        opts.push(("$top".to_owned(), t.to_string()));
    }
    if let Some(s) = skip {
        opts.push(("$skip".to_owned(), s.to_string()));
    }

    let url = if opts.is_empty() {
        base_url.to_owned()
    } else {
        let qs = opts
            .iter()
            .map(|(k, v)| {
                let encoded = utf8_percent_encode(v, ODATA_QUERY_ENCODE_SET)
                    .to_string()
                    .replace(' ', "%20");
                format!("{k}={encoded}")
            })
            .collect::<Vec<_>>()
            .join("&");
        let sep = if base_url.contains('?') { '&' } else { '?' };
        format!("{base_url}{sep}{qs}")
    };

    FoldedODataQuery {
        url,
        query_options: opts,
        folded_steps: folded,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_postgres_with_dollar_params_and_double_quotes() {
        let plan = QueryPlan {
            steps: vec![
                Step::SelectColumns(vec!["Id".into(), "Region".into()]),
                Step::Filter(Expr::bin(
                    Expr::col("Region"),
                    BinOp::Eq,
                    Expr::lit(Value::text("Sul")),
                )),
                Step::Sort(vec![("Id".into(), false)]),
                Step::Skip(5),
                Step::Take(10),
            ],
        };
        let q = compile_for_dialect(
            SqlDialect::Postgres,
            Some("public"),
            "Orders",
            &["Id".into(), "Region".into(), "Amount".into()],
            &plan,
        );
        assert_eq!(q.folded_steps, 5);
        assert_eq!(q.params, vec![Value::text("Sul")]);
        assert!(q.sql.contains(r#"from "public"."Orders""#));
        assert!(q.sql.contains("$1"));
        assert!(q.sql.contains("limit 10 offset 5"));
    }

    #[test]
    fn compiles_mysql_and_bigquery_with_backticks() {
        let plan = QueryPlan {
            steps: vec![
                Step::Filter(Expr::StartsWith(Box::new(Expr::col("Name")), "A%".into())),
                Step::Take(25),
            ],
        };
        let my = compile_for_dialect(
            SqlDialect::MySql,
            Some("app"),
            "Users",
            &["Name".into()],
            &plan,
        );
        assert!(my.sql.contains("`app`.`Users`"));
        assert!(my.sql.contains("like ? escape"));
        assert_eq!(my.params, vec![Value::Text("A\\%%".into())]);

        let bq = compile_for_dialect(
            SqlDialect::BigQuery,
            Some("dataset"),
            "Events",
            &["Name".into()],
            &plan,
        );
        assert!(bq.sql.contains("`dataset`.`Events`"));
        assert!(bq.sql.contains("limit 25"));
    }

    #[test]
    fn compiles_odata_v4_query_options_and_stops_on_distinct() {
        let plan = QueryPlan {
            steps: vec![
                Step::SelectColumns(vec!["OrderID".into(), "Region".into()]),
                Step::Filter(Expr::bin(
                    Expr::col("Region"),
                    BinOp::Eq,
                    Expr::lit(Value::text("O'Hara")),
                )),
                Step::Sort(vec![("OrderID".into(), true)]),
                Step::Take(20),
                Step::Distinct,
            ],
        };
        let od = compile_odata("https://services.odata.org/V4/Northwind/Orders", &plan);
        assert_eq!(od.folded_steps, 4);
        assert_eq!(
            od.query_options[0],
            ("$select".into(), "OrderID,Region".into())
        );
        assert_eq!(
            od.query_options[1],
            ("$filter".into(), "(Region eq 'O''Hara')".into())
        );
        assert_eq!(
            od.query_options[2],
            ("$orderby".into(), "OrderID asc".into())
        );
        assert_eq!(od.query_options[3], ("$top".into(), "20".into()));
        assert!(od.url.contains("$select=OrderID,Region"));
    }
}
