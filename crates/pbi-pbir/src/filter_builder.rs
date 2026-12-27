//! Builders and reverse parsers for PBIR filter definitions (`filterConfiguration 1.3.0`
//! and `semanticQuery 1.4.0`): Categorical, Advanced, Top N, Relative Date/Time, and Tuple.

use indexmap::IndexMap;
use pbi_model::mechanics_spec02::{Qualifier, Unit, duration_max};
use pbi_model::{ComparisonKind, Condition, FieldExpr, Literal, LiteralValue};
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Number, Value, json};

use crate::convert::{condition_to_json_with, field_expr_to_json_with};
use crate::query::{
    EntitySourceJson, FilterDefinitionJson, QueryExpr, QueryFilterJson, QuerySortClauseJson,
    SourceRefExpr,
};

/// `TimeUnit` codes in `semanticQuery 1.4.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemanticTimeUnit {
    Day = 0,
    Week = 1,
    Month = 2,
    Year = 3,
    Decade = 4,
    Second = 5,
    Minute = 6,
    Hour = 7,
}

impl SemanticTimeUnit {
    pub const fn code(self) -> i64 {
        self as i64
    }

    pub const fn from_code(code: i64) -> Option<Self> {
        match code {
            0 => Some(Self::Day),
            1 => Some(Self::Week),
            2 => Some(Self::Month),
            3 => Some(Self::Year),
            4 => Some(Self::Decade),
            5 => Some(Self::Second),
            6 => Some(Self::Minute),
            7 => Some(Self::Hour),
            _ => None,
        }
    }
}

/// Wraps a [`Condition`] into a [`FilterDefinitionJson`] with `Version: 2`, `From`, and `Where`.
pub fn wrap_condition(condition: &Condition) -> FilterDefinitionJson {
    let mut from = Vec::new();
    let mut aliases: IndexMap<String, String> = IndexMap::new();
    let mut alias_for = |entity: &str| source_ref_for(entity, &mut aliases, &mut from);
    let cond_json = condition_to_json_with(condition, &mut alias_for);
    FilterDefinitionJson {
        version: Some(Number::from(2)),
        from: (!from.is_empty()).then_some(from),
        where_: Some(vec![QueryFilterJson {
            condition: Some(cond_json),
            ..QueryFilterJson::default()
        }]),
        ..FilterDefinitionJson::default()
    }
}

fn source_ref_for(
    entity: &str,
    aliases: &mut IndexMap<String, String>,
    from: &mut Vec<EntitySourceJson>,
) -> QueryExpr {
    if let Some(existing) = aliases.get(entity) {
        return QueryExpr {
            source_ref: Some(SourceRefExpr {
                source: Some(existing.clone()),
                ..SourceRefExpr::default()
            }),
            ..QueryExpr::default()
        };
    }
    let alias = format!("t{}", aliases.len());
    aliases.insert(entity.to_owned(), alias.clone());
    from.push(EntitySourceJson {
        name: Some(alias.clone()),
        entity: Some(entity.to_owned()),
        source_type: Some(Number::from(0)),
        ..EntitySourceJson::default()
    });
    QueryExpr {
        source_ref: Some(SourceRefExpr {
            source: Some(alias),
            ..SourceRefExpr::default()
        }),
        ..QueryExpr::default()
    }
}

// ---------------------------------------------------------------------------
// Categorical & Objects
// ---------------------------------------------------------------------------

/// Builds a categorical `In` (or `Not(In)` when `inverted` is true) [`Condition`].
/// Blank values are represented as `Literal::null()`.
pub fn build_categorical_condition(
    field: &FieldExpr,
    values: &[Literal],
    inverted: bool,
) -> Condition {
    let rows = values.iter().cloned().map(|v| vec![v]).collect();
    let inner = Condition::In {
        exprs: vec![field.clone()],
        values: rows,
    };
    if inverted {
        Condition::Not(Box::new(inner))
    } else {
        inner
    }
}

/// Builds a categorical [`FilterDefinitionJson`].
pub fn build_categorical_filter_def(
    field: &FieldExpr,
    values: &[Literal],
    inverted: bool,
) -> FilterDefinitionJson {
    wrap_condition(&build_categorical_condition(field, values, inverted))
}

