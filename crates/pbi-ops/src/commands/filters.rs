//! Report, page, and visual filter CRUD, ordering, clearing, and distinct value
//! lookup commands (`report.filter.*`).

use pbi_model::mechanics_spec02::{Qualifier, Unit};
use pbi_model::{
    ClearAllFilters, Condition, CreateFilter, DeleteFilter, FieldExpr, Filter, FilterKind,
    FilterSortOrder, Literal, LiteralValue, ObjectId, Page, ReorderFilters, Report,
    SetFilterSortOrder, UpdateFilter,
};
use pbi_render::filter_builder::{
    AdvancedClause, AdvancedOperator, AdvancedValue, LogicalOperator, RelativeAnchor,
    build_advanced_condition, build_categorical_condition, build_relative_filter_def,
    build_top_n_filter_def, build_tuple_condition,
};
use pbi_session::{filters_from, filters_from_page, filters_from_report};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit::DocumentEditOut;
use super::{BASE, bounded, doc, loaded_doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::resolve;
use crate::workspace::Workspace;

/// Maximum distinct values returned in one `report.filter.values` page.
const MAX_FILTER_VALUES_LIMIT: usize = 2_000;

/// Filter container scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FilterScopeParam {
    Report,
    Page,
    Visual,
}

/// Kind of model field targeted by a filter card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FilterFieldKindParam {
    #[default]
    Column,
    Measure,
    HierarchyLevel,
}

/// Filter card type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FilterTypeParam {
    Categorical,
    Advanced,
    #[serde(alias = "TopN")]
    TopN,
    RelativeDate,
    RelativeTime,
    Tuple,
}

impl From<FilterTypeParam> for FilterKind {
    fn from(value: FilterTypeParam) -> Self {
        match value {
            FilterTypeParam::Categorical => Self::Categorical,
            FilterTypeParam::Advanced => Self::Advanced,
            FilterTypeParam::TopN => Self::TopN,
            FilterTypeParam::RelativeDate => Self::RelativeDate,
            FilterTypeParam::RelativeTime => Self::RelativeTime,
            FilterTypeParam::Tuple => Self::Tuple,
        }
    }
}

/// Filter pane sort order for a scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FilterSortOrderParam {
    Ascending,
    Descending,
    Custom,
}

impl From<FilterSortOrderParam> for FilterSortOrder {
    fn from(value: FilterSortOrderParam) -> Self {
        match value {
            FilterSortOrderParam::Ascending => Self::Ascending,
            FilterSortOrderParam::Descending => Self::Descending,
            FilterSortOrderParam::Custom => Self::Custom,
        }
    }
}

struct ResolvedFilterTarget {
    report_index: usize,
    page_index: Option<usize>,
    target_id: ObjectId,
    filters: Vec<Filter>,
}

fn resolve_filter_target(
    session: &pbi_session::Session,
    report: Option<&str>,
    scope: FilterScopeParam,
    page: Option<&str>,
    page_id: Option<u64>,
    visual: Option<&str>,
    visual_id: Option<u64>,
) -> Result<ResolvedFilterTarget, OpError> {
    let ri = resolve::report_index(session, report)?;
    let rep = resolve::report_at(session, ri)?;
    match scope {
        FilterScopeParam::Report => Ok(ResolvedFilterTarget {
            report_index: ri,
            page_index: None,
            target_id: rep.id,
            filters: rep.filters.clone(),
        }),
        FilterScopeParam::Page | FilterScopeParam::Visual => {
            let (pi, p) = resolve_page_in_report(&rep, page, page_id)?;
            if scope == FilterScopeParam::Page {
                return Ok(ResolvedFilterTarget {
                    report_index: ri,
                    page_index: Some(pi),
                    target_id: p.id,
                    filters: p.filters.clone(),
                });
            }
            let v = resolve_visual_in_page(&p, visual, visual_id)?;
            Ok(ResolvedFilterTarget {
                report_index: ri,
                page_index: Some(pi),
                target_id: v.id,
                filters: v.filters.clone(),
            })
        }
    }
}

