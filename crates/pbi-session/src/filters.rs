//! Filter descriptions ([`FilterSpec`]) and their translation to engine
//! filter contexts, covering Categorical (`IN` / `NOT IN`), Advanced
//! (`And` / `Or` / `Not` / `Comparison` / `Contains` / `StartsWith` /
//! `Between` / `IsBlank` / `IsEmptyString`), Top N, Relative Date/Time,
//! and multi-column Tuple filters.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::NaiveDateTime;
use pbi_dax::EvalContext;
use pbi_engine::value::fold_text;
use pbi_engine::{
    CancellationToken, ColumnFilter, EngineSnapshot, Filter as EngineFilter, FilterContext, RowSet,
    TableFilter, Value, ValueKey,
};
use pbi_model::names::names_eq;
use pbi_model::{
    AggregationFunction, ComparisonKind, Condition, DataType, FieldExpr, Filter, FilterKind,
    Literal, LiteralValue, Model, Page, PropertyVariation, Report, dax_column_ref,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::error::SessionError;
use crate::relative;

/// Maximum number of lines kept when pasting values from the clipboard into
/// a categorical filter or slicer (`EX-FLT-013`).
pub const MAX_CLIPBOARD_FILTER_VALUES: usize = 2000;

/// Cap on the rows scanned for one multi-column filter.
const MAX_SCAN_ROWS: usize = 50_000_000;

/// Parses clipboard lines for a categorical filter/slicer, keeping at most
/// [`MAX_CLIPBOARD_FILTER_VALUES`] (2000) non-empty lines (`EX-FLT-013`).
#[must_use]
pub fn parse_clipboard_filter_values(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(MAX_CLIPBOARD_FILTER_VALUES)
        .map(ToOwned::to_owned)
        .collect()
}

/// `table[column] IN values` (or `NOT IN` with `exclude`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnFilterSpec {
    /// Table name (case-insensitive).
    pub table: String,
    /// Column name (case-insensitive).
    pub column: String,
    /// Selected values: JSON strings, numbers, booleans or `null` (BLANK).
    /// Values are converted to the column's type (`"42"` matches an
    /// integer column; ISO text matches a date column). Text matching is
    /// case-insensitive, as in DAX.
    pub values: Vec<Json>,
    /// Keep the rows whose value is *not* in `values`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exclude: bool,
}

impl ColumnFilterSpec {
    /// `table[column] IN values`.
    pub fn include<I, V>(table: impl Into<String>, column: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = V>,
        V: Into<Json>,
    {
        Self {
            table: table.into(),
            column: column.into(),
            values: values.into_iter().map(Into::into).collect(),
            exclude: false,
        }
    }

    /// `NOT table[column] IN values`.
    pub fn exclude<I, V>(table: impl Into<String>, column: impl Into<String>, values: I) -> Self
    where
        I: IntoIterator<Item = V>,
        V: Into<Json>,
    {
        Self {
            exclude: true,
            ..Self::include(table, column, values)
        }
    }
}

/// A report filter that [`filters_from_report`] could not translate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsupportedFilter {
    /// Filter name (PBIR `name`).
    pub name: String,
    /// Filter type (`Categorical`, `Advanced`, `TopN`, …).
    pub kind: String,
    /// Filtered field, as a query ref (`Stores.Region`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Why it was not applied.
    pub reason: String,
}

/// A parsed Top N filter: keep the `count` values of `columns` with the
/// highest (or lowest) `order_by`.
#[derive(Debug, Clone, PartialEq)]
pub struct TopNSpec {
    pub columns: Vec<FieldExpr>,
    pub order_by: FieldExpr,
    pub descending: bool,
    pub count: i64,
}

/// A set of column and AST filters (combined with AND), plus report filters
/// that could not be translated.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FilterSpec {
    /// Categorical column filters, all applied.
    pub filters: Vec<ColumnFilterSpec>,
    /// Report-AST filters (`Advanced`, `TopN`, `RelativeDate`, `RelativeTime`,
    /// `Tuple`, `Range`), all applied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ast_filters: Vec<Filter>,
    /// Filters that are *not* applied (see [`filters_from_report`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<UnsupportedFilter>,
}