/// Builds `FilterJson.objects` for `requireSingleSelect` and `isInvertedSelectionMode`,
/// writing each property **only** when `true` (`EX-FLT-013`) and preserving unrelated keys.
pub fn build_filter_objects(
    require_single_select: bool,
    is_inverted_selection_mode: bool,
    existing: Option<&Value>,
) -> Option<Value> {
    let mut root = existing
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let mut general_arr = root
        .get("general")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let idx = general_arr
        .iter()
        .position(|entry| crate::objects::is_default_selector(entry.get("selector")))
        .unwrap_or_else(|| {
            general_arr.push(json!({ "properties": {} }));
            general_arr.len() - 1
        });

    let mut entry_obj = general_arr[idx].as_object().cloned().unwrap_or_default();
    let mut props_obj = entry_obj
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    set_bool_prop(&mut props_obj, "requireSingleSelect", require_single_select);
    set_bool_prop(
        &mut props_obj,
        "isInvertedSelectionMode",
        is_inverted_selection_mode,
    );

    if props_obj.is_empty() {
        general_arr.remove(idx);
    } else {
        entry_obj.insert("properties".to_owned(), Value::Object(props_obj));
        general_arr[idx] = Value::Object(entry_obj);
    }

    if general_arr.is_empty() {
        root.remove("general");
    } else {
        root.insert("general".to_owned(), Value::Array(general_arr));
    }

    (!root.is_empty()).then_some(Value::Object(root))
}

fn set_bool_prop(props: &mut JsonMap<String, Value>, key: &str, enabled: bool) {
    if enabled {
        props.insert(
            key.to_owned(),
            json!({ "expr": { "Literal": { "Value": "true" } } }),
        );
    } else {
        props.remove(key);
    }
}

// ---------------------------------------------------------------------------
// Tuple
// ---------------------------------------------------------------------------

/// Builds a multi-column tuple `In` [`Condition`] (`EX-FLT-013`).
pub fn build_tuple_condition(exprs: Vec<FieldExpr>, rows: Vec<Vec<Literal>>) -> Condition {
    Condition::In {
        exprs,
        values: rows,
    }
}

/// Builds a tuple [`FilterDefinitionJson`].
pub fn build_tuple_filter_def(
    exprs: Vec<FieldExpr>,
    rows: Vec<Vec<Literal>>,
) -> FilterDefinitionJson {
    wrap_condition(&build_tuple_condition(exprs, rows))
}

// ---------------------------------------------------------------------------
// Advanced
// ---------------------------------------------------------------------------

/// The 14 advanced filter operators from `EX-FLT-006..009`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvancedOperator {
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    Contains,
    DoesNotContain,
    StartsWith,
    DoesNotStartWith,
    Is,
    IsNot,
    IsBlank,
    IsNotBlank,
    IsEmptyString,
    IsNotEmptyString,
}