fn resolve_page_in_report(
    rep: &Report,
    page: Option<&str>,
    page_id: Option<u64>,
) -> Result<(usize, Page), OpError> {
    if let Some(pid) = page_id {
        let idx = rep
            .pages
            .iter()
            .position(|p| p.id.get() == pid)
            .ok_or_else(|| OpError::not_found(format!("no page with id {pid}")))?;
        return Ok((idx, rep.pages[idx].clone()));
    }
    let idx = resolve::page_index(rep, page)?;
    let p = rep
        .pages
        .get(idx)
        .cloned()
        .ok_or_else(|| OpError::not_found("no such page"))?;
    Ok((idx, p))
}

fn resolve_visual_in_page<'a>(
    page: &'a Page,
    visual: Option<&str>,
    visual_id: Option<u64>,
) -> Result<&'a pbi_model::Visual, OpError> {
    if let Some(vid) = visual_id {
        return page
            .visuals
            .iter()
            .find(|v| v.id.get() == vid)
            .ok_or_else(|| OpError::not_found(format!("no visual with id {vid}")));
    }
    let name = visual.ok_or_else(|| OpError::invalid_params("visual or visualId is required"))?;
    resolve::visual(page, name)
}

fn make_field_expr(table: &str, field: &str, kind: FilterFieldKindParam) -> FieldExpr {
    match kind {
        FilterFieldKindParam::Column => FieldExpr::column(table, field),
        FilterFieldKindParam::Measure => FieldExpr::measure(table, field),
        FilterFieldKindParam::HierarchyLevel => FieldExpr::Unknown(json!({
            "HierarchyLevel": {
                "Expression": {
                    "Hierarchy": {
                        "Expression": { "SourceRef": { "Entity": table } },
                        "Hierarchy": field
                    }
                },
                "Level": field
            }
        })),
    }
}

fn json_to_literal(v: &Value) -> Literal {
    match v {
        Value::Null => Literal::null(),
        Value::Bool(b) => Literal::from_value(&LiteralValue::Boolean(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Literal::integer(i)
            } else if let Some(f) = n.as_f64() {
                Literal::from_value(&LiteralValue::Double(f))
            } else {
                Literal::text(&n.to_string())
            }
        }
        Value::String(s) => Literal::text(s),
        other => Literal::text(&other.to_string()),
    }
}

fn parse_advanced_value(v: &Value, is_date: bool) -> Option<AdvancedValue> {
    match v {
        Value::Null => None,
        Value::Bool(b) => Some(AdvancedValue::Boolean(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(AdvancedValue::Integer(i))
            } else {
                n.as_f64().map(AdvancedValue::Number)
            }
        }
        Value::String(s) => {
            if is_date {
                Some(AdvancedValue::DateTime(s.clone()))
            } else if s.trim().ends_with('%') {
                AdvancedValue::parse_numeric(s).or_else(|| Some(AdvancedValue::Text(s.clone())))
            } else {
                Some(AdvancedValue::Text(s.clone()))
            }
        }
        other => Some(AdvancedValue::Text(other.to_string())),
    }
}

fn parse_advanced_operator(s: &str) -> Result<AdvancedOperator, OpError> {
    match s {
        "lessThan" | "LessThan" => Ok(AdvancedOperator::LessThan),
        "lessThanOrEqual" | "LessThanOrEqual" => Ok(AdvancedOperator::LessThanOrEqual),
        "greaterThan" | "GreaterThan" => Ok(AdvancedOperator::GreaterThan),
        "greaterThanOrEqual" | "GreaterThanOrEqual" => Ok(AdvancedOperator::GreaterThanOrEqual),
        "contains" | "Contains" => Ok(AdvancedOperator::Contains),
        "doesNotContain" | "DoesNotContain" => Ok(AdvancedOperator::DoesNotContain),
        "startsWith" | "StartsWith" => Ok(AdvancedOperator::StartsWith),
        "doesNotStartWith" | "DoesNotStartWith" => Ok(AdvancedOperator::DoesNotStartWith),
        "is" | "Is" => Ok(AdvancedOperator::Is),
        "isNot" | "IsNot" => Ok(AdvancedOperator::IsNot),
        "isBlank" | "IsBlank" => Ok(AdvancedOperator::IsBlank),
        "isNotBlank" | "IsNotBlank" => Ok(AdvancedOperator::IsNotBlank),
        "isEmptyString" | "IsEmptyString" => Ok(AdvancedOperator::IsEmptyString),
        "isNotEmptyString" | "IsNotEmptyString" => Ok(AdvancedOperator::IsNotEmptyString),
        _ => Err(OpError::invalid_params(format!(
            "unknown advanced filter operator: {s}"
        ))),
    }
}