impl FilterSpec {
    /// No filter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `true` if no filter is applied.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty() && self.ast_filters.is_empty()
    }

    /// Adds a column filter.
    #[must_use]
    pub fn with(mut self, filter: ColumnFilterSpec) -> Self {
        self.filters.push(filter);
        self
    }

    /// Adds a report-AST filter (`Advanced`, `TopN`, `RelativeDate`, …).
    #[must_use]
    pub fn with_ast(mut self, filter: Filter) -> Self {
        self.ast_filters.push(filter);
        self
    }

    /// Appends `other`'s filters and unsupported entries (e.g. report plus
    /// page filters).
    pub fn extend(&mut self, other: FilterSpec) {
        self.filters.extend(other.filters);
        self.ast_filters.extend(other.ast_filters);
        self.unsupported.extend(other.unsupported);
    }

    /// Returns all parsed [`TopNSpec`]s in `self.ast_filters`.
    #[must_use]
    pub fn top_n_specs(&self) -> Vec<TopNSpec> {
        self.ast_filters
            .iter()
            .filter(|f| matches!(f.kind, FilterKind::TopN | FilterKind::VisualTopN))
            .filter_map(|f| f.raw.get("filter").and_then(parse_top_n))
            .collect()
    }

    /// The engine filter context: one column filter per entry (several
    /// entries on one column intersect). Uses the local clock for relative
    /// date/time filters; multi-column `Tuple` and `TopN` filters require
    /// [`Self::to_filter_context_with_snapshot`] /
    /// [`crate::Session::resolve_filter_context`].
    ///
    /// # Errors
    /// [`SessionError::UnknownTable`] / [`SessionError::UnknownColumn`] for
    /// names not in `model`, [`SessionError::InvalidFilter`] for invalid
    /// values or filters that need an active snapshot.
    pub fn to_filter_context(&self, model: &Model) -> Result<FilterContext, SessionError> {
        let now = chrono::Local::now().naive_local();
        self.to_filter_context_at(model, now)
    }

    /// Like [`Self::to_filter_context`], using an explicit `now` timestamp
    /// for relative date/time filters.
    ///
    /// # Errors
    /// [`SessionError::UnknownTable`] / [`SessionError::UnknownColumn`] /
    /// [`SessionError::InvalidFilter`].
    pub fn to_filter_context_at(
        &self,
        model: &Model,
        now: NaiveDateTime,
    ) -> Result<FilterContext, SessionError> {
        let mut ctx = self.column_specs_to_context(model)?;
        for f in &self.ast_filters {
            if matches!(f.kind, FilterKind::TopN | FilterKind::VisualTopN) {
                return Err(SessionError::InvalidFilter(format!(
                    "Top N filter '{}' requires an active session snapshot",
                    f.name
                )));
            }
            let Some(condition) = &f.condition else {
                continue;
            };
            let resolved = if relative::is_relative(condition) {
                Cow::Owned(relative::resolve(condition, now).map_err(SessionError::InvalidFilter)?)
            } else {
                Cow::Borrowed(condition)
            };
            let mut conjuncts = Vec::new();
            flatten_and(&resolved, &mut conjuncts);
            for c in conjuncts {
                let (cols, pred) = compile_condition_cols(model, None, c)?;
                match cols.as_slice() {
                    [] => {
                        return Err(SessionError::InvalidFilter(
                            "the filter condition references no column".into(),
                        ));
                    }
                    [col] => ctx.add(single_column_filter(col, pred)),
                    _ => {
                        return Err(SessionError::InvalidFilter(format!(
                            "multi-column filter '{}' requires an active session snapshot",
                            f.name
                        )));
                    }
                }
            }
        }
        Ok(ctx)
    }

    /// Full engine filter context (excluding `TopN`, which requires DAX
    /// measure evaluation via [`resolve_top_n_filter`]), including
    /// multi-column `Tuple` and cross-column `Advanced` filters as
    /// [`TableFilter`]s and `ScopedEval` relative date anchors.
    ///
    /// # Errors
    /// [`SessionError::UnknownTable`] / [`SessionError::UnknownColumn`] /
    /// [`SessionError::InvalidFilter`].
    pub fn to_filter_context_with_snapshot(
        &self,
        model: &Model,
        snapshot: &EngineSnapshot,
        now: NaiveDateTime,
    ) -> Result<FilterContext, SessionError> {
        let mut ctx = self.column_specs_to_context(model)?;
        for f in &self.ast_filters {
            if matches!(f.kind, FilterKind::TopN | FilterKind::VisualTopN) {
                continue;
            }
            let Some(condition) = &f.condition else {
                continue;
            };
            let resolved = if relative::is_relative(condition) {
                Cow::Owned(
                    relative::resolve_with_snapshot(condition, now, model, snapshot)
                        .map_err(SessionError::InvalidFilter)?,
                )
            } else {
                Cow::Borrowed(condition)
            };
            let mut conjuncts = Vec::new();
            flatten_and(&resolved, &mut conjuncts);
            for c in conjuncts {
                let (cols, pred) = compile_condition_cols(model, Some(snapshot), c)?;
                let filters = compile_pred_to_engine(snapshot, cols, pred)
                    .map_err(SessionError::InvalidFilter)?;
                for ef in filters {
                    ctx.add(ef);
                }
            }
        }
        Ok(ctx)
    }

    fn column_specs_to_context(&self, model: &Model) -> Result<FilterContext, SessionError> {
        let mut ctx = FilterContext::new();
        for f in &self.filters {
            let table = model
                .table(&f.table)
                .ok_or_else(|| SessionError::UnknownTable(f.table.clone()))?;
            let column = table
                .column(&f.column)
                .ok_or_else(|| SessionError::UnknownColumn {
                    table: table.name.clone(),
                    column: f.column.clone(),
                })?;
            let mut keys = HashSet::with_capacity(f.values.len());
            for v in &f.values {
                let value = json_to_value(v, &column.data_type).map_err(|reason| {
                    SessionError::InvalidFilter(format!(
                        "{}: {reason}",
                        dax_column_ref(&table.name, &column.name)
                    ))
                })?;
                keys.insert(ValueKey::from(&value));
            }
            let filter = if f.exclude {
                let keys = Arc::new(keys);
                ColumnFilter::predicate(&table.name, &column.name, move |v| {
                    !keys.contains(&ValueKey::from(v))
                })
                .with_label("NOT IN")
            } else {
                ColumnFilter::in_keys(&table.name, &column.name, keys)
            };
            ctx.add(filter);
        }
        Ok(ctx)
    }
}

/// Evaluates a [`TopNSpec`] subquery under `base_ctx` (grouping by
/// `spec.columns` and ordering by `spec.order_by`), returning the engine
/// filters (`ColumnFilter::in_keys` or `TableFilter`) for the top/bottom `N`
/// items (including ties at the `N`th position).
///
/// # Errors
/// [`SessionError::UnknownTable`] / [`SessionError::UnknownColumn`] /
/// [`SessionError::InvalidFilter`] / [`SessionError::Cancelled`] /
/// [`SessionError::Dax`].
pub fn resolve_top_n_filter(
    snapshot: &Arc<EngineSnapshot>,
    model: &Arc<Model>,
    base_ctx: &FilterContext,
    spec: &TopNSpec,
    cancel: &CancellationToken,
) -> Result<Vec<EngineFilter>, SessionError> {
    if cancel.is_cancelled() {
        return Err(SessionError::Cancelled);
    }
    let count = usize::try_from(spec.count).unwrap_or(0);
    if count == 0 {
        return Ok(Vec::new());
    }
    let cols: Vec<ColumnRef> = spec
        .columns
        .iter()
        .map(|f| resolve_column_ref(model, Some(snapshot), f))
        .collect::<Result<Vec<_>, _>>()?;
    if cols.is_empty() {
        return Err(SessionError::InvalidFilter(
            "Top N filter has no target columns".into(),
        ));
    }
    let order_dax = field_to_dax_order_expr(model, &spec.order_by)?;
    let group_refs: Vec<String> = cols
        .iter()
        .map(|c| dax_column_ref(&c.table, &c.column))
        .collect();
    let dax = format!(
        "SUMMARIZECOLUMNS({}, \"__topn_val\", {})",
        group_refs.join(", "),
        order_dax
    );
    let eval_ctx = EvalContext::new(Arc::clone(snapshot), Arc::clone(model))
        .with_filter(base_ctx.clone())
        .with_cancellation_token(cancel.clone());
    let table = eval_ctx.evaluate_table(&dax)?;
    let mut rows = table.rows();
    let width = cols.len();
    let key = |r: &Vec<Value>| r.get(width).cloned().unwrap_or_default();
    rows.sort_by(|a, b| {
        let o = key(a).total_cmp(&key(b));
        if spec.descending { o.reverse() } else { o }
    });
    let mut keep = rows.len().min(count);
    if let Some(last) = keep.checked_sub(1).and_then(|i| rows.get(i)).map(key) {
        while rows
            .get(keep)
            .is_some_and(|r| key(r).total_cmp(&last).is_eq())
        {
            keep += 1;
        }
    }
    let mut keys: HashSet<Vec<ValueKey>> = HashSet::with_capacity(keep);
    for r in rows.iter().take(keep) {
        let tuple: Vec<ValueKey> = r
            .iter()
            .take(width)
            .zip(&cols)
            .map(|(v, c)| ValueKey::from(&coerce_value(v, &c.data_type)))
            .collect();
        if tuple.len() == width {
            keys.insert(tuple);
        }
    }
    let pred = Pred::In {
        cols: (0..width).collect(),
        keys: Arc::new(keys),
    };
    compile_pred_to_engine(snapshot, cols, pred).map_err(SessionError::InvalidFilter)
}