impl AdvancedOperator {
    pub const fn invert(self) -> Option<Self> {
        match self {
            Self::Contains => Some(Self::DoesNotContain),
            Self::DoesNotContain => Some(Self::Contains),
            Self::StartsWith => Some(Self::DoesNotStartWith),
            Self::DoesNotStartWith => Some(Self::StartsWith),
            Self::Is => Some(Self::IsNot),
            Self::IsNot => Some(Self::Is),
            Self::IsBlank => Some(Self::IsNotBlank),
            Self::IsNotBlank => Some(Self::IsBlank),
            Self::IsEmptyString => Some(Self::IsNotEmptyString),
            Self::IsNotEmptyString => Some(Self::IsEmptyString),
            Self::LessThan => Some(Self::GreaterThanOrEqual),
            Self::LessThanOrEqual => Some(Self::GreaterThan),
            Self::GreaterThan => Some(Self::LessThanOrEqual),
            Self::GreaterThanOrEqual => Some(Self::LessThan),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LogicalOperator {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum AdvancedValue {
    Text(String),
    Number(f64),
    Integer(i64),
    Boolean(bool),
    DateTime(String),
}

impl AdvancedValue {
    /// Parses numeric input, dividing by `100.0` when the string ends with `%` (`EX-FLT-007`).
    pub fn parse_numeric(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if let Some(pct) = trimmed.strip_suffix('%') {
            let n: f64 = pct.trim().parse().ok()?;
            return n.is_finite().then_some(Self::Number(n / 100.0));
        }
        if let Ok(i) = trimmed.parse::<i64>() {
            return Some(Self::Integer(i));
        }
        let f: f64 = trimmed.parse().ok()?;
        f.is_finite().then_some(Self::Number(f))
    }

    fn to_literal(&self) -> Literal {
        match self {
            Self::Text(s) => Literal::text(s),
            Self::Number(n) => Literal::from_value(&LiteralValue::Double(*n)),
            Self::Integer(i) => Literal::integer(*i),
            Self::Boolean(b) => Literal::from_value(&LiteralValue::Boolean(*b)),
            Self::DateTime(dt) => Literal::from_value(&LiteralValue::DateTime(dt.clone())),
        }
    }

    fn to_expr(&self, is_date_non_param: bool) -> FieldExpr {
        match self {
            Self::DateTime(dt) if is_date_non_param => FieldExpr::Unknown(json!({
                "DateSpan": {
                    "Expression": {
                        "Literal": {
                            "Value": Literal::from_value(&LiteralValue::DateTime(dt.clone())).raw
                        }
                    },
                    "TimeUnit": SemanticTimeUnit::Second.code()
                }
            })),
            _ => FieldExpr::Literal(self.to_literal()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedClause {
    pub operator: AdvancedOperator,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<AdvancedValue>,
}

/// Builds an Advanced [`Condition`] from up to 2 clauses (`EX-FLT-007`), collapsing
/// multiple `Is` joined by `Or` into `In`, and multiple `IsNot` joined by `And` into `Not(In)`.
pub fn build_advanced_condition(
    field: &FieldExpr,
    clauses: &[AdvancedClause],
    logical: LogicalOperator,
    is_date_non_param: bool,
) -> Option<Condition> {
    let active: Vec<&AdvancedClause> = clauses.iter().take(2).collect();
    if active.is_empty() {
        return None;
    }
    if active.len() == 2 {
        if logical == LogicalOperator::Or
            && active.iter().all(|c| c.operator == AdvancedOperator::Is)
            && !is_date_non_param
        {
            let vals: Option<Vec<Vec<Literal>>> = active
                .iter()
                .map(|c| c.value.as_ref().map(|v| vec![v.to_literal()]))
                .collect();
            if let Some(values) = vals {
                return Some(Condition::In {
                    exprs: vec![field.clone()],
                    values,
                });
            }
        }
        if logical == LogicalOperator::And
            && active.iter().all(|c| c.operator == AdvancedOperator::IsNot)
            && !is_date_non_param
        {
            let vals: Option<Vec<Vec<Literal>>> = active
                .iter()
                .map(|c| c.value.as_ref().map(|v| vec![v.to_literal()]))
                .collect();
            if let Some(values) = vals {
                return Some(Condition::Not(Box::new(Condition::In {
                    exprs: vec![field.clone()],
                    values,
                })));
            }
        }
    }

    let mut built = Vec::with_capacity(active.len());
    for clause in active {
        built.push(build_single_advanced_clause(
            field,
            clause,
            is_date_non_param,
        )?);
    }
    match built.len() {
        1 => built.into_iter().next(),
        2 => {
            let mut it = built.into_iter();
            let a = it.next()?;
            let b = it.next()?;
            Some(match logical {
                LogicalOperator::And => Condition::And(Box::new(a), Box::new(b)),
                LogicalOperator::Or => Condition::Or(Box::new(a), Box::new(b)),
            })
        }
        _ => None,
    }
}

fn build_single_advanced_clause(
    field: &FieldExpr,
    clause: &AdvancedClause,
    is_date_non_param: bool,
) -> Option<Condition> {
    let cmp = |kind: ComparisonKind, right: FieldExpr| Condition::Comparison {
        kind,
        left: field.clone(),
        right,
    };
    match clause.operator {
        AdvancedOperator::IsBlank => Some(cmp(
            ComparisonKind::Equal,
            FieldExpr::Literal(Literal::null()),
        )),
        AdvancedOperator::IsNotBlank => Some(Condition::Not(Box::new(cmp(
            ComparisonKind::Equal,
            FieldExpr::Literal(Literal::null()),
        )))),
        AdvancedOperator::IsEmptyString => Some(cmp(
            ComparisonKind::Equal,
            FieldExpr::Literal(Literal::text("")),
        )),
        AdvancedOperator::IsNotEmptyString => Some(Condition::Not(Box::new(cmp(
            ComparisonKind::Equal,
            FieldExpr::Literal(Literal::text("")),
        )))),
        AdvancedOperator::Is => Some(cmp(
            ComparisonKind::Equal,
            clause.value.as_ref()?.to_expr(is_date_non_param),
        )),
        AdvancedOperator::IsNot => Some(Condition::Not(Box::new(cmp(
            ComparisonKind::Equal,
            clause.value.as_ref()?.to_expr(is_date_non_param),
        )))),
        AdvancedOperator::LessThan => Some(cmp(
            ComparisonKind::LessThan,
            clause.value.as_ref()?.to_expr(is_date_non_param),
        )),
        AdvancedOperator::LessThanOrEqual => Some(cmp(
            ComparisonKind::LessThanOrEqual,
            clause.value.as_ref()?.to_expr(is_date_non_param),
        )),
        AdvancedOperator::GreaterThan => Some(cmp(
            ComparisonKind::GreaterThan,
            clause.value.as_ref()?.to_expr(is_date_non_param),
        )),
        AdvancedOperator::GreaterThanOrEqual => Some(cmp(
            ComparisonKind::GreaterThanOrEqual,
            clause.value.as_ref()?.to_expr(is_date_non_param),
        )),
        AdvancedOperator::Contains => Some(Condition::Contains {
            left: field.clone(),
            right: clause.value.as_ref()?.to_expr(false),
        }),
        AdvancedOperator::DoesNotContain => Some(Condition::Not(Box::new(Condition::Contains {
            left: field.clone(),
            right: clause.value.as_ref()?.to_expr(false),
        }))),
        AdvancedOperator::StartsWith => Some(Condition::StartsWith {
            left: field.clone(),
            right: clause.value.as_ref()?.to_expr(false),
        }),
        AdvancedOperator::DoesNotStartWith => {
            Some(Condition::Not(Box::new(Condition::StartsWith {
                left: field.clone(),
                right: clause.value.as_ref()?.to_expr(false),
            })))
        }
    }
}

/// Parses an Advanced [`Condition`] back into clauses + logical operator (`EX-FLT-008`).
/// Returns `None` if the condition shape is not representable in the Advanced card.
pub fn parse_advanced_condition(
    cond: &Condition,
) -> Option<(Vec<AdvancedClause>, LogicalOperator)> {
    match cond {
        Condition::And(a, b) => {
            let ca = parse_single_advanced(a)?;
            let cb = parse_single_advanced(b)?;
            Some((vec![ca, cb], LogicalOperator::And))
        }
        Condition::Or(a, b) => {
            let ca = parse_single_advanced(a)?;
            let cb = parse_single_advanced(b)?;
            Some((vec![ca, cb], LogicalOperator::Or))
        }
        Condition::Between { lower, upper, .. } => {
            let lo = parse_advanced_value(lower)?;
            let hi = parse_advanced_value(upper)?;
            Some((
                vec![
                    AdvancedClause {
                        operator: AdvancedOperator::GreaterThanOrEqual,
                        value: Some(lo),
                    },
                    AdvancedClause {
                        operator: AdvancedOperator::LessThanOrEqual,
                        value: Some(hi),
                    },
                ],
                LogicalOperator::And,
            ))
        }
        Condition::In { exprs, values } if exprs.len() == 1 && values.len() <= 2 => {
            let clauses = values
                .iter()
                .map(|row| {
                    let lit = row.first()?;
                    let val = literal_to_advanced_value(lit)?;
                    Some(AdvancedClause {
                        operator: AdvancedOperator::Is,
                        value: Some(val),
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some((clauses, LogicalOperator::Or))
        }
        Condition::Not(inner) => {
            if let Condition::In { exprs, values } = inner.as_ref()
                && exprs.len() == 1
                && values.len() <= 2
            {
                let clauses = values
                    .iter()
                    .map(|row| {
                        let lit = row.first()?;
                        let val = literal_to_advanced_value(lit)?;
                        Some(AdvancedClause {
                            operator: AdvancedOperator::IsNot,
                            value: Some(val),
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                return Some((clauses, LogicalOperator::And));
            }
            let c = parse_single_advanced(cond)?;
            Some((vec![c], LogicalOperator::And))
        }
        _ => {
            let c = parse_single_advanced(cond)?;
            Some((vec![c], LogicalOperator::And))
        }
    }
}

fn parse_single_advanced(cond: &Condition) -> Option<AdvancedClause> {
    match cond {
        Condition::Not(inner) => {
            let mut c = parse_single_advanced(inner)?;
            c.operator = c.operator.invert()?;
            Some(c)
        }
        Condition::Comparison { kind, right, .. } => {
            if let FieldExpr::Literal(lit) = right
                && let Ok(val) = lit.value()
            {
                match (&val, kind) {
                    (LiteralValue::Null, ComparisonKind::Equal) => {
                        return Some(AdvancedClause {
                            operator: AdvancedOperator::IsBlank,
                            value: None,
                        });
                    }
                    (LiteralValue::Text(s), ComparisonKind::Equal) if s.is_empty() => {
                        return Some(AdvancedClause {
                            operator: AdvancedOperator::IsEmptyString,
                            value: None,
                        });
                    }
                    _ => {}
                }
            }
            let val = parse_advanced_value(right)?;
            let operator = match kind {
                ComparisonKind::Equal => AdvancedOperator::Is,
                ComparisonKind::LessThan => AdvancedOperator::LessThan,
                ComparisonKind::LessThanOrEqual => AdvancedOperator::LessThanOrEqual,
                ComparisonKind::GreaterThan => AdvancedOperator::GreaterThan,
                ComparisonKind::GreaterThanOrEqual => AdvancedOperator::GreaterThanOrEqual,
            };
            Some(AdvancedClause {
                operator,
                value: Some(val),
            })
        }
        Condition::Contains { right, .. } => Some(AdvancedClause {
            operator: AdvancedOperator::Contains,
            value: Some(parse_advanced_value(right)?),
        }),
        Condition::StartsWith { right, .. } => Some(AdvancedClause {
            operator: AdvancedOperator::StartsWith,
            value: Some(parse_advanced_value(right)?),
        }),
        _ => None,
    }
}

fn parse_advanced_value(expr: &FieldExpr) -> Option<AdvancedValue> {
    match expr {
        FieldExpr::Literal(lit) => literal_to_advanced_value(lit),
        FieldExpr::Unknown(v) => {
            let ds = v.get("DateSpan")?;
            let unit = ds.get("TimeUnit")?.as_i64()?;
            if unit != SemanticTimeUnit::Second.code() && unit != SemanticTimeUnit::Day.code() {
                return None;
            }
            let raw = ds
                .get("Expression")?
                .get("Literal")?
                .get("Value")?
                .as_str()?;
            literal_to_advanced_value(&Literal::new(raw))
        }
        _ => None,
    }
}

fn literal_to_advanced_value(lit: &Literal) -> Option<AdvancedValue> {
    match lit.value().ok()? {
        LiteralValue::Text(s) => Some(AdvancedValue::Text(s)),
        LiteralValue::Integer(i) => Some(AdvancedValue::Integer(i)),
        LiteralValue::Double(d) | LiteralValue::Decimal(d) => Some(AdvancedValue::Number(d)),
        LiteralValue::Boolean(b) => Some(AdvancedValue::Boolean(b)),
        LiteralValue::DateTime(dt) => Some(AdvancedValue::DateTime(dt)),
        LiteralValue::Null => None,
    }
}

// ---------------------------------------------------------------------------
// Top N
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopNParams {
    pub is_top: bool,
    pub item_count: i64,
    pub order_by_field: FieldExpr,
}

/// Builds a Top N [`FilterDefinitionJson`] with a `subquery` `From` source (`EX-FLT-005`).
pub fn build_top_n_filter_def(
    field: &FieldExpr,
    is_top: bool,
    item_count: i64,
    order_by_field: &FieldExpr,
) -> FilterDefinitionJson {
    let mut sub_from = Vec::new();
    let mut sub_aliases: IndexMap<String, String> = IndexMap::new();
    let mut sub_alias_for = |entity: &str| source_ref_for(entity, &mut sub_aliases, &mut sub_from);

    let mut select_expr = field_expr_to_json_with(field, &mut sub_alias_for);
    select_expr.name = Some("field".to_owned());
    let order_expr = field_expr_to_json_with(order_by_field, &mut sub_alias_for);

    let sub_query = json!({
        "Version": 2,
        "From": sub_from,
        "Select": [select_expr],
        "OrderBy": [{
            "Direction": if is_top { 2 } else { 1 },
            "Expression": order_expr
        }],
        "Top": item_count
    });

    let mut outer_from = vec![EntitySourceJson {
        name: Some("subquery".to_owned()),
        expression: Some(QueryExpr {
            extra: {
                let mut m = JsonMap::new();
                m.insert("Subquery".to_owned(), json!({ "Query": sub_query }));
                m
            },
            ..QueryExpr::default()
        }),
        source_type: Some(Number::from(2)),
        ..EntitySourceJson::default()
    }];
    let mut outer_aliases: IndexMap<String, String> = IndexMap::new();
    let mut outer_alias_for =
        |entity: &str| source_ref_for(entity, &mut outer_aliases, &mut outer_from);
    let outer_field_expr = field_expr_to_json_with(field, &mut outer_alias_for);

    let in_cond = QueryExpr {
        in_: Some(crate::query::InExpr {
            expressions: Some(vec![outer_field_expr]),
            table: Some(Box::new(QueryExpr {
                source_ref: Some(SourceRefExpr {
                    source: Some("subquery".to_owned()),
                    ..SourceRefExpr::default()
                }),
                ..QueryExpr::default()
            })),
            ..crate::query::InExpr::default()
        }),
        ..QueryExpr::default()
    };

    FilterDefinitionJson {
        version: Some(Number::from(2)),
        from: Some(outer_from),
        where_: Some(vec![QueryFilterJson {
            condition: Some(in_cond),
            ..QueryFilterJson::default()
        }]),
        ..FilterDefinitionJson::default()
    }
}

/// Extracts [`TopNParams`] from a Top N [`FilterDefinitionJson`] (`EX-FLT-005`).
pub fn parse_top_n_filter_def(def: &FilterDefinitionJson) -> Option<TopNParams> {
    let sub_src = def
        .from
        .as_ref()?
        .iter()
        .find(|s| s.name.as_deref() == Some("subquery"))?;
    let sub_expr = sub_src.expression.as_ref()?;
    let query_val = sub_expr.extra.get("Subquery")?.get("Query")?;
    let sub_def: FilterDefinitionJson = serde_json::from_value(query_val.clone()).ok()?;
    let item_count = sub_def.top.as_ref().and_then(crate::json::num_i64)?;
    let sort_clause: &QuerySortClauseJson = sub_def.order_by.as_ref()?.first()?;
    let dir = sort_clause
        .direction
        .as_ref()
        .and_then(crate::json::num_i64)?;
    let is_top = dir == 2;
    let aliases = sub_def.aliases();
    let expr_json = sort_clause.expression.as_ref()?;
    let order_by_field = query_expr_to_field(expr_json, &aliases)?;
    Some(TopNParams {
        is_top,
        item_count,
        order_by_field,
    })
}

fn query_expr_to_field(
    expr: &QueryExpr,
    aliases: &crate::query::SourceAliases,
) -> Option<FieldExpr> {
    use crate::query::ExprKind;
    match expr.kind() {
        ExprKind::Column(p) => {
            let entity = resolve_entity(p.expression.as_deref()?, aliases)?;
            Some(FieldExpr::column(entity, p.property.as_deref()?))
        }
        ExprKind::Measure(p) => {
            let entity = resolve_entity(p.expression.as_deref()?, aliases)?;
            Some(FieldExpr::measure(entity, p.property.as_deref()?))
        }
        ExprKind::Aggregation(a) => {
            let inner = query_expr_to_field(a.expression.as_deref()?, aliases)?;
            let code = a.function.as_ref().and_then(crate::json::num_i64)?;
            Some(FieldExpr::aggregation(
                inner,
                pbi_model::AggregationFunction::from_code(code),
            ))
        }
        _ => None,
    }
}

fn resolve_entity(expr: &QueryExpr, aliases: &crate::query::SourceAliases) -> Option<String> {
    let sr = expr.source_ref.as_ref()?;
    if let Some(entity) = &sr.entity {
        return Some(entity.clone());
    }
    let src = sr.source.as_deref()?;
    aliases.get(src).map(str::to_owned)
}

// ---------------------------------------------------------------------------
// Relative Date / Relative Time (EX-FLT-010, EX-FLT-011, EX-FLT-012)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum RelativeAnchor {
    Today,
    FirstDate,
    LastDate,
    Fixed(String),
}

const fn map_unit(unit: Unit) -> (SemanticTimeUnit, bool) {
    match unit {
        Unit::Minute => (SemanticTimeUnit::Minute, false),
        Unit::Hour => (SemanticTimeUnit::Hour, false),
        Unit::Day => (SemanticTimeUnit::Day, false),
        Unit::Week => (SemanticTimeUnit::Week, false),
        Unit::CalendarWeek => (SemanticTimeUnit::Week, true),
        Unit::Month => (SemanticTimeUnit::Month, false),
        Unit::CalendarMonth => (SemanticTimeUnit::Month, true),
        Unit::Year => (SemanticTimeUnit::Year, false),
        Unit::CalendarYear => (SemanticTimeUnit::Year, true),
    }
}

fn date_add(expr: Value, amount: i64, unit: SemanticTimeUnit) -> Value {
    json!({ "DateAdd": { "Expression": expr, "Amount": amount, "TimeUnit": unit.code() } })
}

fn date_span(expr: Value, unit: SemanticTimeUnit) -> Value {
    json!({ "DateSpan": { "Expression": expr, "TimeUnit": unit.code() } })
}

fn anchor_expr(
    anchor: &RelativeAnchor,
    field_json: &Value,
    unit: SemanticTimeUnit,
    offset_amount: i64,
) -> Value {
    let base = match anchor {
        RelativeAnchor::Today => json!({ "Now": {} }),
        RelativeAnchor::FirstDate => json!({
            "ScopedEval": {
                "Expression": { "Aggregation": { "Expression": field_json, "Function": 3 } },
                "Scope": []
            }
        }),
        RelativeAnchor::LastDate => json!({
            "ScopedEval": {
                "Expression": { "Aggregation": { "Expression": field_json, "Function": 4 } },
                "Scope": []
            }
        }),
        RelativeAnchor::Fixed(dt) => {
            let lit = Literal::from_value(&LiteralValue::DateTime(dt.clone())).raw;
            json!({ "Literal": { "Value": lit } })
        }
    };
    if offset_amount != 0 {
        date_add(base, offset_amount, unit)
    } else {
        base
    }
}

/// Builds a Relative Date / Relative Time [`FilterDefinitionJson`] following `EX-FLT-011`.
pub fn build_relative_filter_def(
    field: &FieldExpr,
    qualifier: Qualifier,
    count: i64,
    unit: Unit,
    include_today: bool,
    anchor: &RelativeAnchor,
    offset_amount: i64,
) -> Result<FilterDefinitionJson, String> {
    let max_dur = i64::from(duration_max(qualifier, unit));
    if count < 1 || count > max_dur {
        return Err(format!(
            "relative count {count} out of range 1..={max_dur} for {qualifier:?} {unit:?}"
        ));
    }

    let mut from = Vec::new();
    let mut aliases: IndexMap<String, String> = IndexMap::new();
    let mut alias_for = |entity: &str| source_ref_for(entity, &mut aliases, &mut from);
    let field_query_expr = field_expr_to_json_with(field, &mut alias_for);
    let field_json =
        serde_json::to_value(&field_query_expr).map_err(|e| format!("serialize field: {e}"))?;

    let (sem_unit, is_calendar) = map_unit(unit);
    let a = anchor_expr(anchor, &field_json, sem_unit, offset_amount);

    let condition_val = match qualifier {
        Qualifier::Current => json!({
            "Comparison": {
                "ComparisonKind": ComparisonKind::Equal.code(),
                "Left": field_json,
                "Right": date_span(a, sem_unit)
            }
        }),
        Qualifier::Last | Qualifier::Next => {
            let is_last = qualifier == Qualifier::Last;
            if is_calendar {
                let (lo, hi) = if is_last {
                    (
                        date_span(date_add(a.clone(), -count, sem_unit), sem_unit),
                        date_span(date_add(a, -1, sem_unit), sem_unit),
                    )
                } else {
                    (
                        date_span(date_add(a.clone(), 1, sem_unit), sem_unit),
                        date_span(date_add(a, count, sem_unit), sem_unit),
                    )
                };
                json!({
                    "Between": {
                        "Expression": field_json,
                        "LowerBound": lo,
                        "UpperBound": hi
                    }
                })
            } else if matches!(sem_unit, SemanticTimeUnit::Minute | SemanticTimeUnit::Hour) {
                let (lo, hi) = if is_last {
                    (date_add(a.clone(), -count, sem_unit), a)
                } else {
                    (a.clone(), date_add(a, count, sem_unit))
                };
                json!({
                    "Between": {
                        "Expression": field_json,
                        "LowerBound": lo,
                        "UpperBound": hi
                    }
                })
            } else if is_last {
                let end = if include_today {
                    a
                } else {
                    date_add(a, -1, SemanticTimeUnit::Day)
                };
                let start = date_add(
                    date_add(end.clone(), 1, SemanticTimeUnit::Day),
                    -count,
                    sem_unit,
                );
                json!({
                    "Between": {
                        "Expression": field_json,
                        "LowerBound": date_span(start, SemanticTimeUnit::Day),
                        "UpperBound": date_span(end, SemanticTimeUnit::Day)
                    }
                })
            } else {
                let start = if include_today {
                    a
                } else {
                    date_add(a, 1, SemanticTimeUnit::Day)
                };
                let end = date_add(
                    date_add(start.clone(), -1, SemanticTimeUnit::Day),
                    count,
                    sem_unit,
                );
                json!({
                    "Between": {
                        "Expression": field_json,
                        "LowerBound": date_span(start, SemanticTimeUnit::Day),
                        "UpperBound": date_span(end, SemanticTimeUnit::Day)
                    }
                })
            }
        }
    };

    let condition: QueryExpr =
        serde_json::from_value(condition_val).map_err(|e| format!("relative condition: {e}"))?;
    Ok(FilterDefinitionJson {
        version: Some(Number::from(2)),
        from: (!from.is_empty()).then_some(from),
        where_: Some(vec![QueryFilterJson {
            condition: Some(condition),
            ..QueryFilterJson::default()
        }]),
        ..FilterDefinitionJson::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorical_and_objects_respect_inverted_and_single_select() {
        let field = FieldExpr::column("Products", "Category");
        let def =
            build_categorical_filter_def(&field, &[Literal::text("Bikes"), Literal::null()], true);
        let where_clause = def.where_.as_ref().unwrap();
        assert_eq!(where_clause.len(), 1);
        assert!(where_clause[0].condition.as_ref().unwrap().not.is_some());

        let obj_none = build_filter_objects(false, false, None);
        assert!(obj_none.is_none());

        let obj_both = build_filter_objects(true, true, None).unwrap();
        assert_eq!(
            crate::objects::bool_property(&obj_both, "general", "requireSingleSelect"),
            Some(true)
        );
        assert_eq!(
            crate::objects::bool_property(&obj_both, "general", "isInvertedSelectionMode"),
            Some(true)
        );

        // Clearing both removes them cleanly.
        let cleared = build_filter_objects(false, false, Some(&obj_both));
        assert!(cleared.is_none());
    }

    #[test]
    fn advanced_percent_date_collapse_and_roundtrip() {
        assert_eq!(
            AdvancedValue::parse_numeric("25%"),
            Some(AdvancedValue::Number(0.25))
        );
        let field = FieldExpr::column("Sales", "Region");
        let cond = build_advanced_condition(
            &field,
            &[
                AdvancedClause {
                    operator: AdvancedOperator::Is,
                    value: Some(AdvancedValue::Text("West".into())),
                },
                AdvancedClause {
                    operator: AdvancedOperator::Is,
                    value: Some(AdvancedValue::Text("East".into())),
                },
            ],
            LogicalOperator::Or,
            false,
        )
        .unwrap();
        assert!(matches!(cond, Condition::In { .. }));
        let (parsed, logical) = parse_advanced_condition(&cond).unwrap();
        assert_eq!(logical, LogicalOperator::Or);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].operator, AdvancedOperator::Is);

        // DateSpan(Second, datetime)
        let date_field = FieldExpr::column("Orders", "OrderDate");
        let date_cond = build_advanced_condition(
            &date_field,
            &[AdvancedClause {
                operator: AdvancedOperator::GreaterThanOrEqual,
                value: Some(AdvancedValue::DateTime("2026-01-01T00:00:00".into())),
            }],
            LogicalOperator::And,
            true,
        )
        .unwrap();
        let (parsed_date, _) = parse_advanced_condition(&date_cond).unwrap();
        assert_eq!(
            parsed_date[0].operator,
            AdvancedOperator::GreaterThanOrEqual
        );
        assert_eq!(
            parsed_date[0].value,
            Some(AdvancedValue::DateTime("2026-01-01T00:00:00".into()))
        );
    }

    #[test]
    fn top_n_builds_and_parses_subquery() {
        let field = FieldExpr::column("Products", "Name");
        let measure = FieldExpr::measure("Sales", "Total Revenue");
        let def = build_top_n_filter_def(&field, true, 5, &measure);
        let parsed = parse_top_n_filter_def(&def).unwrap();
        assert!(parsed.is_top);
        assert_eq!(parsed.item_count, 5);
        assert_eq!(parsed.order_by_field, measure);
    }

    #[test]
    fn relative_date_validates_duration_max_and_builds_shapes() {
        let field = FieldExpr::column("Calendar", "Date");
        assert!(
            build_relative_filter_def(
                &field,
                Qualifier::Current,
                2,
                Unit::Day,
                true,
                &RelativeAnchor::Today,
                0
            )
            .is_err()
        );

        let def = build_relative_filter_def(
            &field,
            Qualifier::Last,
            7,
            Unit::Day,
            false,
            &RelativeAnchor::Today,
            0,
        )
        .unwrap();
        let cond = &def.where_.as_ref().unwrap()[0].condition.as_ref().unwrap();
        assert!(cond.between.is_some());
    }
}