fn parse_qualifier(s: &str) -> Result<Qualifier, OpError> {
    match s {
        "last" | "Last" | "previous" | "Previous" => Ok(Qualifier::Last),
        "this" | "This" | "current" | "Current" => Ok(Qualifier::Current),
        "next" | "Next" => Ok(Qualifier::Next),
        _ => Err(OpError::invalid_params(format!(
            "unknown relative qualifier: {s}"
        ))),
    }
}

fn parse_unit(s: &str) -> Result<Unit, OpError> {
    match s {
        "minute" | "Minute" | "minutes" | "Minutes" => Ok(Unit::Minute),
        "hour" | "Hour" | "hours" | "Hours" => Ok(Unit::Hour),
        "day" | "Day" | "days" | "Days" => Ok(Unit::Day),
        "week" | "Week" | "weeks" | "Weeks" => Ok(Unit::Week),
        "calendarWeek" | "CalendarWeek" => Ok(Unit::CalendarWeek),
        "month" | "Month" | "months" | "Months" => Ok(Unit::Month),
        "calendarMonth" | "CalendarMonth" => Ok(Unit::CalendarMonth),
        "year" | "Year" | "years" | "Years" => Ok(Unit::Year),
        "calendarYear" | "CalendarYear" => Ok(Unit::CalendarYear),
        _ => Err(OpError::invalid_params(format!(
            "unknown relative unit: {s}"
        ))),
    }
}

fn parse_anchor(val: Option<&Value>) -> RelativeAnchor {
    let Some(v) = val else {
        return RelativeAnchor::Today;
    };
    if let Some(s) = v.as_str() {
        return match s {
            "today" | "Today" | "now" | "Now" => RelativeAnchor::Today,
            "firstDate" | "FirstDate" => RelativeAnchor::FirstDate,
            "lastDate" | "LastDate" => RelativeAnchor::LastDate,
            other => RelativeAnchor::Fixed(other.to_owned()),
        };
    }
    if let Some(obj) = v.as_object() {
        let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("today");
        return match kind {
            "firstDate" | "FirstDate" => RelativeAnchor::FirstDate,
            "lastDate" | "LastDate" => RelativeAnchor::LastDate,
            "fixed" | "Fixed" => obj
                .get("value")
                .and_then(Value::as_str)
                .map_or(RelativeAnchor::Today, |s| {
                    RelativeAnchor::Fixed(s.to_owned())
                }),
            _ => RelativeAnchor::Today,
        };
    }
    RelativeAnchor::Today
}