fn field_to_dax_order_expr(model: &Model, expr: &FieldExpr) -> Result<String, SessionError> {
    match expr {
        FieldExpr::Measure { entity, property } => Ok(dax_column_ref(entity, property)),
        FieldExpr::Column { entity, property } => {
            let col = resolve_column_ref(model, None, &FieldExpr::column(entity, property))?;
            Ok(format!("MAX({})", dax_column_ref(&col.table, &col.column)))
        }
        FieldExpr::Aggregation { expr, function } => {
            let col = resolve_column_ref(model, None, expr)?;
            let col_ref = dax_column_ref(&col.table, &col.column);
            let fn_name = match function {
                AggregationFunction::Sum => "SUM",
                AggregationFunction::Avg => "AVERAGE",
                AggregationFunction::DistinctCount => "DISTINCTCOUNT",
                AggregationFunction::Min => "MIN",
                AggregationFunction::Max => "MAX",
                AggregationFunction::CountNonNull => "COUNT",
                AggregationFunction::Median => "MEDIAN",
                AggregationFunction::StdDev => "STDEV.S",
                AggregationFunction::Var => "VAR.S",
                AggregationFunction::Unknown(code) => {
                    return Err(SessionError::InvalidFilter(format!(
                        "unsupported Top N aggregation function code {code}"
                    )));
                }
            };
            Ok(format!("{fn_name}({col_ref})"))
        }
        other => Err(SessionError::InvalidFilter(format!(
            "unsupported Top N order-by expression: {}",
            other.query_ref().unwrap_or_else(|| "expression".into())
        ))),
    }
}

/// Parses a Top N filter definition (`raw["filter"]` of a `TopN` filter card):
/// `From` has a subquery source with `Select`, `OrderBy` and `Top`, and
/// `Where` is `In { Expressions, Table: subquery }`.
#[must_use]
pub fn parse_top_n(def: &Json) -> Option<TopNSpec> {
    let outer = Aliases::of(def);
    let query = def
        .get("From")
        .and_then(Json::as_array)?
        .iter()
        .find_map(|s| s.get("Expression")?.get("Subquery")?.get("Query"))?;
    let inner = Aliases::of(query);
    let order = query.get("OrderBy").and_then(Json::as_array)?.first()?;
    let order_by = parse_pbir_field(order.get("Expression")?, &inner);
    let descending = order.get("Direction").and_then(Json::as_i64) != Some(1);
    let count = query.get("Top").and_then(Json::as_i64)?;
    let columns: Vec<FieldExpr> = def
        .get("Where")
        .and_then(Json::as_array)
        .and_then(|w| w.first())
        .and_then(|w| w.get("Condition")?.get("In")?.get("Expressions"))
        .and_then(Json::as_array)
        .map(|exprs| exprs.iter().map(|e| parse_pbir_field(e, &outer)).collect())
        .or_else(|| {
            query
                .get("Select")
                .and_then(Json::as_array)
                .map(|s| s.iter().map(|e| parse_pbir_field(e, &inner)).collect())
        })?;
    if columns.is_empty() {
        return None;
    }
    Some(TopNSpec {
        columns,
        order_by,
        descending,
        count,
    })
}

#[derive(Debug, Clone, Default)]
struct Aliases(HashMap<String, String>);

impl Aliases {
    fn of(def: &Json) -> Self {
        let mut map = HashMap::new();
        for source in def
            .get("From")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            if let (Some(name), Some(entity)) = (
                source.get("Name").and_then(Json::as_str),
                source.get("Entity").and_then(Json::as_str),
            ) {
                map.insert(name.to_owned(), entity.to_owned());
            }
        }
        Self(map)
    }

    fn entity_of(&self, expr: &Json) -> Option<String> {
        let source_ref = expr.get("SourceRef")?;
        if let Some(entity) = source_ref.get("Entity").and_then(Json::as_str) {
            return Some(entity.to_owned());
        }
        let alias = source_ref.get("Source").and_then(Json::as_str)?;
        self.0.get(alias).cloned()
    }
}

