//! Wave 5 advanced modeling commands:
//! - `model.relationship.autodetect`
//! - `model.parameter.createNumericRange`, `model.parameter.createFields`
//! - `model.calcGroup.create`, `model.calcGroup.update`
//! - `model.measure.quickTemplates`, `model.measure.createQuick`
//! - `qna.schema.get`, `qna.schema.update`, `qna.schema.importYaml`, `qna.schema.exportYaml`

use std::collections::HashSet;

use pbi_model::names::{NameKind, dax_table_ref, names_eq, table_name_taken, validate_name_text};
use pbi_model::{
    AddVisuals, Annotation, CalculationGroup, CalculationGroupExpression, CalculationItem,
    Cardinality, Column, ColumnKind, ColumnRef, CommandGroup, CreateCalculationGroup,
    CreateMeasure, CreateRelationship, CreateTable, CrossFilter, DataType, FieldExpr, Measure,
    Partition, PartitionMode, PartitionSource, Position, Projection, PropValue, Relationship,
    SetCalculationGroup, SetLinguisticMetadata, SummarizeBy, Table, TableKind, Visual, VisualKind,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit::{DocumentEditOut, table_target};
use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::resolve;
use crate::workspace::Workspace;

// ---------------------------------------------------------------------------
// 1. model.relationship.autodetect
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRelationshipAutodetectParams {
    pub doc_id: String,
    /// When `true` (default), creates the detected non-conflicting relationships.
    #[serde(default = "default_true")]
    pub apply: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DetectedRelationshipOut {
    pub from_table: String,
    pub from_column: String,
    pub to_table: String,
    pub to_column: String,
    pub already_exists: bool,
    pub created: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelRelationshipAutodetectOut {
    pub candidates: Vec<DetectedRelationshipOut>,
    pub created_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<DocumentEditOut>,
}

fn types_compatible(a: &DataType, b: &DataType) -> bool {
    matches!(
        (a, b),
        (DataType::String, DataType::String)
            | (DataType::DateTime, DataType::DateTime)
            | (DataType::Boolean, DataType::Boolean)
            | (
                DataType::Int64 | DataType::Double | DataType::Decimal,
                DataType::Int64 | DataType::Double | DataType::Decimal,
            )
    )
}

fn normalize_key_col(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

/// `model.relationship.autodetect`.
#[derive(Debug)]
pub struct ModelRelationshipAutodetect;

impl Command for ModelRelationshipAutodetect {
    type Params = ModelRelationshipAutodetectParams;
    type Output = ModelRelationshipAutodetectOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.relationship.autodetect",
            title: "Autodetect relationships",
            summary: "Scans model tables for matching key columns and optionally creates non-conflicting relationships.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Detect and create relationships",
                r#"{"docId": "d1", "apply": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let session = entry.session();
        let document = session.document();
        let model = document
            .model
            .as_ref()
            .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;

        let existing_pairs: HashSet<(String, String, String, String)> = model
            .relationships
            .iter()
            .flat_map(|r| {
                let a = (
                    r.from.table.to_ascii_lowercase(),
                    r.from.column.to_ascii_lowercase(),
                    r.to.table.to_ascii_lowercase(),
                    r.to.column.to_ascii_lowercase(),
                );
                let b = (
                    r.to.table.to_ascii_lowercase(),
                    r.to.column.to_ascii_lowercase(),
                    r.from.table.to_ascii_lowercase(),
                    r.from.column.to_ascii_lowercase(),
                );
                [a, b]
            })
            .collect();

        let related_tables: HashSet<(String, String)> = model
            .relationships
            .iter()
            .filter(|r| r.is_active)
            .flat_map(|r| {
                [
                    (
                        r.from.table.to_ascii_lowercase(),
                        r.to.table.to_ascii_lowercase(),
                    ),
                    (
                        r.to.table.to_ascii_lowercase(),
                        r.from.table.to_ascii_lowercase(),
                    ),
                ]
            })
            .collect();

        let tables: Vec<&Table> = model
            .tables
            .iter()
            .filter(|t| t.kind() != TableKind::CalculationGroup)
            .collect();

        let mut candidates = Vec::new();
        let mut group = CommandGroup::new("Autodetect relationships");
        let mut planned_pairs = related_tables;
        let mut created_count = 0usize;

        for (i, t_a) in tables.iter().enumerate() {
            for t_b in tables.iter().skip(i + 1) {
                for col_a in &t_a.columns {
                    let norm_a = normalize_key_col(&col_a.name);
                    if norm_a.len() < 2 {
                        continue;
                    }
                    for col_b in &t_b.columns {
                        if !types_compatible(&col_a.data_type, &col_b.data_type) {
                            continue;
                        }
                        let norm_b = normalize_key_col(&col_b.name);
                        let exact_match = names_eq(&col_a.name, &col_b.name)
                            || (norm_a == norm_b && !norm_a.is_empty());
                        if !exact_match {
                            continue;
                        }
                        // Prefer `is_key` or column whose table name prefixes the column as the `to` (One) side.
                        let a_is_dim = col_a.is_key
                            || (!col_b.is_key && norm_a.starts_with(&normalize_key_col(&t_a.name)));
                        let (from_t, from_c, to_t, to_c) = if a_is_dim {
                            (
                                t_b.name.clone(),
                                col_b.name.clone(),
                                t_a.name.clone(),
                                col_a.name.clone(),
                            )
                        } else {
                            (
                                t_a.name.clone(),
                                col_a.name.clone(),
                                t_b.name.clone(),
                                col_b.name.clone(),
                            )
                        };

                        let key = (
                            from_t.to_ascii_lowercase(),
                            from_c.to_ascii_lowercase(),
                            to_t.to_ascii_lowercase(),
                            to_c.to_ascii_lowercase(),
                        );
                        let already_exists = existing_pairs.contains(&key);
                        let pair_key = (from_t.to_ascii_lowercase(), to_t.to_ascii_lowercase());
                        let mut will_create = false;
                        if params.apply && !already_exists && !planned_pairs.contains(&pair_key) {
                            planned_pairs.insert(pair_key.clone());
                            planned_pairs.insert((pair_key.1, pair_key.0));
                            let mut rel = Relationship::new(
                                session.new_relationship_name(),
                                ColumnRef {
                                    table: from_t.clone(),
                                    column: from_c.clone(),
                                },
                                ColumnRef {
                                    table: to_t.clone(),
                                    column: to_c.clone(),
                                },
                            );
                            rel.from_cardinality = Cardinality::Many;
                            rel.to_cardinality = Cardinality::One;
                            rel.cross_filtering_behavior = CrossFilter::OneDirection;
                            rel.is_active = true;
                            group = group.with(CreateRelationship {
                                relationship: rel,
                                index: None,
                            });
                            created_count += 1;
                            will_create = true;
                        }
                        candidates.push(DetectedRelationshipOut {
                            from_table: from_t,
                            from_column: from_c,
                            to_table: to_t,
                            to_column: to_c,
                            already_exists,
                            created: will_create,
                        });
                    }
                }
            }
        }

        let edit = if params.apply && created_count > 0 {
            let result = entry.session().execute_document_command(group).await?;
            Some(DocumentEditOut::committed(ctx, &entry, &result))
        } else {
            None
        };

        Ok(ModelRelationshipAutodetectOut {
            candidates,
            created_count,
            edit,
        })
    }
}

// ---------------------------------------------------------------------------
// 2. model.parameter.createNumericRange & model.parameter.createFields
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum NumericParamType {
    Int64,
    Double,
    Decimal,
}

impl From<NumericParamType> for DataType {
    fn from(v: NumericParamType) -> Self {
        match v {
            NumericParamType::Int64 => DataType::Int64,
            NumericParamType::Double => DataType::Double,
            NumericParamType::Decimal => DataType::Decimal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelParameterCreateNumericRangeParams {
    pub doc_id: String,
    pub name: String,
    #[serde(default)]
    pub data_type: Option<NumericParamType>,
    pub min: f64,
    pub max: f64,
    pub increment: f64,
    #[serde(default)]
    pub default_value: Option<f64>,
    #[serde(default)]
    pub add_slicer: bool,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
}

fn format_num(v: f64, is_int: bool) -> String {
    if is_int && v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn add_slicer_command(
    doc: &pbi_model::Document,
    report_name: Option<&str>,
    page_name: Option<&str>,
    table_name: &str,
    column_name: &str,
) -> Option<AddVisuals> {
    let report = report_name
        .and_then(|n| doc.reports.iter().find(|r| names_eq(&r.name, n)))
        .or_else(|| doc.reports.first())?;
    let page = page_name
        .and_then(|n| {
            report
                .pages
                .iter()
                .find(|p| p.name == n || names_eq(&p.display_name, n))
        })
        .or_else(|| {
            report
                .active_page
                .as_deref()
                .and_then(|ap| report.pages.iter().find(|p| p.name == ap))
        })
        .or_else(|| report.pages.first())?;

    let visual = Visual {
        name: format!("slicer_{}", doc.ids.peek().0),
        kind: VisualKind::Visual,
        visual_type: "slicer".to_owned(),
        position: Position {
            x: 24.0,
            y: 24.0,
            z: 5000.0,
            width: 220.0,
            height: 160.0,
            ..Position::default()
        },
        projections: vec![Projection {
            role: "Values".to_owned(),
            field: FieldExpr::Column {
                entity: table_name.to_owned(),
                property: column_name.to_owned(),
            },
            query_ref: format!("{table_name}.{column_name}"),
            native_query_ref: Some(column_name.to_owned()),
            display_name: None,
            active: Some(true),
            extra: Default::default(),
        }],
        ..Visual::default()
    };
    Some(AddVisuals {
        page: page.id,
        visuals: vec![visual],
        interactions: Vec::new(),
    })
}

/// `model.parameter.createNumericRange`.
#[derive(Debug)]
pub struct ModelParameterCreateNumericRange;

impl Command for ModelParameterCreateNumericRange {
    type Params = ModelParameterCreateNumericRangeParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.parameter.createNumericRange",
            title: "Create numeric range parameter",
            summary: "Creates a What-if numeric range parameter table (GENERATESERIES), SELECTEDVALUE measure, and optional slicer.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create a discount parameter 0..50 by 5",
                r#"{"docId": "d1", "name": "Discount Pct", "min": 0, "max": 50, "increment": 5, "defaultValue": 10}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let name = params.name.trim();
        validate_name_text(NameKind::Table, name)
            .map_err(|e| OpError::invalid_params(e.to_string()))?;
        if params.increment <= 0.0 || !params.increment.is_finite() {
            return Err(OpError::invalid_params(
                "increment must be a positive number",
            ));
        }
        if params.max < params.min {
            return Err(OpError::invalid_params("max must be >= min"));
        }
        let dt = params.data_type.unwrap_or(NumericParamType::Int64);
        let is_int = dt == NumericParamType::Int64;
        let dax = format!(
            "GENERATESERIES({}, {}, {})",
            format_num(params.min, is_int),
            format_num(params.max, is_int),
            format_num(params.increment, is_int),
        );
        let default_val = params.default_value.unwrap_or(params.min);
        let measure_name = format!("{name} Value");
        let measure_expr = format!(
            "SELECTEDVALUE({}[{}], {})",
            dax_table_ref(name),
            name.replace(']', "]]"),
            format_num(default_val, is_int),
        );

        let session = entry.session();
        let document = session.document();
        let model = document
            .model
            .as_ref()
            .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;
        if table_name_taken(model, name, None) {
            return Err(OpError::invalid_params(format!(
                "table name '{name}' is already taken"
            )));
        }

        let mut col = Column {
            name: name.to_owned(),
            data_type: dt.into(),
            kind: ColumnKind::CalculatedTableColumn {
                source_column: "[Value]".to_owned(),
            },
            summarize_by: Some(SummarizeBy::None),
            ..Column::default()
        };
        col.extra.insert(
            "extendedProperty".to_owned(),
            PropValue::Text(r#"{"version":0}"#.to_owned()),
        );

        let table = Table {
            name: name.to_owned(),
            columns: vec![col],
            partitions: vec![Partition {
                name: name.to_owned(),
                mode: PartitionMode::Import,
                source: PartitionSource::Calculated { expression: dax },
                ..Partition::default()
            }],
            ..Table::default()
        };

        let table_id = CreateTable::created_id(&document);
        let mut group = CommandGroup::new(format!("Create parameter '{name}'"))
            .with(CreateTable { table, index: None })
            .with(CreateMeasure {
                table: table_id,
                measure: Measure::new(measure_name, measure_expr),
                index: None,
            });
        if params.add_slicer
            && let Some(add_vis) = add_slicer_command(
                &document,
                params.report.as_deref(),
                params.page.as_deref(),
                name,
                name,
            )
        {
            group = group.with(add_vis);
        }
        let result = entry.session().execute_document_command(group).await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FieldParamItemIn {
    pub table: String,
    pub field: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelParameterCreateFieldsParams {
    pub doc_id: String,
    pub name: String,
    pub fields: Vec<FieldParamItemIn>,
    #[serde(default)]
    pub add_slicer: bool,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
}

/// `model.parameter.createFields`.
#[derive(Debug)]
pub struct ModelParameterCreateFields;

impl Command for ModelParameterCreateFields {
    type Params = ModelParameterCreateFieldsParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.parameter.createFields",
            title: "Create fields parameter",
            summary: "Creates a Field Parameter calculated table using NAMEOF and ParameterMetadata.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create a field parameter over Region and Category",
                r#"{"docId": "d1", "name": "Dimension Choice", "fields": [{"table": "Stores", "field": "Region"}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let name = params.name.trim();
        validate_name_text(NameKind::Table, name)
            .map_err(|e| OpError::invalid_params(e.to_string()))?;
        if params.fields.is_empty() {
            return Err(OpError::invalid_params("fields must not be empty"));
        }

        let session = entry.session();
        let document = session.document();
        let model = document
            .model
            .as_ref()
            .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;
        if table_name_taken(model, name, None) {
            return Err(OpError::invalid_params(format!(
                "table name '{name}' is already taken"
            )));
        }

        let mut rows = Vec::with_capacity(params.fields.len());
        for (idx, item) in params.fields.iter().enumerate() {
            let t = model
                .table(&item.table)
                .ok_or_else(|| OpError::not_found(format!("table '{}' not found", item.table)))?;
            let exists = t.column(&item.field).is_some() || t.measure(&item.field).is_some();
            if !exists {
                return Err(OpError::not_found(format!(
                    "field '{}' not found in table '{}'",
                    item.field, t.name
                )));
            }
            let label = item
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&item.field)
                .replace('"', "\"\"");
            rows.push(format!(
                "    (\"{label}\", NAMEOF({}[{}]), {idx})",
                dax_table_ref(&t.name),
                item.field.replace(']', "]]")
            ));
        }
        let dax = format!("{{\n{}\n}}", rows.join(",\n"));

        let fields_col_name = format!("{name} Fields");
        let order_col_name = format!("{name} Order");

        let mut main_col = Column {
            name: name.to_owned(),
            data_type: DataType::String,
            kind: ColumnKind::CalculatedTableColumn {
                source_column: "[Value1]".to_owned(),
            },
            sort_by_column: Some(order_col_name.clone()),
            ..Column::default()
        };
        main_col.annotations.push(Annotation {
            name: "ParameterMetadata".to_owned(),
            value: r#"{"version":3,"kind":2}"#.to_owned(),
        });
        main_col.extra.insert(
            "parameterMetadata".to_owned(),
            PropValue::Text(r#"{"version":3,"kind":2}"#.to_owned()),
        );

        let mut fields_col = Column {
            name: fields_col_name,
            data_type: DataType::String,
            kind: ColumnKind::CalculatedTableColumn {
                source_column: "[Value2]".to_owned(),
            },
            is_hidden: true,
            ..Column::default()
        };
        fields_col.extra.insert(
            "parameterMetadata".to_owned(),
            PropValue::Text(r#"{"version":3,"kind":2}"#.to_owned()),
        );

        let order_col = Column {
            name: order_col_name,
            data_type: DataType::Int64,
            kind: ColumnKind::CalculatedTableColumn {
                source_column: "[Value3]".to_owned(),
            },
            is_hidden: true,
            summarize_by: Some(SummarizeBy::None),
            ..Column::default()
        };

        let table = Table {
            name: name.to_owned(),
            columns: vec![main_col, fields_col, order_col],
            partitions: vec![Partition {
                name: name.to_owned(),
                mode: PartitionMode::Import,
                source: PartitionSource::Calculated { expression: dax },
                ..Partition::default()
            }],
            ..Table::default()
        };

        let mut group = CommandGroup::new(format!("Create fields parameter '{name}'"))
            .with(CreateTable { table, index: None });
        if params.add_slicer
            && let Some(add_vis) = add_slicer_command(
                &document,
                params.report.as_deref(),
                params.page.as_deref(),
                name,
                name,
            )
        {
            group = group.with(add_vis);
        }
        let result = entry.session().execute_document_command(group).await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 3. model.calcGroup.create & model.calcGroup.update
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalcItemIn {
    pub name: String,
    pub expression: String,
    #[serde(default)]
    pub ordinal: Option<i64>,
    #[serde(default)]
    pub format_string_definition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelCalcGroupCreateParams {
    pub doc_id: String,
    pub name: String,
    #[serde(default)]
    pub column_name: Option<String>,
    #[serde(default)]
    pub precedence: Option<i64>,
    #[serde(default)]
    pub items: Vec<CalcItemIn>,
}

/// `model.calcGroup.create`.
#[derive(Debug)]
pub struct ModelCalcGroupCreate;

impl Command for ModelCalcGroupCreate {
    type Params = ModelCalcGroupCreateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.calcGroup.create",
            title: "Create calculation group",
            summary: "Creates a calculation group table with calculation items.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create a Time Intelligence calculation group",
                r#"{"docId": "d1", "name": "Time Intelligence", "items": [{"name": "Current", "expression": "SELECTEDMEASURE()"}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let name = params.name.trim();
        let col_name = params
            .column_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Calculation item");

        let items: Vec<CalculationItem> = if params.items.is_empty() {
            vec![CalculationItem {
                name: "Current".to_owned(),
                expression: "SELECTEDMEASURE()".to_owned(),
                ordinal: Some(0),
                ..CalculationItem::default()
            }]
        } else {
            params
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| CalculationItem {
                    name: it.name.clone(),
                    expression: it.expression.clone(),
                    ordinal: Some(it.ordinal.unwrap_or(i as i64)),
                    format_string_definition: it.format_string_definition.clone(),
                    ..CalculationItem::default()
                })
                .collect()
        };

        let table = Table {
            name: name.to_owned(),
            columns: vec![
                Column {
                    name: col_name.to_owned(),
                    data_type: DataType::String,
                    kind: ColumnKind::Data {
                        source_column: "Name".to_owned(),
                    },
                    sort_by_column: Some("Ordinal".to_owned()),
                    ..Column::default()
                },
                Column {
                    name: "Ordinal".to_owned(),
                    data_type: DataType::Int64,
                    kind: ColumnKind::Data {
                        source_column: "Ordinal".to_owned(),
                    },
                    is_hidden: true,
                    summarize_by: Some(SummarizeBy::None),
                    ..Column::default()
                },
            ],
            partitions: vec![Partition {
                name: name.to_owned(),
                mode: PartitionMode::Import,
                source: PartitionSource::default(),
                ..Partition::default()
            }],
            calculation_group: Some(Box::new(CalculationGroup {
                precedence: params.precedence.unwrap_or(0),
                calculation_items: items,
                ..CalculationGroup::default()
            })),
            ..Table::default()
        };

        let result = entry
            .session()
            .execute_document_command(CreateCalculationGroup { table, index: None })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelCalcGroupUpdateParams {
    pub doc_id: String,
    pub table: String,
    #[serde(default)]
    pub precedence: Option<i64>,
    #[serde(default)]
    pub no_selection_expression: Option<String>,
    #[serde(default)]
    pub multiple_or_empty_selection_expression: Option<String>,
    pub items: Vec<CalcItemIn>,
}

/// `model.calcGroup.update`.
#[derive(Debug)]
pub struct ModelCalcGroupUpdate;

impl Command for ModelCalcGroupUpdate {
    type Params = ModelCalcGroupUpdateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.calcGroup.update",
            title: "Update calculation group",
            summary: "Updates calculation items, precedence, and selection expressions of a calculation group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Update items",
                r#"{"docId": "d1", "table": "Time Intelligence", "items": [{"name": "Current", "expression": "SELECTEDMEASURE()"}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let table_id = table_target(session, None, Some(&params.table))?;
        let document = session.document();
        let current_cg = document
            .model
            .as_ref()
            .and_then(|m| m.table(&params.table))
            .and_then(|t| t.calculation_group.as_ref())
            .ok_or_else(|| {
                OpError::invalid_params(format!(
                    "table '{}' is not a calculation group",
                    params.table
                ))
            })?;

        let calculation_group = CalculationGroup {
            description: current_cg.description.clone(),
            precedence: params.precedence.unwrap_or(current_cg.precedence),
            calculation_items: params
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| CalculationItem {
                    name: it.name.clone(),
                    expression: it.expression.clone(),
                    ordinal: Some(it.ordinal.unwrap_or(i as i64)),
                    format_string_definition: it.format_string_definition.clone(),
                    ..CalculationItem::default()
                })
                .collect(),
            multiple_or_empty_selection_expression: params
                .multiple_or_empty_selection_expression
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(CalculationGroupExpression::new),
            no_selection_expression: params
                .no_selection_expression
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(CalculationGroupExpression::new),
            annotations: current_cg.annotations.clone(),
            extra: current_cg.extra.clone(),
        };

        let result = entry
            .session()
            .execute_document_command(SetCalculationGroup {
                table_id,
                calculation_group,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 4. model.measure.quickTemplates & model.measure.createQuick (30 templates)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QuickTemplateOut {
    pub id: &'static str,
    pub category: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub needs_category: bool,
    pub needs_date: bool,
    pub needs_second: bool,
    pub needs_filter_value: bool,
    pub needs_periods: bool,
}

const QUICK_TEMPLATES: &[QuickTemplateOut] = &[
    QuickTemplateOut {
        id: "yoyChange",
        category: "Time intelligence",
        name: "Year-over-year change",
        description: "Difference from the same period last year",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "yoyPct",
        category: "Time intelligence",
        name: "Year-over-year % change",
        description: "Percentage change from the same period last year",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "qoqChange",
        category: "Time intelligence",
        name: "Quarter-over-quarter change",
        description: "Difference from the previous quarter",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "momChange",
        category: "Time intelligence",
        name: "Month-over-month change",
        description: "Difference from the previous month",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "ytdTotal",
        category: "Time intelligence",
        name: "Year-to-date total",
        description: "Cumulative total from the start of the year",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "qtdTotal",
        category: "Time intelligence",
        name: "Quarter-to-date total",
        description: "Cumulative total from the start of the quarter",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "mtdTotal",
        category: "Time intelligence",
        name: "Month-to-date total",
        description: "Cumulative total from the start of the month",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "runningTotal",
        category: "Totals",
        name: "Running total",
        description: "Cumulative running total across a category or date",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "rollingAvg",
        category: "Time intelligence",
        name: "Rolling average",
        description: "Moving average over N periods",
        needs_category: false,
        needs_date: true,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: true,
    },
    QuickTemplateOut {
        id: "add",
        category: "Mathematical",
        name: "Addition",
        description: "Base value plus second value",
        needs_category: false,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "subtract",
        category: "Mathematical",
        name: "Subtraction",
        description: "Base value minus second value",
        needs_category: false,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "multiply",
        category: "Mathematical",
        name: "Multiplication",
        description: "Base value multiplied by second value",
        needs_category: false,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "divide",
        category: "Mathematical",
        name: "Division",
        description: "Safe DIVIDE of base value by second value",
        needs_category: false,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "pctDiff",
        category: "Mathematical",
        name: "Percentage difference",
        description: "(Base - Second) / Second",
        needs_category: false,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "avgPerCategory",
        category: "Aggregate per category",
        name: "Average per category",
        description: "AVERAGEX across category values",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "varPerCategory",
        category: "Aggregate per category",
        name: "Variance per category",
        description: "VARX.P across category values",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "maxPerCategory",
        category: "Aggregate per category",
        name: "Max per category",
        description: "MAXX across category values",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "minPerCategory",
        category: "Aggregate per category",
        name: "Min per category",
        description: "MINX across category values",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "weightedAvg",
        category: "Aggregate per category",
        name: "Weighted average per category",
        description: "Weighted average using a weight field per category",
        needs_category: true,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "filteredValue",
        category: "Filters",
        name: "Filtered value",
        description: "CALCULATE restricted to a specific category value",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: true,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "diffFromFiltered",
        category: "Filters",
        name: "Difference from filtered value",
        description: "Base minus the value for a specific category value",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: true,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "pctDiffFromFiltered",
        category: "Filters",
        name: "% difference from filtered value",
        description: "Percentage difference from a specific category value",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: true,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "totalAllSelected",
        category: "Totals",
        name: "Total for category (filters applied)",
        description: "Total across ALLSELECTED of category",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "totalAll",
        category: "Totals",
        name: "Total for category (filters not applied)",
        description: "Total across ALL of category",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "pctOfGrandTotal",
        category: "Totals",
        name: "% of grand total",
        description: "Share of ALLSELECTED category total",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "distinctCount",
        category: "Aggregate per category",
        name: "Distinct count",
        description: "DISTINCTCOUNT of category column",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "starRating",
        category: "Text",
        name: "Star rating",
        description: "Renders 1-5 stars based on normalized measure",
        needs_category: false,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "concatList",
        category: "Text",
        name: "Concatenate list of values",
        description: "CONCATENATEX of distinct category values",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "correlation",
        category: "Mathematical",
        name: "Correlation coefficient",
        description: "Pearson correlation between two measures over a category",
        needs_category: true,
        needs_date: false,
        needs_second: true,
        needs_filter_value: false,
        needs_periods: false,
    },
    QuickTemplateOut {
        id: "rankInCategory",
        category: "Totals",
        name: "Rank within category",
        description: "RANKX of base value across category values",
        needs_category: true,
        needs_date: false,
        needs_second: false,
        needs_filter_value: false,
        needs_periods: false,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmptyParams {
    #[serde(default)]
    pub doc_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QuickTemplatesOut {
    pub templates: Vec<QuickTemplateOut>,
}

/// `model.measure.quickTemplates`.
#[derive(Debug)]
pub struct ModelMeasureQuickTemplates;

impl Command for ModelMeasureQuickTemplates {
    type Params = EmptyParams;
    type Output = QuickTemplatesOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.measure.quickTemplates",
            title: "List quick measure templates",
            summary: "Returns the catalog of 30 standardized DAX quick-measure templates.",
            category: Category::Inspect,
            examples: &[("List templates", r#"{}"#)],
            ..BASE
        }
    }

    async fn run(_ws: &Workspace, _p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        Ok(QuickTemplatesOut {
            templates: QUICK_TEMPLATES.to_vec(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FieldRefIn {
    pub table: String,
    pub field: String,
    #[serde(default)]
    pub aggregation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMeasureCreateQuickParams {
    pub doc_id: String,
    pub template_id: String,
    pub table: String,
    pub name: String,
    pub base: FieldRefIn,
    #[serde(default)]
    pub category: Option<FieldRefIn>,
    #[serde(default)]
    pub date: Option<FieldRefIn>,
    #[serde(default)]
    pub second: Option<FieldRefIn>,
    #[serde(default)]
    pub filter_value: Option<String>,
    #[serde(default)]
    pub periods: Option<i64>,
    #[serde(default)]
    pub display_folder: Option<String>,
    /// When `true`, returns the generated DAX without creating the measure.
    #[serde(default)]
    pub preview_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelMeasureCreateQuickOut {
    pub expression: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format_string: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<DocumentEditOut>,
}

fn dax_col(f: &FieldRefIn) -> String {
    format!(
        "{}[{}]",
        dax_table_ref(&f.table),
        f.field.replace(']', "]]")
    )
}

fn dax_val_expr(model: &pbi_model::Model, f: &FieldRefIn) -> String {
    if model
        .table(&f.table)
        .and_then(|t| t.measure(&f.field))
        .is_some()
    {
        format!("[{}]", f.field.replace(']', "]]"))
    } else {
        let agg = f
            .aggregation
            .as_deref()
            .unwrap_or("SUM")
            .to_ascii_uppercase();
        let fn_name = match agg.as_str() {
            "AVERAGE" | "AVG" => "AVERAGE",
            "MIN" => "MIN",
            "MAX" => "MAX",
            "COUNT" => "COUNT",
            "DISTINCTCOUNT" => "DISTINCTCOUNT",
            _ => "SUM",
        };
        format!("{fn_name}({})", dax_col(f))
    }
}

fn require_field<'a>(opt: &'a Option<FieldRefIn>, label: &str) -> Result<&'a FieldRefIn, OpError> {
    opt.as_ref().ok_or_else(|| {
        OpError::invalid_params(format!("{label} field is required for this template"))
    })
}

/// `model.measure.createQuick`.
#[derive(Debug)]
pub struct ModelMeasureCreateQuick;

impl Command for ModelMeasureCreateQuick {
    type Params = ModelMeasureCreateQuickParams;
    type Output = ModelMeasureCreateQuickOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.measure.createQuick",
            title: "Create quick measure",
            summary: "Generates a standardized DAX quick measure from a template and adds it to the model.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create YoY % change",
                r#"{"docId": "d1", "templateId": "yoyPct", "table": "Orders", "name": "Sales YoY %", "base": {"table": "Orders", "field": "Total Sales"}, "date": {"table": "Date", "field": "Date"}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let table_id = table_target(session, None, Some(&params.table))?;
        let document = session.document();
        let model = document
            .model
            .as_ref()
            .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;

        let base_expr = dax_val_expr(model, &params.base);
        let mut fmt: Option<String> = None;

        let expr = match params.template_id.as_str() {
            "yoyChange" => {
                let d = dax_col(require_field(&params.date, "date")?);
                format!(
                    "VAR _prev = CALCULATE({base_expr}, DATEADD({d}, -1, YEAR))\nRETURN {base_expr} - _prev"
                )
            }
            "yoyPct" => {
                fmt = Some("0.0%;-0.0%;0.0%".to_owned());
                let d = dax_col(require_field(&params.date, "date")?);
                format!(
                    "VAR _prev = CALCULATE({base_expr}, DATEADD({d}, -1, YEAR))\nRETURN DIVIDE({base_expr} - _prev, _prev)"
                )
            }
            "qoqChange" => {
                let d = dax_col(require_field(&params.date, "date")?);
                format!(
                    "VAR _prev = CALCULATE({base_expr}, DATEADD({d}, -1, QUARTER))\nRETURN {base_expr} - _prev"
                )
            }
            "momChange" => {
                let d = dax_col(require_field(&params.date, "date")?);
                format!(
                    "VAR _prev = CALCULATE({base_expr}, DATEADD({d}, -1, MONTH))\nRETURN {base_expr} - _prev"
                )
            }
            "ytdTotal" => {
                let d = dax_col(require_field(&params.date, "date")?);
                format!("TOTALYTD({base_expr}, {d})")
            }
            "qtdTotal" => {
                let d = dax_col(require_field(&params.date, "date")?);
                format!("TOTALQTD({base_expr}, {d})")
            }
            "mtdTotal" => {
                let d = dax_col(require_field(&params.date, "date")?);
                format!("TOTALMTD({base_expr}, {d})")
            }
            "runningTotal" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("CALCULATE({base_expr}, FILTER(ALLSELECTED({c}), {c} <= MAX({c})))")
            }
            "rollingAvg" => {
                let d = dax_col(require_field(&params.date, "date")?);
                let n = params.periods.unwrap_or(3).max(1);
                format!("AVERAGEX(DATESINPERIOD({d}, LASTDATE({d}), -{n}, MONTH), {base_expr})")
            }
            "add" => {
                let s = dax_val_expr(model, require_field(&params.second, "second")?);
                format!("{base_expr} + {s}")
            }
            "subtract" => {
                let s = dax_val_expr(model, require_field(&params.second, "second")?);
                format!("{base_expr} - {s}")
            }
            "multiply" => {
                let s = dax_val_expr(model, require_field(&params.second, "second")?);
                format!("{base_expr} * {s}")
            }
            "divide" => {
                let s = dax_val_expr(model, require_field(&params.second, "second")?);
                format!("DIVIDE({base_expr}, {s})")
            }
            "pctDiff" => {
                fmt = Some("0.0%;-0.0%;0.0%".to_owned());
                let s = dax_val_expr(model, require_field(&params.second, "second")?);
                format!("DIVIDE({base_expr} - {s}, {s})")
            }
            "avgPerCategory" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("AVERAGEX(KEEPFILTERS(VALUES({c})), CALCULATE({base_expr}))")
            }
            "varPerCategory" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("VARX.P(KEEPFILTERS(VALUES({c})), CALCULATE({base_expr}))")
            }
            "maxPerCategory" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("MAXX(KEEPFILTERS(VALUES({c})), CALCULATE({base_expr}))")
            }
            "minPerCategory" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("MINX(KEEPFILTERS(VALUES({c})), CALCULATE({base_expr}))")
            }
            "weightedAvg" => {
                let c = dax_col(require_field(&params.category, "category")?);
                let w = dax_val_expr(model, require_field(&params.second, "second")?);
                format!(
                    "DIVIDE(SUMX(VALUES({c}), CALCULATE({base_expr}) * CALCULATE({w})), SUMX(VALUES({c}), CALCULATE({w})))"
                )
            }
            "filteredValue" => {
                let c = dax_col(require_field(&params.category, "category")?);
                let fv = params
                    .filter_value
                    .as_deref()
                    .unwrap_or("")
                    .replace('"', "\"\"");
                format!("CALCULATE({base_expr}, {c} = \"{fv}\")")
            }
            "diffFromFiltered" => {
                let c = dax_col(require_field(&params.category, "category")?);
                let fv = params
                    .filter_value
                    .as_deref()
                    .unwrap_or("")
                    .replace('"', "\"\"");
                format!("{base_expr} - CALCULATE({base_expr}, {c} = \"{fv}\")")
            }
            "pctDiffFromFiltered" => {
                fmt = Some("0.0%;-0.0%;0.0%".to_owned());
                let c = dax_col(require_field(&params.category, "category")?);
                let fv = params
                    .filter_value
                    .as_deref()
                    .unwrap_or("")
                    .replace('"', "\"\"");
                format!(
                    "VAR _ref = CALCULATE({base_expr}, {c} = \"{fv}\")\nRETURN DIVIDE({base_expr} - _ref, _ref)"
                )
            }
            "totalAllSelected" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("CALCULATE({base_expr}, ALLSELECTED({c}))")
            }
            "totalAll" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("CALCULATE({base_expr}, ALL({c}))")
            }
            "pctOfGrandTotal" => {
                fmt = Some("0.0%;-0.0%;0.0%".to_owned());
                let c = dax_col(require_field(&params.category, "category")?);
                format!("DIVIDE({base_expr}, CALCULATE({base_expr}, ALLSELECTED({c})))")
            }
            "distinctCount" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("DISTINCTCOUNT({c})")
            }
            "starRating" => {
                let stars = params.periods.unwrap_or(5).clamp(1, 10);
                format!(
                    "VAR _v = ROUND(MAX(0, MIN({stars}, {base_expr})), 0)\nRETURN REPT(\"★\", _v) & REPT(\"☆\", {stars} - _v)"
                )
            }
            "concatList" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("CONCATENATEX(VALUES({c}), {c}, \", \")")
            }
            "correlation" => {
                let c = dax_col(require_field(&params.category, "category")?);
                let y = dax_val_expr(model, require_field(&params.second, "second")?);
                format!(
                    "VAR _tbl = VALUES({c})\nVAR _mx = AVERAGEX(_tbl, {base_expr})\nVAR _my = AVERAGEX(_tbl, {y})\nVAR _num = SUMX(_tbl, ({base_expr} - _mx) * ({y} - _my))\nVAR _den = SQRT(SUMX(_tbl, ({base_expr} - _mx)^2) * SUMX(_tbl, ({y} - _my)^2))\nRETURN DIVIDE(_num, _den)"
                )
            }
            "rankInCategory" => {
                let c = dax_col(require_field(&params.category, "category")?);
                format!("RANKX(ALLSELECTED({c}), {base_expr})")
            }
            other => {
                return Err(OpError::invalid_params(format!(
                    "unknown quick measure template '{other}'"
                )));
            }
        };

        if params.preview_only {
            return Ok(ModelMeasureCreateQuickOut {
                expression: expr,
                format_string: fmt,
                edit: None,
            });
        }

        let mut measure = Measure::new(params.name.trim().to_owned(), expr.clone());
        measure.format_string = fmt.clone();
        measure.display_folder = params.display_folder.clone();
        let result = entry
            .session()
            .execute_document_command(CreateMeasure {
                table: table_id,
                measure,
                index: None,
            })
            .await?;

        Ok(ModelMeasureCreateQuickOut {
            expression: expr,
            format_string: fmt,
            edit: Some(DocumentEditOut::committed(ctx, &entry, &result)),
        })
    }
}

// ---------------------------------------------------------------------------
// 5. Q&A Linguistic Schema (qna.schema.get / update / importYaml / exportYaml)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QnaSynonymEntry {
    pub table: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QnaReviewedTerm {
    pub phrase: String,
    pub target_table: String,
    pub target_field: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QnaSchemaOut {
    pub culture: String,
    pub synonyms: Vec<QnaSynonymEntry>,
    pub reviewed_terms: Vec<QnaReviewedTerm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_metadata: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QnaSchemaGetParams {
    pub doc_id: String,
    #[serde(default)]
    pub culture: Option<String>,
}

fn parse_linguistic_json(raw: Option<&str>) -> (Vec<QnaSynonymEntry>, Vec<QnaReviewedTerm>) {
    let Some(raw_str) = raw else {
        return (Vec::new(), Vec::new());
    };
    let Ok(val) = serde_json::from_str::<Value>(raw_str) else {
        return (Vec::new(), Vec::new());
    };
    let mut synonyms = Vec::new();
    if let Some(entities) = val.get("Entities").and_then(|v| v.as_object()) {
        for (entity_key, entity_val) in entities {
            let (table, field) = if let Some((t, f)) = entity_key.split_once('.') {
                (t.to_owned(), Some(f.to_owned()))
            } else {
                (entity_key.clone(), None)
            };
            let terms = entity_val
                .get("Words")
                .and_then(|w| w.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if !terms.is_empty() {
                synonyms.push(QnaSynonymEntry {
                    table,
                    field,
                    terms,
                });
            }
        }
    }
    let reviewed_terms = val
        .get("ReviewedTerms")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    Some(QnaReviewedTerm {
                        phrase: item.get("phrase")?.as_str()?.to_owned(),
                        target_table: item.get("targetTable")?.as_str()?.to_owned(),
                        target_field: item.get("targetField")?.as_str()?.to_owned(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    (synonyms, reviewed_terms)
}

fn build_linguistic_json(
    culture: &str,
    synonyms: &[QnaSynonymEntry],
    reviewed_terms: &[QnaReviewedTerm],
) -> String {
    let mut entities = serde_json::Map::new();
    for s in synonyms {
        let key = match &s.field {
            Some(f) if !f.is_empty() => format!("{}.{f}", s.table),
            _ => s.table.clone(),
        };
        entities.insert(
            key,
            json!({
                "Binding": { "ConceptualEntity": s.table, "ConceptualProperty": s.field },
                "Words": s.terms,
            }),
        );
    }
    json!({
        "Version": "2.0.0",
        "Language": culture,
        "Entities": entities,
        "ReviewedTerms": reviewed_terms,
    })
    .to_string()
}

/// `qna.schema.get`.
#[derive(Debug)]
pub struct QnaSchemaGet;

impl Command for QnaSchemaGet {
    type Params = QnaSchemaGetParams;
    type Output = QnaSchemaOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "qna.schema.get",
            title: "Get Q&A linguistic schema",
            summary: "Reads Q&A synonyms and reviewed terms from the model's culture linguistic metadata.",
            category: Category::Inspect,
            examples: &[("Get Q&A schema", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(
        ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let session = entry.session();
        let document = session.document();
        let model = document
            .model
            .as_ref()
            .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;

        let culture = params
            .culture
            .clone()
            .or_else(|| model.culture.clone())
            .unwrap_or_else(|| "en-US".to_owned());
        let raw = model
            .cultures
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(&culture))
            .and_then(|c| c.linguistic_metadata.clone());
        let (synonyms, reviewed_terms) = parse_linguistic_json(raw.as_deref());
        Ok(QnaSchemaOut {
            culture,
            synonyms,
            reviewed_terms,
            raw_metadata: raw,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QnaSchemaUpdateParams {
    pub doc_id: String,
    #[serde(default)]
    pub culture: Option<String>,
    #[serde(default)]
    pub synonyms: Vec<QnaSynonymEntry>,
    #[serde(default)]
    pub reviewed_terms: Vec<QnaReviewedTerm>,
}

/// `qna.schema.update`.
#[derive(Debug)]
pub struct QnaSchemaUpdate;

impl Command for QnaSchemaUpdate {
    type Params = QnaSchemaUpdateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "qna.schema.update",
            title: "Update Q&A linguistic schema",
            summary: "Updates Q&A synonyms and reviewed terms in the model's culture linguistic metadata.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add synonyms",
                r#"{"docId": "d1", "culture": "en-US", "synonyms": [{"table": "Stores", "terms": ["Shop", "Branch"]}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let culture = params
            .culture
            .clone()
            .or_else(|| {
                entry
                    .session()
                    .document()
                    .model
                    .as_ref()
                    .and_then(|m| m.culture.clone())
            })
            .unwrap_or_else(|| "en-US".to_owned());
        let json_text = build_linguistic_json(&culture, &params.synonyms, &params.reviewed_terms);
        let result = entry
            .session()
            .execute_document_command(SetLinguisticMetadata {
                culture,
                linguistic_metadata: Some(json_text),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QnaSchemaImportYamlParams {
    pub doc_id: String,
    #[serde(default)]
    pub culture: Option<String>,
    pub yaml: String,
}

/// `qna.schema.importYaml`.
#[derive(Debug)]
pub struct QnaSchemaImportYaml;

impl Command for QnaSchemaImportYaml {
    type Params = QnaSchemaImportYamlParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "qna.schema.importYaml",
            title: "Import Q&A linguistic schema (YAML)",
            summary: "Parses a YAML linguistic schema (Entities & Words) and saves it to the model.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Import YAML schema",
                r#"{"docId": "d1", "yaml": "version: 2.0.0\nentities:\n  Stores:\n    words:\n      - Shop\n"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        resolve::require_model(&entry)?;
        let culture = params
            .culture
            .clone()
            .or_else(|| {
                entry
                    .session()
                    .document()
                    .model
                    .as_ref()
                    .and_then(|m| m.culture.clone())
            })
            .unwrap_or_else(|| "en-US".to_owned());

        // Parse simple Power BI linguistic schema YAML (Entities -> Entity -> Words).
        let mut synonyms: Vec<QnaSynonymEntry> = Vec::new();
        let mut current_entity: Option<String> = None;
        let mut in_words = false;
        for line in params.yaml.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            if indent == 2 && trimmed.ends_with(':') && !trimmed.starts_with('-') {
                let key = trimmed
                    .trim_end_matches(':')
                    .trim()
                    .trim_matches('"')
                    .to_owned();
                current_entity = Some(key);
                in_words = false;
            } else if indent >= 4 && trimmed.eq_ignore_ascii_case("words:") {
                in_words = true;
            } else if in_words && trimmed.starts_with('-') {
                let word = trimmed
                    .trim_start_matches('-')
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_owned();
                if let Some(ent) = &current_entity
                    && !word.is_empty()
                {
                    let (table, field) = match ent.split_once('.') {
                        Some((t, f)) => (t.to_owned(), Some(f.to_owned())),
                        None => (ent.clone(), None),
                    };
                    if let Some(existing) = synonyms
                        .iter_mut()
                        .find(|s| s.table == table && s.field == field)
                    {
                        if !existing.terms.contains(&word) {
                            existing.terms.push(word);
                        }
                    } else {
                        synonyms.push(QnaSynonymEntry {
                            table,
                            field,
                            terms: vec![word],
                        });
                    }
                }
            }
        }

        let json_text = build_linguistic_json(&culture, &synonyms, &[]);
        let result = entry
            .session()
            .execute_document_command(SetLinguisticMetadata {
                culture,
                linguistic_metadata: Some(json_text),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QnaSchemaExportYamlOut {
    pub culture: String,
    pub yaml: String,
}

/// `qna.schema.exportYaml`.
#[derive(Debug)]
pub struct QnaSchemaExportYaml;

impl Command for QnaSchemaExportYaml {
    type Params = QnaSchemaGetParams;
    type Output = QnaSchemaExportYamlOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "qna.schema.exportYaml",
            title: "Export Q&A linguistic schema (YAML)",
            summary: "Exports the model's Q&A synonyms as a YAML linguistic schema.",
            category: Category::Export,
            examples: &[("Export YAML", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(
        ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let schema = QnaSchemaGet::run(ws, params, _ctx).await?;
        let mut yaml = format!("version: 2.0.0\nlanguage: {}\nentities:\n", schema.culture);
        for s in &schema.synonyms {
            let key = match &s.field {
                Some(f) if !f.is_empty() => format!("{}.{f}", s.table),
                _ => s.table.clone(),
            };
            yaml.push_str(&format!("  {key}:\n    words:\n"));
            for term in &s.terms {
                yaml.push_str(&format!("      - {term}\n"));
            }
        }
        Ok(QnaSchemaExportYamlOut {
            culture: schema.culture,
            yaml,
        })
    }
}