fn build_filter_payload(
    kind: &FilterKind,
    field: Option<&FieldExpr>,
    config: Option<&Value>,
    is_date_column: bool,
) -> Result<(Option<Condition>, Value), OpError> {
    let Some(cfg) = config.filter(|v| !v.is_null()) else {
        return Ok((None, Value::Null));
    };

    match kind {
        FilterKind::Categorical => {
            let f = field
                .ok_or_else(|| OpError::invalid_params("categorical filter requires a field"))?;
            let values: Vec<Literal> = cfg
                .get("values")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().map(json_to_literal).collect())
                .unwrap_or_default();
            let inverted = cfg
                .get("inverted")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if values.is_empty() && !inverted {
                return Ok((None, Value::Null));
            }
            let cond = build_categorical_condition(f, &values, inverted);
            Ok((Some(cond), Value::Null))
        }
        FilterKind::Advanced => {
            let f =
                field.ok_or_else(|| OpError::invalid_params("advanced filter requires a field"))?;
            let logical = match cfg.get("logical").and_then(Value::as_str).unwrap_or("and") {
                "or" | "Or" => LogicalOperator::Or,
                _ => LogicalOperator::And,
            };
            let is_date = cfg
                .get("isDateNonParam")
                .and_then(Value::as_bool)
                .unwrap_or(is_date_column);
            let mut clauses = Vec::new();
            for item in cfg
                .get("clauses")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let op_str = item
                    .get("operator")
                    .and_then(Value::as_str)
                    .ok_or_else(|| OpError::invalid_params("advanced clause missing operator"))?;
                let operator = parse_advanced_operator(op_str)?;
                let value = item
                    .get("value")
                    .and_then(|v| parse_advanced_value(v, is_date));
                clauses.push(AdvancedClause { operator, value });
            }
            let cond = build_advanced_condition(f, &clauses, logical, is_date);
            Ok((cond, Value::Null))
        }
        FilterKind::TopN | FilterKind::VisualTopN => {
            let f =
                field.ok_or_else(|| OpError::invalid_params("Top N filter requires a field"))?;
            let is_top = cfg.get("isTop").and_then(Value::as_bool).unwrap_or(true);
            let item_count = cfg
                .get("itemCount")
                .and_then(Value::as_i64)
                .ok_or_else(|| OpError::invalid_params("Top N filter requires itemCount"))?;
            if item_count <= 0 {
                return Err(OpError::invalid_params("Top N itemCount must be > 0"));
            }
            let order_by_table = cfg
                .get("orderByTable")
                .and_then(Value::as_str)
                .ok_or_else(|| OpError::invalid_params("Top N filter requires orderByTable"))?;
            let order_by_field = cfg
                .get("orderByField")
                .and_then(Value::as_str)
                .ok_or_else(|| OpError::invalid_params("Top N filter requires orderByField"))?;
            let order_kind = match cfg.get("orderByKind").and_then(Value::as_str) {
                Some("column") => FilterFieldKindParam::Column,
                _ => FilterFieldKindParam::Measure,
            };
            let order_expr = make_field_expr(order_by_table, order_by_field, order_kind);
            let def = build_top_n_filter_def(f, is_top, item_count, &order_expr);
            let def_val = serde_json::to_value(def)
                .map_err(|e| OpError::internal(format!("serialize Top N filter: {e}")))?;
            Ok((None, json!({ "filter": def_val })))
        }
        FilterKind::RelativeDate | FilterKind::RelativeTime => {
            let f =
                field.ok_or_else(|| OpError::invalid_params("relative filter requires a field"))?;
            let q_str = cfg
                .get("qualifier")
                .and_then(Value::as_str)
                .unwrap_or("last");
            let qualifier = parse_qualifier(q_str)?;
            let count = cfg.get("count").and_then(Value::as_i64).unwrap_or(1);
            let u_str = cfg.get("unit").and_then(Value::as_str).unwrap_or(
                if *kind == FilterKind::RelativeTime {
                    "hour"
                } else {
                    "day"
                },
            );
            let unit = parse_unit(u_str)?;
            let include_today = cfg
                .get("includeToday")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let anchor = parse_anchor(cfg.get("anchor"));
            let offset_amount = cfg.get("offsetAmount").and_then(Value::as_i64).unwrap_or(0);
            let def = build_relative_filter_def(
                f,
                qualifier,
                count,
                unit,
                include_today,
                &anchor,
                offset_amount,
            )
            .map_err(OpError::invalid_params)?;
            let def_val = serde_json::to_value(def)
                .map_err(|e| OpError::internal(format!("serialize relative filter: {e}")))?;
            Ok((None, json!({ "filter": def_val })))
        }
        FilterKind::Tuple => {
            let fields_arr = cfg
                .get("fields")
                .and_then(Value::as_array)
                .ok_or_else(|| OpError::invalid_params("tuple filter requires fields array"))?;
            let mut exprs = Vec::with_capacity(fields_arr.len());
            for item in fields_arr {
                let t = item
                    .get("table")
                    .and_then(Value::as_str)
                    .ok_or_else(|| OpError::invalid_params("tuple field missing table"))?;
                let c = item
                    .get("field")
                    .and_then(Value::as_str)
                    .ok_or_else(|| OpError::invalid_params("tuple field missing field"))?;
                exprs.push(FieldExpr::column(t, c));
            }
            let rows_arr = cfg
                .get("rows")
                .and_then(Value::as_array)
                .ok_or_else(|| OpError::invalid_params("tuple filter requires rows array"))?;
            let rows: Vec<Vec<Literal>> = rows_arr
                .iter()
                .filter_map(Value::as_array)
                .map(|r| r.iter().map(json_to_literal).collect())
                .collect();
            if rows.is_empty() {
                return Ok((None, Value::Null));
            }
            let cond = build_tuple_condition(exprs, rows);
            Ok((Some(cond), Value::Null))
        }
        _ => Ok((None, Value::Null)),
    }
}