fn parse_pbir_field(expr: &Json, aliases: &Aliases) -> FieldExpr {
    let unknown = || FieldExpr::Unknown(expr.clone());
    if let Some(p) = expr.get("Column").or_else(|| expr.get("Measure")) {
        let entity = p.get("Expression").and_then(|e| aliases.entity_of(e));
        let property = p.get("Property").and_then(Json::as_str);
        return match (entity, property) {
            (Some(entity), Some(property)) if expr.get("Column").is_some() => {
                FieldExpr::column(entity, property)
            }
            (Some(entity), Some(property)) => FieldExpr::measure(entity, property),
            _ => unknown(),
        };
    }
    if let Some(a) = expr.get("Aggregation") {
        let function = a.get("Function").and_then(Json::as_i64);
        return match (a.get("Expression"), function) {
            (Some(inner), Some(code)) => FieldExpr::aggregation(
                parse_pbir_field(inner, aliases),
                AggregationFunction::from_code(code),
            ),
            _ => unknown(),
        };
    }
    if let Some(hl) = expr.get("HierarchyLevel") {
        let level = hl.get("Level").and_then(Json::as_str);
        let hierarchy = hl.get("Expression").and_then(|e| e.get("Hierarchy"));
        let name = hierarchy
            .and_then(|h| h.get("Hierarchy"))
            .and_then(Json::as_str);
        let inner = hierarchy.and_then(|h| h.get("Expression"));
        let (entity, variation) = match inner {
            Some(e) if e.get("PropertyVariationSource").is_some() => {
                let pvs = &e["PropertyVariationSource"];
                (
                    pvs.get("Expression").and_then(|x| aliases.entity_of(x)),
                    Some(PropertyVariation {
                        name: pvs
                            .get("Name")
                            .and_then(Json::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        property: pvs
                            .get("Property")
                            .and_then(Json::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    }),
                )
            }
            Some(e) => (aliases.entity_of(e), None),
            None => (None, None),
        };
        return match (entity, name, level) {
            (Some(entity), Some(hierarchy), Some(level)) => FieldExpr::HierarchyLevel {
                entity,
                hierarchy: hierarchy.to_owned(),
                level: level.to_owned(),
                variation,
            },
            _ => unknown(),
        };
    }
    if let Some(value) = expr
        .get("Literal")
        .and_then(|l| l.get("Value"))
        .and_then(Json::as_str)
    {
        return FieldExpr::Literal(Literal::new(value));
    }
    unknown()
}

/// Converts a JSON filter value to an engine value of a column's type.
pub(crate) fn json_to_value(v: &Json, data_type: &DataType) -> Result<Value, String> {
    Ok(match v {
        Json::Null => Value::Blank,
        Json::Bool(b) => Value::Boolean(*b),
        Json::Number(n) => {
            let int = n.as_i64();
            let float = n.as_f64();
            match data_type {
                DataType::String => Value::String(Arc::from(n.to_string())),
                DataType::Decimal => float
                    .and_then(Value::decimal_from_f64)
                    .ok_or_else(|| format!("{n} is not a valid fixed decimal"))?,
                DataType::DateTime => float
                    .and_then(Value::from_oadate)
                    .ok_or_else(|| format!("{n} is not a valid date serial number"))?,
                _ => match (int, float) {
                    (Some(i), _) => Value::Integer(i),
                    (None, Some(f)) => Value::Double(f),
                    _ => return Err(format!("{n} is not a supported number")),
                },
            }
        }
        Json::String(s) => text_to_value(s, data_type),
        Json::Array(_) | Json::Object(_) => {
            return Err("filter values must be strings, numbers, booleans or null".into());
        }
    })
}

/// Text filter value of a column's type; text that does not parse stays
/// text (and so matches nothing in a numeric column).
fn text_to_value(s: &str, data_type: &DataType) -> Value {
    let t = s.trim();
    let parsed = match data_type {
        DataType::Int64 => t
            .parse::<i64>()
            .ok()
            .map(Value::Integer)
            .or_else(|| t.parse::<f64>().ok().map(Value::Double)),
        DataType::Double => t.parse::<f64>().ok().map(Value::Double),
        DataType::Decimal => t.parse::<f64>().ok().and_then(Value::decimal_from_f64),
        DataType::Boolean => match t.to_ascii_lowercase().as_str() {
            "true" => Some(Value::Boolean(true)),
            "false" => Some(Value::Boolean(false)),
            _ => None,
        },
        DataType::DateTime => parse_datetime(t),
        _ => None,
    };
    parsed.unwrap_or_else(|| Value::String(Arc::from(s)))
}

/// `YYYY-MM-DD[(T| )hh:mm[:ss[.fff]]]` (an optional trailing `Z` is
/// ignored).
pub(crate) fn parse_datetime(text: &str) -> Option<Value> {
    let t = text.trim().trim_end_matches('Z');
    for f in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(t, f) {
            return Some(Value::DateTime(dt.and_utc().timestamp_micros()));
        }
    }
    chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|dt| Value::DateTime(dt.and_utc().timestamp_micros()))
}

/// Report-level filters of `report` as a [`FilterSpec`].
#[must_use]
pub fn filters_from_report(report: &Report) -> FilterSpec {
    filters_from(&report.filters)
}

/// Page-level filters of `page` as a [`FilterSpec`] (combine with
/// [`filters_from_report`] via [`FilterSpec::extend`]).
#[must_use]
pub fn filters_from_page(page: &Page) -> FilterSpec {
    filters_from(&page.filters)
}

/// Translates report-AST filters:
/// - single-column categorical `In` / `Not In` selections become
///   [`ColumnFilterSpec`]s in `filters`;
/// - `Advanced`, `TopN` / `VisualTopN`, `RelativeDate`, `RelativeTime`,
///   `Tuple`, and `Range` filters go into `ast_filters`;
/// - filters without a condition/definition are no-ops and skipped;
/// - filters with unrecognized `Unknown` expressions go into `unsupported`.
#[must_use]
pub fn filters_from(filters: &[Filter]) -> FilterSpec {
    let mut spec = FilterSpec::default();
    for f in filters {
        let unsupported = |reason: &str| UnsupportedFilter {
            name: f.name.clone(),
            kind: f.kind.as_str().to_owned(),
            field: f.field.as_ref().and_then(FieldExpr::query_ref),
            reason: reason.to_owned(),
        };
        if matches!(f.kind, FilterKind::TopN | FilterKind::VisualTopN) {
            if let Some(def) = f.raw.get("filter") {
                if parse_top_n(def).is_some() {
                    spec.ast_filters.push(f.clone());
                } else {
                    spec.unsupported
                        .push(unsupported("Top N filter definition could not be parsed"));
                }
            } else if f.condition.is_some() {
                spec.ast_filters.push(f.clone());
            }
            continue;
        }
        let Some(condition) = &f.condition else {
            continue;
        };
        if has_unknown_non_relative(condition) {
            spec.unsupported
                .push(unsupported("filter contains an unrecognized expression"));
            continue;
        }
        if matches!(f.kind, FilterKind::Categorical) {
            let (inner, exclude) = match condition {
                Condition::Not(inner) => (inner.as_ref(), true),
                other => (other, false),
            };
            if let Ok(column_filter) = in_filter(inner, exclude) {
                spec.filters.push(column_filter);
                continue;
            }
        }
        spec.ast_filters.push(f.clone());
    }
    spec
}

fn has_unknown_non_relative(c: &Condition) -> bool {
    match c {
        Condition::Unknown(_) => true,
        Condition::And(a, b) | Condition::Or(a, b) => {
            has_unknown_non_relative(a) || has_unknown_non_relative(b)
        }
        Condition::Not(inner) => has_unknown_non_relative(inner),
        _ => {
            let mut unknown = false;
            c.visit_fields(&mut |f| {
                if matches!(f, FieldExpr::Unknown(_)) && !relative::is_relative_expr(f) {
                    unknown = true;
                }
            });
            unknown
        }
    }
}

