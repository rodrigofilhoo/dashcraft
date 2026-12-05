//! Power Query Editor, `Enter Data`, Local Connectors (`Get data` + Navigator),
//! and `Recent sources` registry commands.

use std::path::Path;
use std::sync::Arc;

use indexmap::IndexMap;
use pbi_model::command::{
    CreateExpression, CreateTable, DeleteExpression, DeleteTable, SetExpression, SetTableDefinition,
};
use pbi_model::{
    Column, ColumnKind, DataType, ExpressionKind, NamedExpression, Partition, PartitionMode,
    PartitionSource, Table, names_eq,
};
use pbi_session::pq::{
    PqColumnInfo, PqColumnProfile, PqStep, PqTransform, apply_pq_transform, format_m_ident,
    m_string_literal, parse_let_steps, preview_m_query,
};
use pbi_session::{EvalOptions, RefreshMode, RefreshSource, compress_deflate_base64};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::workspace::{PathPolicyLocalResolver, RecentSourceEntry, Workspace};

// ---------------------------------------------------------------------------
// Shared DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryStepOut {
    pub name: String,
    pub formula: String,
    pub index: usize,
}

impl From<PqStep> for QueryStepOut {
    fn from(s: PqStep) -> Self {
        Self {
            name: s.name,
            formula: s.formula,
            index: s.index,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryEntryOut {
    pub id: u64,
    pub name: String,
    /// `table` (M-partitioned table) or `expression` (shared query / parameter).
    pub target_kind: String,
    pub is_parameter: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub m_expression: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<String>,
    pub steps: Vec<QueryStepOut>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryColumnOut {
    pub name: String,
    pub data_type: String,
}

impl From<PqColumnInfo> for QueryColumnOut {
    fn from(c: PqColumnInfo) -> Self {
        Self {
            name: c.name,
            data_type: c.data_type,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryValueCountOut {
    pub value: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryColumnProfileOut {
    pub name: String,
    pub data_type: String,
    pub total_rows: usize,
    pub valid_count: usize,
    pub error_count: usize,
    pub empty_count: usize,
    pub distinct_count: usize,
    pub unique_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average: Option<f64>,
    pub top_values: Vec<QueryValueCountOut>,
}

impl From<PqColumnProfile> for QueryColumnProfileOut {
    fn from(p: PqColumnProfile) -> Self {
        Self {
            name: p.name,
            data_type: p.data_type,
            total_rows: p.total_rows,
            valid_count: p.valid_count,
            error_count: p.error_count,
            empty_count: p.empty_count,
            distinct_count: p.distinct_count,
            unique_count: p.unique_count,
            min: p.min,
            max: p.max,
            average: p.average,
            top_values: p
                .top_values
                .into_iter()
                .map(|v| QueryValueCountOut {
                    value: v.value,
                    count: v.count,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryPreviewOut {
    pub value_kind: String,
    pub columns: Vec<QueryColumnOut>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub total_rows_seen: usize,
    pub truncated: bool,
    pub profiles: Vec<QueryColumnProfileOut>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scalar_text: Option<String>,
    pub evaluated_m: String,
}

fn shared_queries_from_model(model: &pbi_model::Model) -> IndexMap<String, String> {
    let mut shared = IndexMap::new();
    for e in &model.expressions {
        if e.kind == ExpressionKind::M {
            shared.insert(e.name.clone(), e.full_expression());
        }
    }
    for t in &model.tables {
        for p in &t.partitions {
            if let PartitionSource::M { expression } = &p.source
                && !shared.keys().any(|k| names_eq(k, &t.name))
            {
                shared.insert(t.name.clone(), expression.clone());
            }
        }
    }
    shared
}

fn eval_opts_for_entry(ws: &Workspace, entry: &crate::workspace::DocEntry) -> EvalOptions {
    let mut opts = EvalOptions {
        local_files: entry
            .session()
            .local_files()
            .or_else(|| Some(Arc::new(PathPolicyLocalResolver::new(ws.policy().clone())))),
        ..EvalOptions::default()
    };
    opts.limits.max_rows = 100_000;
    opts
}

fn parse_data_type(name: &str) -> DataType {
    match name.trim().to_ascii_lowercase().as_str() {
        "int64" | "wholenumber" | "integer" | "int" => DataType::Int64,
        "double" | "decimal" | "number" | "float64" => DataType::Double,
        "currency" | "fixeddecimal" => DataType::Decimal,
        "boolean" | "logical" | "bool" => DataType::Boolean,
        "date" | "date32" => DataType::DateTime,
        "datetime" | "datetimezone" | "timestamp" => DataType::DateTime,
        _ => DataType::String,
    }
}

fn arrow_type_name_to_model(dt: &str) -> DataType {
    if dt.contains("Int") {
        DataType::Int64
    } else if dt.contains("Float") {
        DataType::Double
    } else if dt.contains("Boolean") {
        DataType::Boolean
    } else if dt.contains("Date") || dt.contains("Timestamp") {
        DataType::DateTime
    } else {
        DataType::String
    }
}

fn m_type_for_data_type(dt: &DataType) -> &'static str {
    match dt {
        DataType::Int64 => "Int64.Type",
        DataType::Double => "type number",
        DataType::Decimal => "Currency.Type",
        DataType::Boolean => "type logical",
        DataType::DateTime => "type datetime",
        _ => "type text",
    }
}

// ---------------------------------------------------------------------------
// `query.list`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryList;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryListParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryListOut {
    pub queries: Vec<QueryEntryOut>,
}

impl Command for QueryList {
    type Params = QueryListParams;
    type Output = QueryListOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.list",
            title: "List Power Query queries",
            summary: "Lists all M-partitioned tables and named M expressions/parameters with their parsed let-steps.",
            category: Category::M,
            examples: &[("List queries", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let mut queries = Vec::new();

        for t in &snap.model.tables {
            if let Some(PartitionSource::M { expression }) =
                t.partitions.first().map(|pt| &pt.source)
            {
                let steps = parse_let_steps(expression)
                    .unwrap_or_default()
                    .into_iter()
                    .map(Into::into)
                    .collect();
                queries.push(QueryEntryOut {
                    id: t.id.get(),
                    name: t.name.clone(),
                    target_kind: "table".to_owned(),
                    is_parameter: false,
                    parameter_type: None,
                    query_group: None,
                    description: t.description.clone(),
                    m_expression: expression.clone(),
                    meta: None,
                    steps,
                });
            }
        }

        for e in &snap.model.expressions {
            if e.kind != ExpressionKind::M {
                continue;
            }
            let meta_rec = e.meta_record();
            let is_param = e.is_parameter();
            let param_type = meta_rec.get("Type").cloned();
            let steps = parse_let_steps(&e.expression)
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect();
            queries.push(QueryEntryOut {
                id: e.id.get(),
                name: e.name.clone(),
                target_kind: "expression".to_owned(),
                is_parameter: is_param,
                parameter_type: param_type,
                query_group: e.query_group.clone(),
                description: e.description.clone(),
                m_expression: e.expression.clone(),
                meta: e.meta.clone(),
                steps,
            });
        }

        Ok(QueryListOut { queries })
    }
}

// ---------------------------------------------------------------------------
// `query.create`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryCreate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryCreateParams {
    pub doc_id: String,
    pub name: String,
    #[serde(default)]
    pub m_expression: Option<String>,
    #[serde(default)]
    pub is_parameter: bool,
    #[serde(default)]
    pub parameter_type: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub query_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryCreateOut {
    pub id: u64,
    pub name: String,
    pub revision: u64,
}

impl Command for QueryCreate {
    type Params = QueryCreateParams;
    type Output = QueryCreateOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.create",
            title: "Create Power Query expression",
            summary: "Creates a new named M query or Power Query parameter as an undoable edit.",
            category: Category::M,
            mutates_document: true,
            examples: &[("Create blank query", r#"{"docId": "d1", "name": "Query1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let _guard = ();

        let default_m = if p.is_parameter {
            let ptype = p.parameter_type.as_deref().unwrap_or("Text");
            format!(
                "\"\" meta [IsParameterQuery=true, Type=\"{ptype}\", IsParameterQueryRequired=true]"
            )
        } else {
            "let\n    Source = \"\"\nin\n    Source".to_owned()
        };
        let full = p.m_expression.as_deref().unwrap_or(&default_m);
        let mut expr = NamedExpression::m(&p.name, full);
        expr.description = p.description;
        expr.query_group = p.query_group;

        let res = entry
            .session()
            .execute_document_command(CreateExpression {
                expression: expr,
                index: None,
            })
            .await?;
        let id = res.events.first().map_or(0, |e| e.id().get());
        Ok(QueryCreateOut {
            id,
            name: p.name,
            revision: res.revision,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.update`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryUpdate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryUpdateParams {
    pub doc_id: String,
    pub name: String,
    pub m_expression: String,
    #[serde(default)]
    pub meta: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub query_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryUpdateOut {
    pub name: String,
    pub revision: u64,
}

impl Command for QueryUpdate {
    type Params = QueryUpdateParams;
    type Output = QueryUpdateOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.update",
            title: "Update Power Query M expression",
            summary: "Updates a table's M partition or a named M expression/parameter as an undoable edit.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Update query",
                r#"{"docId": "d1", "name": "Query1", "mExpression": "42"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let _guard = ();
        let snap = entry.session().revision_snapshot();

        if let Some(expr) = snap
            .model
            .expressions
            .iter()
            .find(|e| names_eq(&e.name, &p.name))
        {
            let res = entry
                .session()
                .execute_document_command(SetExpression {
                    expression: expr.id,
                    text: p.m_expression,
                    meta: p.meta.map(Some),
                    kind: None,
                    description: p.description.map(Some),
                    query_group: p.query_group.map(Some),
                })
                .await?;
            return Ok(QueryUpdateOut {
                name: expr.name.clone(),
                revision: res.revision,
            });
        }

        if let Some(tbl) = snap
            .model
            .tables
            .iter()
            .find(|t| names_eq(&t.name, &p.name))
        {
            let mut next_table = tbl.clone();
            if let Some(first) = next_table.partitions.first_mut() {
                first.source = PartitionSource::M {
                    expression: p.m_expression,
                };
            } else {
                next_table.partitions.push(Partition {
                    name: tbl.name.clone(),
                    mode: PartitionMode::Import,
                    source: PartitionSource::M {
                        expression: p.m_expression,
                    },
                    ..Partition::default()
                });
            }
            let res = entry
                .session()
                .execute_document_command(SetTableDefinition { table: next_table })
                .await?;
            return Ok(QueryUpdateOut {
                name: tbl.name.clone(),
                revision: res.revision,
            });
        }

        Err(OpError::not_found(format!("query '{}' not found", p.name)))
    }
}

// ---------------------------------------------------------------------------
// `query.delete`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryDelete;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryDeleteParams {
    pub doc_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryDeleteOut {
    pub name: String,
    pub revision: u64,
}

impl Command for QueryDelete {
    type Params = QueryDeleteParams;
    type Output = QueryDeleteOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.delete",
            title: "Delete Power Query query",
            summary: "Deletes a named M expression/parameter or M-partitioned table as an undoable edit.",
            category: Category::M,
            mutates_document: true,
            examples: &[("Delete query", r#"{"docId": "d1", "name": "Query1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let _guard = ();
        let snap = entry.session().revision_snapshot();

        if let Some(expr) = snap
            .model
            .expressions
            .iter()
            .find(|e| names_eq(&e.name, &p.name))
        {
            let res = entry
                .session()
                .execute_document_command(DeleteExpression {
                    expression: expr.id,
                })
                .await?;
            return Ok(QueryDeleteOut {
                name: expr.name.clone(),
                revision: res.revision,
            });
        }

        if let Some(tbl) = snap
            .model
            .tables
            .iter()
            .find(|t| names_eq(&t.name, &p.name))
        {
            let res = entry
                .session()
                .execute_document_command(DeleteTable { table: tbl.id })
                .await?;
            return Ok(QueryDeleteOut {
                name: tbl.name.clone(),
                revision: res.revision,
            });
        }

        Err(OpError::not_found(format!("query '{}' not found", p.name)))
    }
}

// ---------------------------------------------------------------------------
// `query.steps`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QuerySteps;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryStepsParams {
    pub m_expression: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryStepsOut {
    pub steps: Vec<QueryStepOut>,
}

impl Command for QuerySteps {
    type Params = QueryStepsParams;
    type Output = QueryStepsOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.steps",
            title: "Parse M query steps",
            summary: "Parses an M expression into its top-level let-steps.",
            category: Category::M,
            examples: &[(
                "Parse steps",
                r#"{"mExpression": "let Source = 1 in Source"}"#,
            )],
            ..BASE
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let steps = parse_let_steps(&p.m_expression)?
            .into_iter()
            .map(Into::into)
            .collect();
        Ok(QueryStepsOut { steps })
    }
}

// ---------------------------------------------------------------------------
// `query.preview`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryPreview;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryPreviewParams {
    pub doc_id: String,
    pub m_expression: String,
    #[serde(default)]
    pub step_name: Option<String>,
    #[serde(default)]
    pub max_rows: Option<usize>,
    #[serde(default)]
    pub include_profiles: bool,
}

impl Command for QueryPreview {
    type Params = QueryPreviewParams;
    type Output = QueryPreviewOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.preview",
            title: "Preview M query or step",
            summary: "Evaluates an M query (or an intermediate let-step) and returns preview rows, schema, and optional column quality/distribution profiles.",
            category: Category::M,
            examples: &[(
                "Preview query",
                r#"{"docId": "d1", "mExpression": "let Source = #table({\"a\"}, {{1}}) in Source"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let shared = shared_queries_from_model(&snap.model);
        let opts = eval_opts_for_entry(ws, &entry);
        let max_rows = p.max_rows.unwrap_or(200).clamp(1, 1_000);
        let include_profiles = p.include_profiles;

        let res = tokio::task::spawn_blocking(move || {
            preview_m_query(
                &p.m_expression,
                &shared,
                p.step_name.as_deref(),
                max_rows,
                include_profiles,
                opts,
            )
        })
        .await??;

        Ok(QueryPreviewOut {
            value_kind: res.value_kind,
            columns: res.columns.into_iter().map(Into::into).collect(),
            rows: res.rows,
            total_rows_seen: res.total_rows_seen,
            truncated: res.truncated,
            profiles: res.profiles.into_iter().map(Into::into).collect(),
            scalar_text: res.scalar_text,
            evaluated_m: res.evaluated_m,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.applyTransform`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryApplyTransform;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryApplyTransformParams {
    pub m_expression: String,
    pub transform: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryApplyTransformOut {
    pub m_expression: String,
    pub steps: Vec<QueryStepOut>,
}

impl Command for QueryApplyTransform {
    type Params = QueryApplyTransformParams;
    type Output = QueryApplyTransformOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.applyTransform",
            title: "Apply Power Query transform step",
            summary: "Applies a structured Power Query transformation (promote headers, filter, sort, group, rename, replace, etc.) to an M expression.",
            category: Category::M,
            examples: &[(
                "Promote headers",
                r#"{"mExpression": "let Source = #table({\"a\"}, {{1}}) in Source", "transform": {"kind": "promoteHeaders"}}"#,
            )],
            ..BASE
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let t: PqTransform = serde_json::from_value(p.transform)
            .map_err(|e| OpError::invalid_params(format!("invalid transform: {e}")))?;
        let next = apply_pq_transform(&p.m_expression, &t)?;
        let steps = parse_let_steps(&next)?
            .into_iter()
            .map(Into::into)
            .collect();
        Ok(QueryApplyTransformOut {
            m_expression: next,
            steps,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.enterData`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryEnterData;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnterDataColumnParam {
    pub name: String,
    #[serde(default)]
    pub data_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryEnterDataParams {
    pub doc_id: String,
    pub table_name: String,
    pub columns: Vec<EnterDataColumnParam>,
    pub rows: Vec<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryEnterDataOut {
    pub table: String,
    pub rows: usize,
    pub m_expression: String,
    pub revision: u64,
}

impl Command for QueryEnterData {
    type Params = QueryEnterDataParams;
    type Output = QueryEnterDataOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.enterData",
            title: "Enter data into a new table",
            summary: "Creates a new model table from inline grid data using Power BI Desktop's compressed Table.FromRows M pattern and loads it into the engine.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Create inline table",
                r#"{"docId": "d1", "tableName": "Regions", "columns": [{"name": "Region", "dataType": "text"}], "rows": [["North"]]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let _guard = ();

        if p.columns.is_empty() {
            return Err(OpError::invalid_params(
                "Enter Data requires at least one column",
            ));
        }

        let json_rows: Vec<Vec<serde_json::Value>> = p
            .rows
            .iter()
            .map(|r| {
                (0..p.columns.len())
                    .map(|i| r.get(i).cloned().unwrap_or(serde_json::Value::Null))
                    .collect()
            })
            .collect();
        let json_bytes = serde_json::to_vec(&json_rows)
            .map_err(|e| OpError::invalid_params(format!("cannot serialize rows: {e}")))?;
        let b64 = compress_deflate_base64(&json_bytes)
            .map_err(|e| OpError::invalid_params(format!("compression failed: {e}")))?;

        let mut model_cols = Vec::with_capacity(p.columns.len());
        let mut type_fields = Vec::with_capacity(p.columns.len());
        let mut cast_pairs = Vec::new();
        for col in &p.columns {
            let dt = parse_data_type(col.data_type.as_deref().unwrap_or("text"));
            model_cols.push(Column {
                name: col.name.clone(),
                data_type: dt.clone(),
                kind: ColumnKind::Data {
                    source_column: col.name.clone(),
                },
                ..Column::default()
            });
            type_fields.push(format!("{} = _t", format_m_ident(&col.name)));
            if dt != DataType::String {
                cast_pairs.push(format!(
                    "{{{}, {}}}",
                    m_string_literal(&col.name),
                    m_type_for_data_type(&dt)
                ));
            }
        }

        let source_step = format!(
            "Table.FromRows(Json.Document(Binary.Decompress(Binary.FromText(\"{b64}\", BinaryEncoding.Base64), Compression.Deflate)), let _t = ((type nullable text) meta [Serialized.Text = true]) in type table [{}])",
            type_fields.join(", ")
        );

        let m_expression = if cast_pairs.is_empty() {
            format!("let\n    Source = {source_step}\nin\n    Source")
        } else {
            format!(
                "let\n    Source = {source_step},\n    #\"Changed Type\" = Table.TransformColumnTypes(Source, {{{}}})\nin\n    #\"Changed Type\"",
                cast_pairs.join(", ")
            )
        };

        let table = Table {
            name: p.table_name.clone(),
            columns: model_cols,
            partitions: vec![Partition {
                name: p.table_name.clone(),
                mode: PartitionMode::Import,
                source: PartitionSource::M {
                    expression: m_expression.clone(),
                },
                ..Partition::default()
            }],
            ..Table::default()
        };

        let res = entry
            .session()
            .execute_document_command(CreateTable { table, index: None })
            .await?;
        let _ = entry
            .refresh_with_mode(
                Some(vec![p.table_name.clone()]),
                RefreshSource::Query,
                RefreshMode::SchemaAndData,
                ctx,
            )
            .await?;
        entry.bump_generation();

        Ok(QueryEnterDataOut {
            table: p.table_name,
            rows: json_rows.len(),
            m_expression,
            revision: res.revision,
        })
    }
}

// ---------------------------------------------------------------------------
// `data.previewLocalSource` & `data.importLocalSource`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct DataPreviewLocalSource;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewLocalSourceParams {
    pub doc_id: String,
    /// `csv`, `excel`, `json`, `xml`, `parquet`, `folder`.
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub max_rows: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NavigatorItemOut {
    pub name: String,
    pub kind: String,
    pub columns: Vec<QueryColumnOut>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub m_expression: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLocalSourceOut {
    pub kind: String,
    pub path: String,
    pub items: Vec<NavigatorItemOut>,
}

fn build_source_m(kind: &str, path: &str, item: Option<&str>) -> Result<String, OpError> {
    let lit = m_string_literal(path);
    match kind.to_ascii_lowercase().as_str() {
        "csv" | "text" => Ok(format!(
            "let\n    Source = Csv.Document(File.Contents({lit}), [Delimiter=\",\", Encoding=65001, QuoteStyle=QuoteStyle.Csv]),\n    #\"Promoted Headers\" = Table.PromoteHeaders(Source, [PromoteAllScalars=true])\nin\n    #\"Promoted Headers\""
        )),
        "json" => Ok(format!(
            "let\n    Source = Json.Document(File.Contents({lit})),\n    #\"Converted to Table\" = if Value.Is(Source, type list) then Table.FromList(Source, Splitter.SplitByNothing(), null, null, ExtraValues.Error) else Record.ToTable(Source)\nin\n    #\"Converted to Table\""
        )),
        "parquet" => Ok(format!(
            "let\n    Source = Parquet.Document(File.Contents({lit}))\nin\n    Source"
        )),
        "folder" => Ok(format!(
            "let\n    Source = Folder.Files({lit})\nin\n    Source"
        )),
        "excel" => {
            let sheet_step = match item {
                Some(s) => format!(
                    "let\n    Source = Excel.Workbook(File.Contents({lit}), null, true),\n    Sheet = Source{{[Item={},Kind=\"Sheet\"]}}[Data],\n    #\"Promoted Headers\" = Table.PromoteHeaders(Sheet, [PromoteAllScalars=true])\nin\n    #\"Promoted Headers\"",
                    m_string_literal(s)
                ),
                None => format!(
                    "let\n    Source = Excel.Workbook(File.Contents({lit}), null, true)\nin\n    Source"
                ),
            };
            Ok(sheet_step)
        }
        "xml" => {
            let xml_step = match item {
                Some(s) => format!(
                    "let\n    Source = Xml.Tables(File.Contents({lit})),\n    Table = Source{{[Name={}]}}[Table]\nin\n    Table",
                    m_string_literal(s)
                ),
                None => {
                    format!("let\n    Source = Xml.Tables(File.Contents({lit}))\nin\n    Source")
                }
            };
            Ok(xml_step)
        }
        other => Err(OpError::invalid_params(format!(
            "unsupported local connector kind '{other}'"
        ))),
    }
}

impl Command for DataPreviewLocalSource {
    type Params = PreviewLocalSourceParams;
    type Output = PreviewLocalSourceOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "data.previewLocalSource",
            title: "Preview local data source (Navigator)",
            summary: "Inspects a local CSV, Excel, JSON, XML, Parquet, or Folder source through PathPolicy and returns Navigator items with preview rows and M queries.",
            category: Category::Data,
            examples: &[(
                "Preview CSV",
                r#"{"docId": "d1", "kind": "csv", "path": "data/sales.csv"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let checked = ws.policy().check_read(Path::new(&p.path))?;
        let path_str = checked.to_string_lossy().into_owned();
        let file_name = checked
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Query")
            .to_owned();
        let max_rows = p.max_rows.unwrap_or(50).clamp(1, 200);
        let opts = eval_opts_for_entry(ws, &entry);
        let shared = IndexMap::new();
        let kind = p.kind.to_ascii_lowercase();

        let items =
            tokio::task::spawn_blocking(move || -> Result<Vec<NavigatorItemOut>, OpError> {
                match kind.as_str() {
                    "excel" => {
                        let catalog_m = build_source_m("excel", &path_str, None)?;
                        let catalog =
                            preview_m_query(&catalog_m, &shared, None, 100, false, opts.clone())?;
                        let mut out = Vec::new();
                        for row in catalog.rows {
                            if let Some(serde_json::Value::String(sheet_name)) = row.first() {
                                let item_m = build_source_m("excel", &path_str, Some(sheet_name))?;
                                let prev = preview_m_query(
                                    &item_m,
                                    &shared,
                                    None,
                                    max_rows,
                                    false,
                                    opts.clone(),
                                )?;
                                out.push(NavigatorItemOut {
                                    name: sheet_name.clone(),
                                    kind: "Sheet".to_owned(),
                                    columns: prev.columns.into_iter().map(Into::into).collect(),
                                    rows: prev.rows,
                                    m_expression: item_m,
                                });
                            }
                        }
                        Ok(out)
                    }
                    "xml" => {
                        let catalog_m = build_source_m("xml", &path_str, None)?;
                        let catalog =
                            preview_m_query(&catalog_m, &shared, None, 100, false, opts.clone())?;
                        let mut out = Vec::new();
                        for row in catalog.rows {
                            if let Some(serde_json::Value::String(tag_name)) = row.first() {
                                let item_m = build_source_m("xml", &path_str, Some(tag_name))?;
                                let prev = preview_m_query(
                                    &item_m,
                                    &shared,
                                    None,
                                    max_rows,
                                    false,
                                    opts.clone(),
                                )?;
                                out.push(NavigatorItemOut {
                                    name: tag_name.clone(),
                                    kind: "Table".to_owned(),
                                    columns: prev.columns.into_iter().map(Into::into).collect(),
                                    rows: prev.rows,
                                    m_expression: item_m,
                                });
                            }
                        }
                        Ok(out)
                    }
                    _ => {
                        let item_m = build_source_m(&kind, &path_str, None)?;
                        let prev = preview_m_query(&item_m, &shared, None, max_rows, false, opts)?;
                        Ok(vec![NavigatorItemOut {
                            name: file_name,
                            kind: kind.clone(),
                            columns: prev.columns.into_iter().map(Into::into).collect(),
                            rows: prev.rows,
                            m_expression: item_m,
                        }])
                    }
                }
            })
            .await??;

        let title = Path::new(&p.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&p.path);
        ws.record_recent_source(&p.kind, &p.path, title, &p.path, None);

        Ok(PreviewLocalSourceOut {
            kind: p.kind,
            path: p.path,
            items,
        })
    }
}

#[derive(Debug)]
pub struct DataImportLocalSource;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportLocalSourceParams {
    pub doc_id: String,
    pub kind: String,
    pub path: String,
    pub table_name: String,
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default)]
    pub m_expression: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportLocalSourceOut {
    pub table: String,
    pub rows: usize,
    pub m_expression: String,
    pub revision: u64,
}

impl Command for DataImportLocalSource {
    type Params = ImportLocalSourceParams;
    type Output = ImportLocalSourceOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "data.importLocalSource",
            title: "Import local data source",
            summary: "Imports a local CSV, Excel, JSON, XML, Parquet, or Folder source into a new model table and loads its data.",
            category: Category::Data,
            mutates_document: true,
            examples: &[(
                "Import CSV",
                r#"{"docId": "d1", "kind": "csv", "path": "data/sales.csv", "tableName": "Sales"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let _guard = ();

        let checked = ws.policy().check_read(Path::new(&p.path))?;
        let path_str = checked.to_string_lossy().into_owned();
        let m_expression = match p.m_expression {
            Some(m) => m,
            None => build_source_m(&p.kind, &path_str, p.item.as_deref())?,
        };

        let opts = eval_opts_for_entry(ws, &entry);
        let m_clone = m_expression.clone();
        let preview = tokio::task::spawn_blocking(move || {
            preview_m_query(&m_clone, &IndexMap::new(), None, 10, false, opts)
        })
        .await??;

        let columns: Vec<Column> = preview
            .columns
            .iter()
            .map(|c| Column {
                name: c.name.clone(),
                data_type: arrow_type_name_to_model(&c.data_type),
                kind: ColumnKind::Data {
                    source_column: c.name.clone(),
                },
                ..Column::default()
            })
            .collect();

        let table = Table {
            name: p.table_name.clone(),
            columns,
            partitions: vec![Partition {
                name: p.table_name.clone(),
                mode: PartitionMode::Import,
                source: PartitionSource::M {
                    expression: m_expression.clone(),
                },
                ..Partition::default()
            }],
            ..Table::default()
        };

        let res = entry
            .session()
            .execute_document_command(CreateTable { table, index: None })
            .await?;
        let report = entry
            .refresh_with_mode(
                Some(vec![p.table_name.clone()]),
                RefreshSource::Query,
                RefreshMode::SchemaAndData,
                ctx,
            )
            .await?;
        entry.bump_generation();

        let rows = report
            .tables
            .iter()
            .find(|t| names_eq(&t.name, &p.table_name))
            .map_or(0, |t| t.rows);

        let title = match &p.item {
            Some(i) => format!("{} ({i})", p.table_name),
            None => p.table_name.clone(),
        };
        ws.record_recent_source(&p.kind, &p.path, &title, &p.path, p.item);

        Ok(ImportLocalSourceOut {
            table: p.table_name,
            rows,
            m_expression,
            revision: res.revision,
        })
    }
}

// ---------------------------------------------------------------------------
// `data.recentSources.*`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct DataRecentSourcesList;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecentSourcesListParams {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentSourcesListOut {
    pub sources: Vec<RecentSourceEntry>,
}

impl Command for DataRecentSourcesList {
    type Params = RecentSourcesListParams;
    type Output = RecentSourcesListOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "data.recentSources.list",
            title: "List recent data sources",
            summary: "Lists up to 15 recently used data sources with UTF-16 truncated titles (100) and tooltips (512).",
            category: Category::Data,
            examples: &[("List recent sources", r#"{}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, _p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        Ok(RecentSourcesListOut {
            sources: ws.recent_sources(),
        })
    }
}

#[derive(Debug)]
pub struct DataRecentSourcesRemove;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecentSourcesRemoveParams {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentSourcesRemoveOut {
    pub removed: bool,
    pub sources: Vec<RecentSourceEntry>,
}

impl Command for DataRecentSourcesRemove {
    type Params = RecentSourcesRemoveParams;
    type Output = RecentSourcesRemoveOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "data.recentSources.remove",
            title: "Remove a recent data source",
            summary: "Removes an entry from the recent data sources list.",
            category: Category::Data,
            examples: &[("Remove source", r#"{"id": "csv::data/sales.csv"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let removed = ws.remove_recent_source(&p.id);
        Ok(RecentSourcesRemoveOut {
            removed,
            sources: ws.recent_sources(),
        })
    }
}

#[derive(Debug)]
pub struct DataRecentSourcesClear;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecentSourcesClearParams {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentSourcesClearOut {
    pub sources: Vec<RecentSourceEntry>,
}

impl Command for DataRecentSourcesClear {
    type Params = RecentSourcesClearParams;
    type Output = RecentSourcesClearOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "data.recentSources.clear",
            title: "Clear recent data sources",
            summary: "Clears all entries from the recent data sources list.",
            category: Category::Data,
            examples: &[("Clear recent sources", r#"{}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, _p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        ws.clear_recent_sources();
        Ok(RecentSourcesClearOut {
            sources: Vec::new(),
        })
    }
}