fn is_date_field(session: &pbi_session::Session, field: Option<&FieldExpr>) -> bool {
    let Some(f) = field else {
        return false;
    };
    let (Some(table), Some(col)) = (f.entity(), f.property()) else {
        return false;
    };
    let snap = session.revision_snapshot();
    snap.model
        .table(table)
        .and_then(|t| t.column(col))
        .is_some_and(|c| c.data_type == pbi_model::DataType::DateTime)
}

fn invalidate_filter_scope(
    entry: &crate::workspace::DocEntry,
    report_index: usize,
    page_index: Option<usize>,
) {
    entry.canvas.clear_active_bookmark(report_index);
    match page_index {
        Some(pi) => entry.canvas.invalidate_page_render((report_index, pi)),
        None => entry.canvas.invalidate_report_render(report_index),
    }
}

// ---------------------------------------------------------------------------
// report.filter.create
// ---------------------------------------------------------------------------

/// `report.filter.create`.
#[derive(Debug)]
pub struct ReportFilterCreate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterCreateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub scope: FilterScopeParam,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub table: String,
    pub field: String,
    #[serde(default)]
    pub field_kind: FilterFieldKindParam,
    pub filter_type: FilterTypeParam,
    #[serde(default)]
    pub config: Option<Value>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub is_hidden: bool,
    #[serde(default)]
    pub require_single_selection: bool,
    #[serde(default)]
    pub is_inverted_selection_mode: bool,
    #[serde(default)]
    pub how_created: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FilterCreateOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub filter_name: String,
}

impl Command for ReportFilterCreate {
    type Params = FilterCreateParams;
    type Output = FilterCreateOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.create",
            title: "Create Filter",
            summary: "Adds a new filter card on a report, page, or visual.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add a page categorical filter",
                r#"{"docId": "d1", "scope": "page", "page": "1", "table": "Store", "field": "Region", "filterType": "categorical", "config": {"values": ["East"]}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let target = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let field_expr = make_field_expr(&params.table, &params.field, params.field_kind);
        let kind: FilterKind = params.filter_type.into();
        let date_col = is_date_field(session, Some(&field_expr));
        let (condition, raw) =
            build_filter_payload(&kind, Some(&field_expr), params.config.as_ref(), date_col)?;

        let result = session
            .execute_document_command(CreateFilter {
                target: target.target_id,
                name: None,
                display_name: params.display_name,
                field: Some(field_expr),
                kind,
                condition,
                is_hidden_in_view_mode: params.is_hidden,
                is_locked_in_view_mode: params.is_locked,
                ordinal: None,
                require_single_select: params.require_single_selection,
                is_inverted_selection_mode: params.is_inverted_selection_mode,
                how_created: params.how_created,
                raw,
            })
            .await?;

        let created_id = result.events.first().map(|e| e.id());
        let after = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let filter_name = created_id
            .and_then(|id| after.filters.iter().find(|f| f.id == id))
            .or_else(|| after.filters.last())
            .map(|f| f.name.clone())
            .unwrap_or_default();

        invalidate_filter_scope(&entry, target.report_index, target.page_index);
        Ok(FilterCreateOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            filter_name,
        })
    }
}

// ---------------------------------------------------------------------------
// report.filter.update
// ---------------------------------------------------------------------------