/// A single-column `In` condition as a column filter.
fn in_filter(condition: &Condition, exclude: bool) -> Result<ColumnFilterSpec, String> {
    let Condition::In { exprs, values } = condition else {
        return Err("not an In condition".into());
    };
    let [expr] = exprs.as_slice() else {
        return Err("multi-column (tuple) filter".into());
    };
    let FieldExpr::Column { entity, property } = expr else {
        return Err("not a bare column filter".into());
    };
    let mut out = Vec::with_capacity(values.len());
    for row in values {
        let [literal] = row.as_slice() else {
            return Err("multi-column (tuple) value".into());
        };
        let value = literal
            .value()
            .map_err(|e| format!("cannot read filter value: {e}"))?;
        out.push(literal_to_json(&value));
    }
    Ok(ColumnFilterSpec {
        table: entity.clone(),
        column: property.clone(),
        values: out,
        exclude,
    })
}

fn literal_to_json(v: &LiteralValue) -> Json {
    match v {
        LiteralValue::Text(s) | LiteralValue::DateTime(s) => Json::String(s.clone()),
        LiteralValue::Integer(i) => Json::from(*i),
        LiteralValue::Double(f) | LiteralValue::Decimal(f) => {
            serde_json::Number::from_f64(*f).map_or(Json::Null, Json::Number)
        }
        LiteralValue::Boolean(b) => Json::Bool(*b),
        LiteralValue::Null => Json::Null,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ColumnRef {
    table: String,
    column: String,
    data_type: DataType,
}

impl ColumnRef {
    fn same(&self, other: &ColumnRef) -> bool {
        names_eq(&self.table, &other.table) && names_eq(&self.column, &other.column)
    }
}

fn resolve_column_ref(
    model: &Model,
    snapshot: Option<&EngineSnapshot>,
    field: &FieldExpr,
) -> Result<ColumnRef, SessionError> {
    let (table, column) = match field {
        FieldExpr::Column { entity, property } => (entity.as_str(), property.as_str()),
        FieldExpr::HierarchyLevel {
            entity,
            hierarchy,
            level,
            variation,
        } => {
            if variation.is_some() {
                return Err(SessionError::InvalidFilter(format!(
                    "auto date/time hierarchy level {entity}.{hierarchy}.{level} is not supported"
                )));
            }
            let lvl = model
                .table(entity)
                .and_then(|t| t.hierarchy(hierarchy))
                .and_then(|h| h.level(level))
                .ok_or_else(|| {
                    SessionError::InvalidFilter(format!(
                        "hierarchy level {entity}.{hierarchy}.{level} is not in the model"
                    ))
                })?;
            (entity.as_str(), lvl.column.as_str())
        }
        FieldExpr::Measure { entity, property } => {
            return Err(SessionError::InvalidFilter(format!(
                "{entity}.{property} is a measure, not a column"
            )));
        }
        other => {
            return Err(SessionError::InvalidFilter(format!(
                "unsupported field {}",
                other.query_ref().unwrap_or_else(|| "expression".into())
            )));
        }
    };
    let t = model
        .table(table)
        .ok_or_else(|| SessionError::UnknownTable(table.to_owned()))?;
    let c = t
        .column(column)
        .ok_or_else(|| SessionError::UnknownColumn {
            table: t.name.clone(),
            column: column.to_owned(),
        })?;
    if let Some(snap) = snapshot {
        let loaded = snap.table(&t.name).is_ok_and(|d| d.has_column(&c.name));
        if !loaded {
            return Err(SessionError::InvalidFilter(format!(
                "column {}.{} has no data",
                t.name, c.name
            )));
        }
    }
    Ok(ColumnRef {
        table: t.name.clone(),
        column: c.name.clone(),
        data_type: c.data_type.clone(),
    })
}

fn compile_condition_cols(
    model: &Model,
    snapshot: Option<&EngineSnapshot>,
    c: &Condition,
) -> Result<(Vec<ColumnRef>, Pred), SessionError> {
    let mut cols: Vec<ColumnRef> = Vec::new();
    let pred = {
        let mut resolve = |f: &FieldExpr| -> Result<(usize, Option<DataType>), SessionError> {
            let col = resolve_column_ref(model, snapshot, f)?;
            let dt = col.data_type.clone();
            let idx = match cols.iter().position(|c| c.same(&col)) {
                Some(i) => i,
                None => {
                    cols.push(col);
                    cols.len() - 1
                }
            };
            Ok((idx, Some(dt)))
        };
        compile_pred(c, &mut resolve)?
    };
    Ok((cols, pred))
}

fn compile_pred_to_engine(
    snapshot: &EngineSnapshot,
    cols: Vec<ColumnRef>,
    pred: Pred,
) -> Result<Vec<EngineFilter>, String> {
    match cols.as_slice() {
        [] => Err("the condition references no column".into()),
        [col] => Ok(vec![single_column_filter(col, pred)]),
        _ if cols.iter().all(|c| names_eq(&c.table, &cols[0].table)) => {
            let table = cols[0].table.clone();
            let rows = scan_rows(snapshot, &table, &cols, &pred)?;
            let blank = pred.eval(&vec![Value::Blank; cols.len()]);
            Ok(vec![EngineFilter::Table(
                TableFilter::new(table, rows)
                    .base_only()
                    .with_blank_row(blank),
            )])
        }
        _ => compile_cross_table(snapshot, cols, pred),
    }
}

fn compile_cross_table(
    snapshot: &EngineSnapshot,
    cols: Vec<ColumnRef>,
    pred: Pred,
) -> Result<Vec<EngineFilter>, String> {
    if let Pred::In { keys, .. } = &pred
        && keys.len() == 1
    {
        return Ok(per_column_in(&cols, keys));
    }
    let graph = snapshot.graph();
    let covers = |base: &str| {
        cols.iter()
            .all(|c| graph.expanded_path(base, &c.table).is_some())
    };
    let base = cols
        .iter()
        .map(|c| c.table.clone())
        .find(|t| covers(t))
        .or_else(|| snapshot.table_names().into_iter().find(|t| covers(t)));
    if let Some(base) = base {
        let rows = scan_rows(snapshot, &base, &cols, &pred)?;
        return Ok(vec![EngineFilter::Table(TableFilter::new(base, rows))]);
    }
    let Pred::In { keys, .. } = &pred else {
        return Err("the condition spans tables without a relationship path".into());
    };
    Ok(per_column_in(&cols, keys))
}

fn scan_rows(
    snapshot: &EngineSnapshot,
    base: &str,
    cols: &[ColumnRef],
    pred: &Pred,
) -> Result<RowSet, String> {
    let err = |e: pbi_engine::EngineError| e.to_string();
    let data = snapshot.table(base).map_err(err)?;
    let n = data.row_count();
    if n.saturating_mul(cols.len()) > MAX_SCAN_ROWS {
        return Err(format!(
            "table '{base}' is too large for a multi-column filter"
        ));
    }
    let graph = snapshot.graph();
    let mut readers = Vec::with_capacity(cols.len());
    for c in cols {
        let path = graph
            .expanded_path(base, &c.table)
            .ok_or_else(|| format!("no relationship path from '{base}' to '{}'", c.table))?
            .to_vec();
        let enc = snapshot
            .table(&c.table)
            .and_then(|t| t.encoded(&c.column))
            .map_err(err)?;
        readers.push((path, enc));
    }
    let mut row_values = vec![Value::Blank; cols.len()];
    let mut keep = Vec::new();
    for row in 0..n {
        for (slot, (path, enc)) in row_values.iter_mut().zip(&readers) {
            *slot = if path.is_empty() {
                enc.value_at(row).cloned().unwrap_or(Value::Blank)
            } else {
                graph
                    .follow(path, row)
                    .and_then(|r| enc.value_at(r).cloned())
                    .unwrap_or(Value::Blank)
            };
        }
        if pred.eval(&row_values) {
            keep.push(row);
        }
    }
    Ok(RowSet::from_rows(n, keep))
}

fn per_column_in(cols: &[ColumnRef], keys: &HashSet<Vec<ValueKey>>) -> Vec<EngineFilter> {
    cols.iter()
        .enumerate()
        .map(|(i, col)| {
            let values: HashSet<ValueKey> = keys.iter().filter_map(|t| t.get(i).cloned()).collect();
            EngineFilter::Column(ColumnFilter::in_keys(
                col.table.as_str(),
                col.column.as_str(),
                values,
            ))
        })
        .collect()
}

fn single_column_filter(col: &ColumnRef, pred: Pred) -> EngineFilter {
    if let Pred::In { keys, .. } = &pred {
        let keys: HashSet<ValueKey> = keys.iter().filter_map(|t| t.first().cloned()).collect();
        return EngineFilter::Column(ColumnFilter::in_keys(
            col.table.as_str(),
            col.column.as_str(),
            keys,
        ));
    }
    let label = pred.label();
    EngineFilter::Column(
        ColumnFilter::predicate(col.table.as_str(), col.column.as_str(), move |v| {
            pred.eval(std::slice::from_ref(v))
        })
        .with_label(label),
    )
}

fn flatten_and<'c>(c: &'c Condition, out: &mut Vec<&'c Condition>) {
    match c {
        Condition::And(a, b) => {
            flatten_and(a, out);
            flatten_and(b, out);
        }
        other => out.push(other),
    }
}

#[derive(Debug, Clone)]
enum Pred {
    In {
        cols: Vec<usize>,
        keys: Arc<HashSet<Vec<ValueKey>>>,
    },
    Cmp {
        col: usize,
        kind: ComparisonKind,
        value: Value,
    },
    Between {
        col: usize,
        lower: Value,
        upper: Value,
    },
    Contains {
        col: usize,
        needle: String,
    },
    StartsWith {
        col: usize,
        needle: String,
    },
    IsBlank {
        col: usize,
    },
    And(Box<Pred>, Box<Pred>),
    Or(Box<Pred>, Box<Pred>),
    Not(Box<Pred>),
}

impl Pred {
    fn eval(&self, row: &[Value]) -> bool {
        let get = |i: usize| row.get(i).unwrap_or(&Value::Blank);
        match self {
            Pred::In { cols, keys } => {
                let tuple: Vec<ValueKey> = cols.iter().map(|&i| ValueKey::from(get(i))).collect();
                keys.contains(&tuple)
            }
            Pred::Cmp { col, kind, value } => eval_cmp(get(*col), *kind, value),
            Pred::Between { col, lower, upper } => {
                let v = get(*col);
                eval_cmp(v, ComparisonKind::GreaterThanOrEqual, lower)
                    && eval_cmp(v, ComparisonKind::LessThanOrEqual, upper)
            }
            Pred::Contains { col, needle } => {
                let Some(s) = as_text(get(*col)) else {
                    return false;
                };
                s.contains(needle.as_str())
            }
            Pred::StartsWith { col, needle } => {
                let Some(s) = as_text(get(*col)) else {
                    return false;
                };
                s.starts_with(needle.as_str())
            }
            Pred::IsBlank { col } => get(*col).is_blank(),
            Pred::And(a, b) => a.eval(row) && b.eval(row),
            Pred::Or(a, b) => a.eval(row) || b.eval(row),
            Pred::Not(inner) => !inner.eval(row),
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Pred::In { .. } => "IN",
            Pred::Cmp { .. } => "CMP",
            Pred::Between { .. } => "BETWEEN",
            Pred::Contains { .. } => "CONTAINS",
            Pred::StartsWith { .. } => "STARTSWITH",
            Pred::IsBlank { .. } => "ISBLANK",
            Pred::And(..) => "AND",
            Pred::Or(..) => "OR",
            Pred::Not(_) => "NOT",
        }
    }
}

fn compile_pred(
    c: &Condition,
    resolve: &mut impl FnMut(&FieldExpr) -> Result<(usize, Option<DataType>), SessionError>,
) -> Result<Pred, SessionError> {
    match c {
        Condition::In { exprs, values } => {
            if exprs.is_empty() {
                return Err(SessionError::InvalidFilter(
                    "In filter has no expressions".into(),
                ));
            }
            let resolved: Vec<(usize, Option<DataType>)> = exprs
                .iter()
                .map(&mut *resolve)
                .collect::<Result<Vec<_>, _>>()?;
            let mut keys = HashSet::with_capacity(values.len());
            for row in values {
                if row.len() != resolved.len() {
                    return Err(SessionError::InvalidFilter(format!(
                        "filter tuple has {} values, expected {}",
                        row.len(),
                        resolved.len()
                    )));
                }
                let tuple: Vec<ValueKey> = row
                    .iter()
                    .zip(&resolved)
                    .map(|(lit, (_, dt))| literal_to_value(lit, dt.as_ref()))
                    .collect::<Result<Vec<_>, _>>()?
                    .iter()
                    .map(ValueKey::from)
                    .collect();
                keys.insert(tuple);
            }
            Ok(Pred::In {
                cols: resolved.into_iter().map(|(i, _)| i).collect(),
                keys: Arc::new(keys),
            })
        }
        Condition::Comparison { kind, left, right } => {
            let FieldExpr::Literal(lit) = right else {
                return Err(SessionError::InvalidFilter(
                    "comparison right-hand side must be a literal".into(),
                ));
            };
            let (col, dt) = resolve(left)?;
            let value = literal_to_value(lit, dt.as_ref())?;
            if *kind == ComparisonKind::Equal && value.is_blank() {
                return Ok(Pred::IsBlank { col });
            }
            Ok(Pred::Cmp {
                col,
                kind: *kind,
                value,
            })
        }
        Condition::Between { expr, lower, upper } => {
            let (FieldExpr::Literal(lo), FieldExpr::Literal(hi)) = (lower, upper) else {
                return Err(SessionError::InvalidFilter(
                    "Between bounds must be literals".into(),
                ));
            };
            let (col, dt) = resolve(expr)?;
            Ok(Pred::Between {
                col,
                lower: literal_to_value(lo, dt.as_ref())?,
                upper: literal_to_value(hi, dt.as_ref())?,
            })
        }
        Condition::Contains { left, right } => {
            let (col, needle) = text_op(left, right, resolve, "Contains")?;
            Ok(Pred::Contains { col, needle })
        }
        Condition::StartsWith { left, right } => {
            let (col, needle) = text_op(left, right, resolve, "StartsWith")?;
            Ok(Pred::StartsWith { col, needle })
        }
        Condition::And(a, b) => Ok(Pred::And(
            Box::new(compile_pred(a, resolve)?),
            Box::new(compile_pred(b, resolve)?),
        )),
        Condition::Or(a, b) => Ok(Pred::Or(
            Box::new(compile_pred(a, resolve)?),
            Box::new(compile_pred(b, resolve)?),
        )),
        Condition::Not(inner) => Ok(Pred::Not(Box::new(compile_pred(inner, resolve)?))),
        Condition::Unknown(_) => Err(SessionError::InvalidFilter(
            "unsupported filter condition".into(),
        )),
    }
}

fn text_op(
    left: &FieldExpr,
    right: &FieldExpr,
    resolve: &mut impl FnMut(&FieldExpr) -> Result<(usize, Option<DataType>), SessionError>,
    name: &str,
) -> Result<(usize, String), SessionError> {
    let FieldExpr::Literal(lit) = right else {
        return Err(SessionError::InvalidFilter(format!(
            "{name} pattern must be a literal"
        )));
    };
    let (col, _) = resolve(left)?;
    let needle = match lit
        .value()
        .map_err(|e| SessionError::InvalidFilter(e.to_string()))?
    {
        LiteralValue::Text(s) => fold_text(&s),
        LiteralValue::Null => String::new(),
        other => fold_text(&literal_to_json(&other).to_string()),
    };
    Ok((col, needle))
}

fn literal_to_value(lit: &Literal, data_type: Option<&DataType>) -> Result<Value, SessionError> {
    let lv = lit
        .value()
        .map_err(|e| SessionError::InvalidFilter(e.to_string()))?;
    let v = match lv {
        LiteralValue::Null => Value::Blank,
        LiteralValue::Boolean(b) => Value::Boolean(b),
        LiteralValue::Integer(i) => Value::Integer(i),
        LiteralValue::Double(f) => Value::Double(f),
        LiteralValue::Decimal(f) => Value::decimal_from_f64(f).unwrap_or(Value::Double(f)),
        LiteralValue::DateTime(s) => parse_datetime(&s).unwrap_or(Value::String(Arc::from(s))),
        LiteralValue::Text(s) => Value::String(Arc::from(s)),
    };
    Ok(match data_type {
        Some(dt) => coerce_value(&v, dt),
        None => v,
    })
}

fn coerce_value(v: &Value, data_type: &DataType) -> Value {
    match (v, data_type) {
        (Value::Blank, _) => Value::Blank,
        (Value::String(s), dt) => text_to_value(s, dt),
        (Value::Integer(i), DataType::Double) => Value::Double(*i as f64),
        (Value::Integer(i), DataType::Decimal) => {
            Value::decimal_from_f64(*i as f64).unwrap_or_else(|| v.clone())
        }
        (Value::Double(f), DataType::Decimal) => {
            Value::decimal_from_f64(*f).unwrap_or_else(|| v.clone())
        }
        (Value::Integer(i), DataType::DateTime) => {
            Value::from_oadate(*i as f64).unwrap_or_else(|| v.clone())
        }
        (Value::Double(f), DataType::DateTime) => {
            Value::from_oadate(*f).unwrap_or_else(|| v.clone())
        }
        (other, DataType::String) => Value::String(Arc::from(other.to_string())),
        _ => v.clone(),
    }
}

fn as_text(v: &Value) -> Option<String> {
    match v {
        Value::Blank => None,
        Value::String(s) => Some(fold_text(s)),
        other => Some(fold_text(&other.to_string())),
    }
}

fn eval_cmp(left: &Value, kind: ComparisonKind, right: &Value) -> bool {
    if right.is_blank() {
        return match kind {
            ComparisonKind::Equal => left.is_blank(),
            ComparisonKind::LessThan | ComparisonKind::GreaterThan => false,
            ComparisonKind::LessThanOrEqual | ComparisonKind::GreaterThanOrEqual => left.is_blank(),
        };
    }
    // DAX semantics: BLANK coerces to 0 / "" / false / 1899-12-30 when
    // compared to a non-blank literal.
    let left_coerced: Cow<'_, Value> = if left.is_blank() {
        Cow::Owned(match right {
            Value::Integer(_) => Value::Integer(0),
            Value::Double(_) => Value::Double(0.0),
            Value::Decimal(_) => Value::Decimal(0),
            Value::Boolean(_) => Value::Boolean(false),
            Value::String(_) => Value::String(Arc::from("")),
            Value::DateTime(_) => Value::from_oadate(0.0).unwrap_or(Value::Blank),
            Value::Blank => Value::Blank,
        })
    } else {
        Cow::Borrowed(left)
    };
    let ord = match (left_coerced.as_ref(), right) {
        (Value::String(a), Value::String(b)) => fold_text(a).cmp(&fold_text(b)),
        (Value::Integer(a), Value::Double(b)) => (*a as f64).total_cmp(b),
        (Value::Double(a), Value::Integer(b)) => a.total_cmp(&(*b as f64)),
        (a, b) => a.total_cmp(b),
    };
    match kind {
        ComparisonKind::Equal => ord.is_eq(),
        ComparisonKind::LessThan => ord.is_lt(),
        ComparisonKind::LessThanOrEqual => ord.is_le(),
        ComparisonKind::GreaterThan => ord.is_gt(),
        ComparisonKind::GreaterThanOrEqual => ord.is_ge(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use pbi_model::{Column, Literal, Table};
    use serde_json::json;

    fn model() -> Model {
        let mut t = Table::new("Stores");
        t.columns = vec![
            Column::data("Region", DataType::String),
            Column::data("Count", DataType::Int64),
            Column::data("When", DataType::DateTime),
        ];
        Model {
            tables: vec![t],
            ..Model::default()
        }
    }

    fn filter(kind: FilterKind, condition: Condition) -> Filter {
        Filter {
            name: "f".into(),
            kind,
            condition: Some(condition),
            ..Filter::default()
        }
    }

    fn in_condition(values: &[Literal]) -> Condition {
        Condition::In {
            exprs: vec![FieldExpr::column("Stores", "Region")],
            values: values.iter().map(|v| vec![v.clone()]).collect(),
        }
    }

    #[test]
    fn categorical_in_and_not_in_are_translated() {
        let filters = vec![
            filter(
                FilterKind::Categorical,
                in_condition(&[Literal::text("West")]),
            ),
            filter(
                FilterKind::Categorical,
                Condition::Not(Box::new(in_condition(&[Literal::null()]))),
            ),
            Filter {
                name: "empty".into(),
                ..Filter::default()
            },
        ];
        let spec = filters_from(&filters);
        assert_eq!(
            spec.filters,
            vec![
                ColumnFilterSpec::include("Stores", "Region", ["West"]),
                ColumnFilterSpec::exclude("Stores", "Region", [Json::Null]),
            ]
        );
        assert!(spec.ast_filters.is_empty());
        assert!(spec.unsupported.is_empty());
        let ctx = spec.to_filter_context(&model()).unwrap();
        assert_eq!(ctx.len(), 2);
    }

    #[test]
    fn advanced_top_n_relative_and_tuple_are_accepted() {
        let topn_def = json!({
            "Version": 2,
            "From": [{
                "Name": "subquery",
                "Expression": {
                    "Subquery": {
                        "Query": {
                            "Version": 2,
                            "From": [{"Name": "s", "Entity": "Stores", "Type": 0}],
                            "Select": [{"Column": {"Expression": {"SourceRef": {"Source": "s"}}, "Property": "Region"}}],
                            "OrderBy": [{"Direction": 2, "Expression": {"Measure": {"Expression": {"SourceRef": {"Source": "s"}}, "Property": "Sales"}}}],
                            "Top": 5
                        }
                    }
                }
            }],
            "Where": [{"Condition": {"In": {"Expressions": [{"Column": {"Expression": {"SourceRef": {"Entity": "Stores"}}, "Property": "Region"}}], "Table": {"SourceRef": {"Source": "subquery"}}}}}]
        });
        let topn = Filter {
            name: "top5".into(),
            kind: FilterKind::TopN,
            raw: json!({ "filter": topn_def }),
            ..Filter::default()
        };

        let filters = vec![
            filter(
                FilterKind::Advanced,
                Condition::Contains {
                    left: FieldExpr::column("Stores", "Region"),
                    right: FieldExpr::Literal(Literal::text("est")),
                },
            ),
            topn,
            filter(
                FilterKind::RelativeDate,
                relative::RelativeDateSpec::default()
                    .condition(&FieldExpr::column("Stores", "When")),
            ),
            filter(
                FilterKind::Tuple,
                Condition::In {
                    exprs: vec![
                        FieldExpr::column("Stores", "Region"),
                        FieldExpr::column("Stores", "Count"),
                    ],
                    values: vec![vec![Literal::text("West"), Literal::integer(10)]],
                },
            ),
        ];
        let spec = filters_from(&filters);
        assert!(spec.unsupported.is_empty());
        assert_eq!(spec.ast_filters.len(), 4);
        assert_eq!(spec.top_n_specs().len(), 1);
        assert_eq!(spec.top_n_specs()[0].count, 5);
    }

    #[test]
    fn advanced_single_column_compiles_without_snapshot() {
        let m = model();
        let adv = filter(
            FilterKind::Advanced,
            Condition::And(
                Box::new(Condition::StartsWith {
                    left: FieldExpr::column("Stores", "Region"),
                    right: FieldExpr::Literal(Literal::text("we")),
                }),
                Box::new(Condition::Not(Box::new(Condition::Comparison {
                    kind: ComparisonKind::Equal,
                    left: FieldExpr::column("Stores", "Region"),
                    right: FieldExpr::Literal(Literal::null()),
                }))),
            ),
        );
        let spec = FilterSpec::new().with_ast(adv);
        let ctx = spec.to_filter_context(&m).unwrap();
        assert_eq!(ctx.len(), 2);
    }

    #[test]
    fn values_are_converted_to_the_column_type() {
        let m = model();
        let spec = FilterSpec::new()
            .with(ColumnFilterSpec::include("stores", "COUNT", ["42"]))
            .with(ColumnFilterSpec::include(
                "Stores",
                "When",
                ["2024-01-02T03:04:05"],
            ));
        assert!(spec.to_filter_context(&m).is_ok());
        assert_eq!(text_to_value("42", &DataType::Int64), Value::Integer(42));
        assert_eq!(
            text_to_value("2024-01-02", &DataType::DateTime),
            Value::date(2024, 1, 2).unwrap()
        );
        let bad = FilterSpec::new().with(ColumnFilterSpec::include("Nope", "x", [1]));
        assert!(matches!(
            bad.to_filter_context(&m),
            Err(SessionError::UnknownTable(_))
        ));
        let bad = FilterSpec::new().with(ColumnFilterSpec {
            table: "Stores".into(),
            column: "Count".into(),
            values: vec![serde_json::json!([1])],
            exclude: false,
        });
        assert!(matches!(
            bad.to_filter_context(&m),
            Err(SessionError::InvalidFilter(_))
        ));
    }

    #[test]
    fn spec_round_trips_through_json() {
        let spec = FilterSpec::new().with(ColumnFilterSpec::exclude("Stores", "Region", ["East"]));
        let json = serde_json::to_string(&spec).unwrap();
        assert_eq!(
            json,
            r#"{"filters":[{"table":"Stores","column":"Region","values":["East"],"exclude":true}]}"#
        );
        let back: FilterSpec = serde_json::from_str(&json).unwrap();
        assert_eq!(back, spec);
    }

    #[test]
    fn clipboard_paste_caps_at_2000_rows() {
        let lines: String = (1..=2500).map(|i| format!("Row {i}\n")).collect();
        let parsed = parse_clipboard_filter_values(&lines);
        assert_eq!(parsed.len(), 2000);
        assert_eq!(parsed.first().unwrap(), "Row 1");
        assert_eq!(parsed.last().unwrap(), "Row 2000");
    }
}