/// `report.filter.update`.
#[derive(Debug)]
pub struct ReportFilterUpdate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterUpdateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub scope: FilterScopeParam,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub filter_name: String,
    #[serde(default)]
    pub filter_type: Option<FilterTypeParam>,
    #[serde(default)]
    pub config: Option<Value>,
    #[serde(default)]
    pub clear_condition: bool,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub is_locked: Option<bool>,
    #[serde(default)]
    pub is_hidden: Option<bool>,
    #[serde(default)]
    pub require_single_selection: Option<bool>,
    #[serde(default)]
    pub is_inverted_selection_mode: Option<bool>,
}

impl Command for ReportFilterUpdate {
    type Params = FilterUpdateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.update",
            title: "Update Filter",
            summary: "Updates an existing filter's type, condition, visibility, lock, or display name.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Lock and rename a filter",
                r#"{"docId": "d1", "scope": "page", "page": "1", "filterName": "f1", "isLocked": true, "displayName": "Region"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let target = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let existing = target
            .filters
            .iter()
            .find(|f| f.name == params.filter_name)
            .ok_or_else(|| {
                OpError::not_found(format!("no filter named '{}'", params.filter_name))
            })?;

        let kind = params
            .filter_type
            .map(FilterKind::from)
            .unwrap_or_else(|| existing.kind.clone());

        let (condition, raw) = if params.clear_condition {
            (None, None)
        } else if let Some(ref cfg) = params.config {
            let date_col = is_date_field(session, existing.field.as_ref());
            let (cond, raw_val) =
                build_filter_payload(&kind, existing.field.as_ref(), Some(cfg), date_col)?;
            let raw_opt = if raw_val.is_null() {
                None
            } else {
                Some(raw_val)
            };
            (Some(cond), raw_opt)
        } else {
            (None, None)
        };

        let result = session
            .execute_document_command(UpdateFilter {
                filter: existing.id,
                kind: params.filter_type.map(FilterKind::from),
                condition,
                clear_condition: params.clear_condition,
                raw,
                display_name: params.display_name,
                is_locked_in_view_mode: params.is_locked,
                is_hidden_in_view_mode: params.is_hidden,
                require_single_select: params.require_single_selection,
                is_inverted_selection_mode: params.is_inverted_selection_mode,
            })
            .await?;

        invalidate_filter_scope(&entry, target.report_index, target.page_index);
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.filter.delete
// ---------------------------------------------------------------------------

/// `report.filter.delete`.
#[derive(Debug)]
pub struct ReportFilterDelete;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterDeleteParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub scope: FilterScopeParam,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub filter_name: String,
}

impl Command for ReportFilterDelete {
    type Params = FilterDeleteParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.delete",
            title: "Delete Filter",
            summary: "Removes a filter card from a report, page, or visual.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Delete a page filter",
                r#"{"docId": "d1", "scope": "page", "page": "1", "filterName": "f1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let target = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let existing = target
            .filters
            .iter()
            .find(|f| f.name == params.filter_name)
            .ok_or_else(|| {
                OpError::not_found(format!("no filter named '{}'", params.filter_name))
            })?;

        let result = session
            .execute_document_command(DeleteFilter {
                filter: existing.id,
            })
            .await?;

        invalidate_filter_scope(&entry, target.report_index, target.page_index);
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.filter.reorder
// ---------------------------------------------------------------------------

/// `report.filter.reorder`.
#[derive(Debug)]
pub struct ReportFilterReorder;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterReorderParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub scope: FilterScopeParam,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub ordered_names: Vec<String>,
}

impl Command for ReportFilterReorder {
    type Params = FilterReorderParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.reorder",
            title: "Reorder Filters",
            summary: "Reorders filter cards in a scope and switches its sort order to Custom.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Reorder page filters",
                r#"{"docId": "d1", "scope": "page", "page": "1", "orderedNames": ["f2", "f1"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let target = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let result = session
            .execute_document_command(ReorderFilters {
                target: target.target_id,
                ordered_names: params.ordered_names,
            })
            .await?;
        invalidate_filter_scope(&entry, target.report_index, target.page_index);
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.filter.setSortOrder
// ---------------------------------------------------------------------------

/// `report.filter.setSortOrder`.
#[derive(Debug)]
pub struct ReportFilterSetSortOrder;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterSetSortOrderParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub scope: FilterScopeParam,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub sort_order: FilterSortOrderParam,
}

impl Command for ReportFilterSetSortOrder {
    type Params = FilterSetSortOrderParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.setSortOrder",
            title: "Set Filter Sort Order",
            summary: "Sets how filter cards in a scope are sorted (ascending, descending, or custom).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Sort page filters ascending",
                r#"{"docId": "d1", "scope": "page", "page": "1", "sortOrder": "ascending"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let target = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let result = session
            .execute_document_command(SetFilterSortOrder {
                target: target.target_id,
                sort_order: params.sort_order.into(),
            })
            .await?;
        invalidate_filter_scope(&entry, target.report_index, target.page_index);
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.filter.clearAll
// ---------------------------------------------------------------------------

/// `report.filter.clearAll`.
#[derive(Debug)]
pub struct ReportFilterClearAll;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterClearAllParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub scope: FilterScopeParam,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
}

impl Command for ReportFilterClearAll {
    type Params = FilterClearAllParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.clearAll",
            title: "Clear All Filters",
            summary: "Clears all filter conditions in a scope while keeping the filter cards.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Clear all page filters",
                r#"{"docId": "d1", "scope": "page", "page": "1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let target = resolve_filter_target(
            session,
            params.report.as_deref(),
            params.scope,
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;
        let result = session
            .execute_document_command(ClearAllFilters {
                target: target.target_id,
            })
            .await?;
        invalidate_filter_scope(&entry, target.report_index, target.page_index);
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.filter.values
// ---------------------------------------------------------------------------

/// `report.filter.values`.
#[derive(Debug)]
pub struct ReportFilterValues;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterValuesParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub table: String,
    pub column: String,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub offset: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub apply_context_filters: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FilterValueItemOut {
    pub value: Value,
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FilterValuesOut {
    pub values: Vec<FilterValueItemOut>,
    pub total_distinct: usize,
    pub has_more: bool,
}

impl Command for ReportFilterValues {
    type Params = FilterValuesParams;
    type Output = FilterValuesOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.filter.values",
            title: "Filter Distinct Values",
            summary: "Returns paginated distinct values with row counts for a categorical filter card.",
            category: Category::Data,
            examples: &[(
                "List distinct values of Store[Region]",
                r#"{"docId": "d1", "table": "Store", "column": "Region", "limit": 50}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = loaded_doc(ws, &params.doc_id, ctx).await?;
        let session = entry.session();
        let limit = bounded(
            "limit",
            params.limit.unwrap_or(100),
            MAX_FILTER_VALUES_LIMIT,
        )?;
        let offset = params.offset.unwrap_or(0);

        let context_spec = if params.apply_context_filters.unwrap_or(false) {
            let ri = resolve::report_index(session, params.report.as_deref())?;
            let rep = resolve::report_at(session, ri)?;
            let mut spec = filters_from_report(&rep);
            if params.page.is_some() || params.page_id.is_some() {
                let (_pi, p) =
                    resolve_page_in_report(&rep, params.page.as_deref(), params.page_id)?;
                spec.extend(filters_from_page(&p));
                if params.visual.is_some() || params.visual_id.is_some() {
                    let v = resolve_visual_in_page(&p, params.visual.as_deref(), params.visual_id)?;
                    spec.extend(filters_from(&v.filters));
                }
            }
            Some(spec)
        } else {
            None
        };

        let page = session
            .column_distinct_values(
                &params.table,
                &params.column,
                params.search.as_deref(),
                offset,
                limit,
                context_spec.as_ref(),
                ctx.cancel_token().clone(),
            )
            .await?;

        Ok(FilterValuesOut {
            values: page
                .values
                .into_iter()
                .map(|v| FilterValueItemOut {
                    value: v.value,
                    label: v.label,
                    count: v.count,
                })
                .collect(),
            total_distinct: page.total_distinct,
            has_more: page.has_more,
        })
    }
}
