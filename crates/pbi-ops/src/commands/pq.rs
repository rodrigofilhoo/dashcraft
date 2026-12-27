//! Power Query Editor, `Enter Data`, Local Connectors (`Get data` + Navigator),
//! and `Recent sources` registry commands.

use std::path::Path;
use std::sync::Arc;

use indexmap::IndexMap;
use pbi_model::command::{
    CreateExpression, CreateQueryGroup, CreateTable, DeleteExpression, DeleteQueryGroup,
    DeleteTable, RenameQueryGroup, SetExpression, SetQueryLoadEnabled, SetTableDefinition,
    SetTableRefreshFlag,
};
use pbi_model::{
    Column, ColumnKind, DataType, ExpressionKind, NamedExpression, Partition, PartitionMode,
    PartitionSource, QueryGroup, Table, names_eq,
};
use pbi_session::pq::{
    AppendSpec, ConditionalClause, ConditionalColumnSpec, FuzzyMergeOptions, IndexColumnSpec,
    MergeJoinKind, MergeSpec, PivotAggregation, PivotSpec, PqColumnInfo, PqColumnProfile, PqStep,
    PqTransform, UnpivotMode, UnpivotSpec, apply_pq_transform, compute_query_dependencies,
    format_m_ident, generate_append_m, generate_conditional_column_m, generate_index_column_m,
    generate_merge_m, generate_pivot_m, generate_unpivot_m, m_string_literal, parse_let_steps,
    preview_m_query,
};
use pbi_session::{
    ColumnExample, EvalOptions, RefreshMode, RefreshSource, compress_deflate_base64,
    infer_column_from_examples,
};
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
pub struct QueryGroupOut {
    pub id: u64,
    pub folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryEntryOut {
    pub id: u64,
    pub name: String,
    /// `table` (M-partitioned table) or `expression` (shared query / parameter).
    pub target_kind: String,
    pub enable_load: bool,
    pub include_in_report_refresh: bool,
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
    #[serde(default)]
    pub groups: Vec<QueryGroupOut>,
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
            if let Some(first_pt) = t.partitions.first()
                && let PartitionSource::M { expression } = &first_pt.source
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
                    enable_load: true,
                    include_in_report_refresh: !t.exclude_from_model_refresh,
                    is_parameter: false,
                    parameter_type: None,
                    query_group: first_pt.query_group.clone(),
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
                enable_load: false,
                include_in_report_refresh: false,
                is_parameter: is_param,
                parameter_type: param_type,
                query_group: e.query_group.clone(),
                description: e.description.clone(),
                m_expression: e.expression.clone(),
                meta: e.meta.clone(),
                steps,
            });
        }

        let groups = snap
            .model
            .query_groups
            .iter()
            .map(|g| QueryGroupOut {
                id: g.id.get(),
                folder: g.folder.clone(),
                description: g.description.clone(),
            })
            .collect();

        Ok(QueryListOut { queries, groups })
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
    /// `csv`, `excel`, `json`, `xml`, `parquet`, `folder`, `pdf`.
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
        "pdf" => {
            let pdf_step = match item {
                Some(s) => format!(
                    "let\n    Source = Pdf.Tables(File.Contents({lit})),\n    Table = Source{{[Id={}]}}[Data]\nin\n    Table",
                    m_string_literal(s)
                ),
                None => {
                    format!("let\n    Source = Pdf.Tables(File.Contents({lit}))\nin\n    Source")
                }
            };
            Ok(pdf_step)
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
            summary: "Inspects a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source through PathPolicy and returns Navigator items with preview rows and M queries.",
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
                    "pdf" => {
                        let catalog_m = build_source_m("pdf", &path_str, None)?;
                        let catalog =
                            preview_m_query(&catalog_m, &shared, None, 100, false, opts.clone())?;
                        let mut out = Vec::new();
                        for row in catalog.rows {
                            let id = row
                                .first()
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_owned();
                            let display_name = row
                                .get(1)
                                .and_then(|v| v.as_str())
                                .unwrap_or(&id)
                                .to_owned();
                            let item_kind = row
                                .get(2)
                                .and_then(|v| v.as_str())
                                .unwrap_or("Table")
                                .to_owned();
                            if id.is_empty() {
                                continue;
                            }
                            let item_m = build_source_m("pdf", &path_str, Some(&id))?;
                            let prev = preview_m_query(
                                &item_m,
                                &shared,
                                None,
                                max_rows,
                                false,
                                opts.clone(),
                            )?;
                            out.push(NavigatorItemOut {
                                name: display_name,
                                kind: item_kind,
                                columns: prev.columns.into_iter().map(Into::into).collect(),
                                rows: prev.rows,
                                m_expression: item_m,
                            });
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
            summary: "Imports a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source into a new model table and loads its data.",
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

// ---------------------------------------------------------------------------
// Helpers for Phase 6 query commands
// ---------------------------------------------------------------------------

fn find_query_m(
    model: &pbi_model::Model,
    name: &str,
) -> Result<(String, Option<String>, Option<String>), OpError> {
    if let Some(expr) = model
        .expressions
        .iter()
        .find(|e| e.kind == ExpressionKind::M && names_eq(&e.name, name))
    {
        return Ok((
            expr.expression.clone(),
            expr.query_group.clone(),
            expr.description.clone(),
        ));
    }
    if let Some(tbl) = model.tables.iter().find(|t| names_eq(&t.name, name))
        && let Some(first_pt) = tbl.partitions.first()
        && let PartitionSource::M { expression } = &first_pt.source
    {
        return Ok((
            expression.clone(),
            first_pt.query_group.clone(),
            tbl.description.clone(),
        ));
    }
    Err(OpError::not_found(format!("query '{name}' not found")))
}

async fn update_query_m(
    entry: &crate::workspace::DocEntry,
    name: &str,
    new_m: String,
) -> Result<u64, OpError> {
    let snap = entry.session().revision_snapshot();
    if let Some(expr) = snap
        .model
        .expressions
        .iter()
        .find(|e| e.kind == ExpressionKind::M && names_eq(&e.name, name))
    {
        let res = entry
            .session()
            .execute_document_command(SetExpression {
                expression: expr.id,
                text: new_m,
                meta: None,
                kind: None,
                description: None,
                query_group: None,
            })
            .await?;
        return Ok(res.revision);
    }
    if let Some(tbl) = snap.model.tables.iter().find(|t| names_eq(&t.name, name)) {
        let mut next_table = tbl.clone();
        if let Some(first) = next_table.partitions.first_mut() {
            first.source = PartitionSource::M { expression: new_m };
        } else {
            next_table.partitions.push(Partition {
                name: tbl.name.clone(),
                mode: PartitionMode::Import,
                source: PartitionSource::M { expression: new_m },
                ..Partition::default()
            });
        }
        let res = entry
            .session()
            .execute_document_command(SetTableDefinition { table: next_table })
            .await?;
        return Ok(res.revision);
    }
    Err(OpError::not_found(format!("query '{name}' not found")))
}

async fn create_m_expression_query(
    entry: &crate::workspace::DocEntry,
    name: &str,
    m_expression: String,
    query_group: Option<String>,
    description: Option<String>,
) -> Result<u64, OpError> {
    let mut expr = NamedExpression::m(name, &m_expression);
    expr.query_group = query_group;
    expr.description = description;
    let res = entry
        .session()
        .execute_document_command(CreateExpression {
            expression: expr,
            index: None,
        })
        .await?;
    Ok(res.revision)
}

fn deserialize_double_option<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

fn normalize_clearable(val: Option<Option<String>>) -> Option<Option<String>> {
    val.map(|inner| inner.and_then(|s| (!s.is_empty()).then_some(s)))
}

// ---------------------------------------------------------------------------
// `query.merge`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryMerge;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum QueryMergeJoinKindParam {
    LeftOuter,
    RightOuter,
    FullOuter,
    Inner,
    LeftAnti,
    RightAnti,
}

impl From<QueryMergeJoinKindParam> for MergeJoinKind {
    fn from(k: QueryMergeJoinKindParam) -> Self {
        match k {
            QueryMergeJoinKindParam::LeftOuter => Self::LeftOuter,
            QueryMergeJoinKindParam::RightOuter => Self::RightOuter,
            QueryMergeJoinKindParam::FullOuter => Self::FullOuter,
            QueryMergeJoinKindParam::Inner => Self::Inner,
            QueryMergeJoinKindParam::LeftAnti => Self::LeftAnti,
            QueryMergeJoinKindParam::RightAnti => Self::RightAnti,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryFuzzyMergeParam {
    #[serde(default)]
    pub threshold: Option<f64>,
    #[serde(default)]
    pub ignore_case: Option<bool>,
    #[serde(default)]
    pub ignore_space: Option<bool>,
    #[serde(default)]
    pub number_of_matches: Option<usize>,
    #[serde(default)]
    pub similarity_column_name: Option<String>,
    #[serde(default)]
    pub culture: Option<String>,
    #[serde(default)]
    pub transformation_table: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryMergeParams {
    pub doc_id: String,
    pub left_query: String,
    pub right_query: String,
    pub left_keys: Vec<String>,
    pub right_keys: Vec<String>,
    pub join_kind: QueryMergeJoinKindParam,
    #[serde(default)]
    pub new_column_name: Option<String>,
    #[serde(default)]
    pub fuzzy: Option<QueryFuzzyMergeParam>,
    #[serde(default)]
    pub as_new_query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryMergeOut {
    pub revision: u64,
    pub query_name: String,
    pub step_name: String,
    pub m_expression: String,
}

impl Command for QueryMerge {
    type Params = QueryMergeParams;
    type Output = QueryMergeOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.merge",
            title: "Merge Power Query queries",
            summary: "Generates Table.NestedJoin or Table.FuzzyNestedJoin across all 6 join kinds, in-place or as a new query.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Merge Orders and Customers",
                r#"{"docId": "d1", "leftQuery": "Orders", "rightQuery": "Customers", "leftKeys": ["CustomerId"], "rightKeys": ["Id"], "joinKind": "leftOuter"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (left_m, _, _) = find_query_m(&snap.model, &p.left_query)?;
        let _ = find_query_m(&snap.model, &p.right_query)?;

        let as_new = p
            .as_new_query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let spec = MergeSpec {
            left_query: p.left_query.clone(),
            right_query: p.right_query,
            left_keys: p.left_keys,
            right_keys: p.right_keys,
            join_kind: p.join_kind.into(),
            new_column_name: p.new_column_name,
            fuzzy: p.fuzzy.map(|f| FuzzyMergeOptions {
                threshold: f.threshold,
                ignore_case: f.ignore_case,
                ignore_space: f.ignore_space,
                number_of_matches: f.number_of_matches,
                similarity_column_name: f.similarity_column_name,
                culture: f.culture,
                transformation_table: f.transformation_table,
            }),
            as_new_query: as_new.is_some(),
        };

        let (step_name, m_expression) = generate_merge_m(Some(&left_m), &spec)?;
        let (query_name, revision) = if let Some(new_name) = as_new {
            let rev = create_m_expression_query(&entry, new_name, m_expression.clone(), None, None)
                .await?;
            (new_name.to_owned(), rev)
        } else {
            let rev = update_query_m(&entry, &p.left_query, m_expression.clone()).await?;
            (p.left_query, rev)
        };

        Ok(QueryMergeOut {
            revision,
            query_name,
            step_name,
            m_expression,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.append`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryAppend;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryAppendParams {
    pub doc_id: String,
    pub queries: Vec<String>,
    #[serde(default)]
    pub as_new_query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryAppendOut {
    pub revision: u64,
    pub query_name: String,
    pub step_name: String,
    pub m_expression: String,
}

impl Command for QueryAppend {
    type Params = QueryAppendParams;
    type Output = QueryAppendOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.append",
            title: "Append Power Query queries",
            summary: "Generates Table.Combine across two or more queries, in-place or as a new query.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Append two queries",
                r#"{"docId": "d1", "queries": ["Sales2025", "Sales2026"], "asNewQuery": "AllSales"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        if p.queries.len() < 2 {
            return Err(OpError::invalid_params(
                "append requires at least two queries",
            ));
        }
        let (first_m, _, _) = find_query_m(&snap.model, &p.queries[0])?;
        for q in p.queries.iter().skip(1) {
            let _ = find_query_m(&snap.model, q)?;
        }

        let as_new = p
            .as_new_query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let spec = AppendSpec {
            queries: p.queries.clone(),
            as_new_query: as_new.is_some(),
        };
        let (step_name, m_expression) = generate_append_m(Some(&first_m), &spec)?;

        let (query_name, revision) = if let Some(new_name) = as_new {
            let rev = create_m_expression_query(&entry, new_name, m_expression.clone(), None, None)
                .await?;
            (new_name.to_owned(), rev)
        } else {
            let primary = &p.queries[0];
            let rev = update_query_m(&entry, primary, m_expression.clone()).await?;
            (primary.clone(), rev)
        };

        Ok(QueryAppendOut {
            revision,
            query_name,
            step_name,
            m_expression,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.pivot`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryPivot;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum QueryPivotAggregationParam {
    Sum,
    Count,
    Min,
    Max,
    Avg,
    Median,
    DontAggregate,
}

impl From<QueryPivotAggregationParam> for PivotAggregation {
    fn from(a: QueryPivotAggregationParam) -> Self {
        match a {
            QueryPivotAggregationParam::Sum => Self::Sum,
            QueryPivotAggregationParam::Count => Self::Count,
            QueryPivotAggregationParam::Min => Self::Min,
            QueryPivotAggregationParam::Max => Self::Max,
            QueryPivotAggregationParam::Avg => Self::Avg,
            QueryPivotAggregationParam::Median => Self::Median,
            QueryPivotAggregationParam::DontAggregate => Self::DontAggregate,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryPivotParams {
    pub doc_id: String,
    pub query: String,
    pub names_column: String,
    pub values_column: String,
    pub aggregation: QueryPivotAggregationParam,
    #[serde(default)]
    pub pivot_values: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryStepMutationOut {
    pub revision: u64,
    pub step_name: String,
    pub m_expression: String,
}

impl Command for QueryPivot {
    type Params = QueryPivotParams;
    type Output = QueryStepMutationOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.pivot",
            title: "Pivot column in Power Query",
            summary: "Appends a Table.Pivot step using the specified names, values, and aggregation function.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Pivot Metric by Value",
                r#"{"docId": "d1", "query": "Sales", "namesColumn": "Metric", "valuesColumn": "Amount", "aggregation": "sum"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (m_text, _, _) = find_query_m(&snap.model, &p.query)?;
        let spec = PivotSpec {
            names_column: p.names_column,
            values_column: p.values_column,
            aggregation: p.aggregation.into(),
            pivot_values: p.pivot_values,
        };
        let (step_name, m_expression) = generate_pivot_m(&m_text, &spec)?;
        let revision = update_query_m(&entry, &p.query, m_expression.clone()).await?;
        Ok(QueryStepMutationOut {
            revision,
            step_name,
            m_expression,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.unpivot`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryUnpivot;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum QueryUnpivotModeParam {
    Selected,
    Other,
    OnlySelected,
}

impl From<QueryUnpivotModeParam> for UnpivotMode {
    fn from(m: QueryUnpivotModeParam) -> Self {
        match m {
            QueryUnpivotModeParam::Selected => Self::Selected,
            QueryUnpivotModeParam::Other => Self::Other,
            QueryUnpivotModeParam::OnlySelected => Self::OnlySelected,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryUnpivotParams {
    pub doc_id: String,
    pub query: String,
    pub mode: QueryUnpivotModeParam,
    pub columns: Vec<String>,
    #[serde(default)]
    pub attribute_name: Option<String>,
    #[serde(default)]
    pub value_name: Option<String>,
}

impl Command for QueryUnpivot {
    type Params = QueryUnpivotParams;
    type Output = QueryStepMutationOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.unpivot",
            title: "Unpivot columns in Power Query",
            summary: "Appends a Table.Unpivot or Table.UnpivotOtherColumns step.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Unpivot other columns",
                r#"{"docId": "d1", "query": "Sales", "mode": "other", "columns": ["Region"], "attributeName": "Year", "valueName": "Revenue"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (m_text, _, _) = find_query_m(&snap.model, &p.query)?;
        let spec = UnpivotSpec {
            mode: p.mode.into(),
            columns: p.columns,
            attribute_name: p.attribute_name,
            value_name: p.value_name,
        };
        let (step_name, m_expression) = generate_unpivot_m(&m_text, &spec)?;
        let revision = update_query_m(&entry, &p.query, m_expression.clone()).await?;
        Ok(QueryStepMutationOut {
            revision,
            step_name,
            m_expression,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.addConditionalColumn`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryAddConditionalColumn;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConditionalClauseParam {
    pub column: String,
    pub operator: String,
    pub value: String,
    #[serde(default)]
    pub value_is_column: bool,
    pub output: String,
    #[serde(default)]
    pub output_is_column: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryAddConditionalColumnParams {
    pub doc_id: String,
    pub query: String,
    pub new_column_name: String,
    pub clauses: Vec<ConditionalClauseParam>,
    pub else_value: String,
    #[serde(default)]
    pub else_is_column: bool,
}

impl Command for QueryAddConditionalColumn {
    type Params = QueryAddConditionalColumnParams;
    type Output = QueryStepMutationOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.addConditionalColumn",
            title: "Add conditional column in Power Query",
            summary: "Appends a Table.AddColumn step with an if/else if/else conditional expression.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Add tier column",
                r#"{"docId": "d1", "query": "Sales", "newColumnName": "Tier", "clauses": [{"column": "Amount", "operator": "greaterThan", "value": "100", "output": "High"}], "elseValue": "Standard"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (m_text, _, _) = find_query_m(&snap.model, &p.query)?;
        let spec = ConditionalColumnSpec {
            new_column_name: p.new_column_name,
            clauses: p
                .clauses
                .into_iter()
                .map(|c| ConditionalClause {
                    column: c.column,
                    operator: c.operator,
                    value: c.value,
                    value_is_column: c.value_is_column,
                    output: c.output,
                    output_is_column: c.output_is_column,
                })
                .collect(),
            else_value: p.else_value,
            else_is_column: p.else_is_column,
        };
        let (step_name, m_expression) = generate_conditional_column_m(&m_text, &spec)?;
        let revision = update_query_m(&entry, &p.query, m_expression.clone()).await?;
        Ok(QueryStepMutationOut {
            revision,
            step_name,
            m_expression,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.addIndexColumn`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryAddIndexColumn;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryAddIndexColumnParams {
    pub doc_id: String,
    pub query: String,
    #[serde(default)]
    pub new_column_name: Option<String>,
    #[serde(default)]
    pub start: Option<i64>,
    #[serde(default)]
    pub increment: Option<i64>,
}

impl Command for QueryAddIndexColumn {
    type Params = QueryAddIndexColumnParams;
    type Output = QueryStepMutationOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.addIndexColumn",
            title: "Add index column in Power Query",
            summary: "Appends a Table.AddIndexColumn step with configurable start and increment.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Add 1-based index",
                r#"{"docId": "d1", "query": "Sales", "newColumnName": "RowId", "start": 1, "increment": 1}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (m_text, _, _) = find_query_m(&snap.model, &p.query)?;
        let spec = IndexColumnSpec {
            new_column_name: p.new_column_name,
            start: p.start.unwrap_or(0),
            increment: p.increment.unwrap_or(1),
        };
        let (step_name, m_expression) = generate_index_column_m(&m_text, &spec)?;
        let revision = update_query_m(&entry, &p.query, m_expression.clone()).await?;
        Ok(QueryStepMutationOut {
            revision,
            step_name,
            m_expression,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.columnFromExamples.infer`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryColumnFromExamplesInfer;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColumnExampleParam {
    pub row_index: usize,
    pub expected: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryColumnFromExamplesInferParams {
    pub doc_id: String,
    pub query: String,
    #[serde(default)]
    pub source_columns: Option<Vec<String>>,
    pub examples: Vec<ColumnExampleParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryColumnFromExamplesInferOut {
    pub inferred_m_expression: String,
    pub preview_values: Vec<Option<String>>,
    pub confidence: f64,
}

impl Command for QueryColumnFromExamplesInfer {
    type Params = QueryColumnFromExamplesInferParams;
    type Output = QueryColumnFromExamplesInferOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.columnFromExamples.infer",
            title: "Infer Column from Examples",
            summary: "Synthesizes an M row expression from user-provided row examples and evaluates it on preview rows.",
            category: Category::M,
            examples: &[(
                "Infer uppercase initials",
                r#"{"docId": "d1", "query": "Customers", "examples": [{"rowIndex": 0, "expected": "ADA"}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (m_text, _, _) = find_query_m(&snap.model, &p.query)?;
        let shared = shared_queries_from_model(&snap.model);
        let opts = eval_opts_for_entry(ws, &entry);
        let examples: Vec<ColumnExample> = p
            .examples
            .into_iter()
            .map(|e| ColumnExample {
                row_index: e.row_index,
                expected: e.expected,
            })
            .collect();
        let src_cols = p.source_columns;

        let res = tokio::task::spawn_blocking(move || {
            infer_column_from_examples(&m_text, &shared, opts, src_cols.as_deref(), &examples)
        })
        .await??;

        Ok(QueryColumnFromExamplesInferOut {
            inferred_m_expression: res.inferred_m_expression,
            preview_values: res.preview_values,
            confidence: res.confidence,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.duplicate` and `query.reference`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryDuplicate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryCloneParams {
    pub doc_id: String,
    pub source_query: String,
    pub new_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryCloneOut {
    pub revision: u64,
    pub query_name: String,
}

impl Command for QueryDuplicate {
    type Params = QueryCloneParams;
    type Output = QueryCloneOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.duplicate",
            title: "Duplicate Power Query query",
            summary: "Creates a new query with an independent copy of the source query's M expression.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Duplicate query",
                r#"{"docId": "d1", "sourceQuery": "Orders", "newName": "OrdersCopy"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (m_text, qg, desc) = find_query_m(&snap.model, &p.source_query)?;
        let revision = create_m_expression_query(&entry, &p.new_name, m_text, qg, desc).await?;
        Ok(QueryCloneOut {
            revision,
            query_name: p.new_name,
        })
    }
}

#[derive(Debug)]
pub struct QueryReference;

impl Command for QueryReference {
    type Params = QueryCloneParams;
    type Output = QueryCloneOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.reference",
            title: "Reference Power Query query",
            summary: "Creates a new query whose Source step references the source query.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Reference query",
                r#"{"docId": "d1", "sourceQuery": "Orders", "newName": "OrdersSummary"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let (_, qg, _) = find_query_m(&snap.model, &p.source_query)?;
        let ref_m = format!(
            "let\n    Source = {}\nin\n    Source",
            format_m_ident(&p.source_query)
        );
        let revision = create_m_expression_query(&entry, &p.new_name, ref_m, qg, None).await?;
        Ok(QueryCloneOut {
            revision,
            query_name: p.new_name,
        })
    }
}

// ---------------------------------------------------------------------------
// `query.setProperties`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QuerySetProperties;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuerySetPropertiesParams {
    pub doc_id: String,
    pub query: String,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub query_group: Option<Option<String>>,
    #[serde(default)]
    pub enable_load: Option<bool>,
    #[serde(default)]
    pub include_in_report_refresh: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub description: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QuerySetPropertiesOut {
    pub revision: u64,
    pub query_name: String,
    pub target_kind: String,
    pub enable_load: bool,
    pub include_in_report_refresh: bool,
}

impl Command for QuerySetProperties {
    type Params = QuerySetPropertiesParams;
    type Output = QuerySetPropertiesOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.setProperties",
            title: "Set Power Query properties",
            summary: "Updates queryGroup, description, enableLoad (Table <-> NamedExpression), and includeInReportRefresh.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Disable load and set group",
                r#"{"docId": "d1", "query": "Staging", "enableLoad": false, "queryGroup": "Staging"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let query_group = normalize_clearable(p.query_group);
        let description = normalize_clearable(p.description);

        let snap = entry.session().revision_snapshot();
        let is_table = snap
            .model
            .tables
            .iter()
            .any(|t| names_eq(&t.name, &p.query));
        let is_expr = snap
            .model
            .expressions
            .iter()
            .any(|e| e.kind == ExpressionKind::M && names_eq(&e.name, &p.query));
        if !is_table && !is_expr {
            return Err(OpError::not_found(format!("query '{}' not found", p.query)));
        }

        let mut revision = snap.revision;

        if let Some(enable) = p.enable_load {
            if enable && !is_table {
                let expr = snap
                    .model
                    .expressions
                    .iter()
                    .find(|e| e.kind == ExpressionKind::M && names_eq(&e.name, &p.query))
                    .ok_or_else(|| OpError::not_found(format!("query '{}' not found", p.query)))?;
                let shared = shared_queries_from_model(&snap.model);
                let opts = eval_opts_for_entry(ws, &entry);
                let full_m = NamedExpression::full_expression(expr);
                let cols = tokio::task::spawn_blocking(move || {
                    preview_m_query(&full_m, &shared, None, 100, false, opts)
                })
                .await
                .ok()
                .and_then(Result::ok)
                .map(|prev| {
                    prev.columns
                        .into_iter()
                        .map(|c| Column::data(c.name, arrow_type_name_to_model(&c.data_type)))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
                let res = entry
                    .session()
                    .execute_document_command(SetQueryLoadEnabled {
                        target: expr.id,
                        enable: true,
                        columns: cols,
                    })
                    .await?;
                revision = res.revision;
            } else if !enable && is_table {
                let tbl = snap
                    .model
                    .tables
                    .iter()
                    .find(|t| names_eq(&t.name, &p.query))
                    .ok_or_else(|| OpError::not_found(format!("query '{}' not found", p.query)))?;
                let res = entry
                    .session()
                    .execute_document_command(SetQueryLoadEnabled {
                        target: tbl.id,
                        enable: false,
                        columns: Vec::new(),
                    })
                    .await?;
                revision = res.revision;
            }
        }

        let snap = entry.session().revision_snapshot();
        if let Some(tbl) = snap
            .model
            .tables
            .iter()
            .find(|t| names_eq(&t.name, &p.query))
        {
            if let Some(inc) = p.include_in_report_refresh {
                let res = entry
                    .session()
                    .execute_document_command(SetTableRefreshFlag {
                        table: tbl.id,
                        exclude_from_model_refresh: !inc,
                    })
                    .await?;
                revision = res.revision;
            }
            if query_group.is_some() || description.is_some() {
                let snap = entry.session().revision_snapshot();
                let tbl = snap
                    .model
                    .tables
                    .iter()
                    .find(|t| names_eq(&t.name, &p.query))
                    .ok_or_else(|| OpError::not_found(format!("query '{}' not found", p.query)))?;
                let mut next_table = tbl.clone();
                if let Some(qg) = query_group
                    && let Some(first) = next_table.partitions.first_mut()
                {
                    first.query_group = qg;
                }
                if let Some(desc) = description {
                    next_table.description = desc;
                }
                let res = entry
                    .session()
                    .execute_document_command(SetTableDefinition { table: next_table })
                    .await?;
                revision = res.revision;
            }
        } else if let Some(expr) = snap
            .model
            .expressions
            .iter()
            .find(|e| e.kind == ExpressionKind::M && names_eq(&e.name, &p.query))
            && (query_group.is_some() || description.is_some())
        {
            let res = entry
                .session()
                .execute_document_command(SetExpression {
                    expression: expr.id,
                    text: expr.expression.clone(),
                    meta: None,
                    kind: None,
                    description,
                    query_group,
                })
                .await?;
            revision = res.revision;
        }

        let final_snap = entry.session().revision_snapshot();
        if let Some(tbl) = final_snap
            .model
            .tables
            .iter()
            .find(|t| names_eq(&t.name, &p.query))
        {
            Ok(QuerySetPropertiesOut {
                revision,
                query_name: tbl.name.clone(),
                target_kind: "table".to_owned(),
                enable_load: true,
                include_in_report_refresh: !tbl.exclude_from_model_refresh,
            })
        } else {
            Ok(QuerySetPropertiesOut {
                revision,
                query_name: p.query,
                target_kind: "expression".to_owned(),
                enable_load: false,
                include_in_report_refresh: false,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// `query.group.manage`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryGroupManage;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum QueryGroupAction {
    Create,
    Rename,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryGroupManageParams {
    pub doc_id: String,
    pub action: QueryGroupAction,
    pub folder: String,
    #[serde(default)]
    pub new_folder: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryGroupManageOut {
    pub revision: u64,
    pub groups: Vec<QueryGroupOut>,
}

impl Command for QueryGroupManage {
    type Params = QueryGroupManageParams;
    type Output = QueryGroupManageOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.group.manage",
            title: "Manage Power Query groups",
            summary: "Creates, renames, or deletes a Power Query group folder.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Create query group",
                r#"{"docId": "d1", "action": "create", "folder": "Staging"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();

        let revision = match p.action {
            QueryGroupAction::Create => {
                let g = QueryGroup {
                    folder: p.folder,
                    description: p.description,
                    ..QueryGroup::default()
                };
                entry
                    .session()
                    .execute_document_command(CreateQueryGroup {
                        group: g,
                        index: None,
                    })
                    .await?
                    .revision
            }
            QueryGroupAction::Rename => {
                let new_folder = p
                    .new_folder
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| OpError::invalid_params("rename requires 'newFolder'"))?;
                let g = snap.model.query_group(&p.folder).ok_or_else(|| {
                    OpError::not_found(format!("query group '{}' not found", p.folder))
                })?;
                entry
                    .session()
                    .execute_document_command(RenameQueryGroup {
                        group: g.id,
                        new_folder,
                    })
                    .await?
                    .revision
            }
            QueryGroupAction::Delete => {
                let g = snap.model.query_group(&p.folder).ok_or_else(|| {
                    OpError::not_found(format!("query group '{}' not found", p.folder))
                })?;
                entry
                    .session()
                    .execute_document_command(DeleteQueryGroup { group: g.id })
                    .await?
                    .revision
            }
        };

        let after = entry.session().revision_snapshot();
        let groups = after
            .model
            .query_groups
            .iter()
            .map(|g| QueryGroupOut {
                id: g.id.get(),
                folder: g.folder.clone(),
                description: g.description.clone(),
            })
            .collect();

        Ok(QueryGroupManageOut { revision, groups })
    }
}

// ---------------------------------------------------------------------------
// `query.dependencies`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryDependenciesCmd;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryDependenciesParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryDepNodeOut {
    pub id: String,
    pub kind: String,
    pub load_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryDepEdgeOut {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryDependenciesOut {
    pub nodes: Vec<QueryDepNodeOut>,
    pub edges: Vec<QueryDepEdgeOut>,
}

impl Command for QueryDependenciesCmd {
    type Params = QueryDependenciesParams;
    type Output = QueryDependenciesOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.dependencies",
            title: "Compute Power Query dependency graph",
            summary: "Returns the dependency graph across M tables, shared expressions, parameters, functions, and external data sources.",
            category: Category::M,
            examples: &[("Get query dependencies", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        let deps = compute_query_dependencies(&snap.model);
        Ok(QueryDependenciesOut {
            nodes: deps
                .nodes
                .into_iter()
                .map(|n| QueryDepNodeOut {
                    id: n.id,
                    kind: n.kind,
                    load_enabled: n.load_enabled,
                    query_group: n.query_group,
                    source_kind: n.source_kind,
                    source_path: n.source_path,
                })
                .collect(),
            edges: deps
                .edges
                .into_iter()
                .map(|e| QueryDepEdgeOut {
                    from: e.from,
                    to: e.to,
                })
                .collect(),
        })
    }
}

// ---------------------------------------------------------------------------
// `query.privacy.list` and `query.privacy.set`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryPrivacyList;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryPrivacyListParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySourceOut {
    pub source_key: String,
    pub kind: String,
    pub display_name: String,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryPrivacyOut {
    pub revision: u64,
    pub global_mode: String,
    pub sources: Vec<PrivacySourceOut>,
}

fn build_privacy_out(
    entry: &crate::workspace::DocEntry,
    model: &pbi_model::Model,
    revision: u64,
) -> QueryPrivacyOut {
    let state = entry.privacy_state();
    let deps = compute_query_dependencies(model);
    let mut seen = std::collections::BTreeSet::new();
    let mut sources = Vec::new();

    for n in deps.nodes {
        if n.kind == "dataSource" && seen.insert(n.id.clone()) {
            let level = state
                .levels
                .get(&n.id)
                .cloned()
                .unwrap_or_else(|| "none".to_owned());
            sources.push(PrivacySourceOut {
                source_key: n.id.clone(),
                kind: n.source_kind.unwrap_or_else(|| "unknown".to_owned()),
                display_name: n.source_path.unwrap_or(n.id),
                level,
            });
        }
    }

    for (k, lvl) in state.levels {
        if seen.insert(k.clone()) {
            let kind = k.split(':').next().unwrap_or("custom").to_owned();
            sources.push(PrivacySourceOut {
                source_key: k.clone(),
                kind,
                display_name: k,
                level: lvl,
            });
        }
    }

    QueryPrivacyOut {
        revision,
        global_mode: state.global_mode,
        sources,
    }
}

impl Command for QueryPrivacyList {
    type Params = QueryPrivacyListParams;
    type Output = QueryPrivacyOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.privacy.list",
            title: "List data source privacy levels",
            summary: "Lists detected data sources, their configured privacy levels, and the global Formula Firewall mode.",
            category: Category::M,
            examples: &[("List privacy settings", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let snap = entry.session().revision_snapshot();
        Ok(build_privacy_out(&entry, &snap.model, snap.revision))
    }
}

#[derive(Debug)]
pub struct QueryPrivacySet;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryPrivacySetParams {
    pub doc_id: String,
    #[serde(default)]
    pub source_key: Option<String>,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub global_mode: Option<String>,
}

impl Command for QueryPrivacySet {
    type Params = QueryPrivacySetParams;
    type Output = QueryPrivacyOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.privacy.set",
            title: "Set data source privacy level",
            summary: "Updates a data source's privacy level (none/public/organizational/private) or the global Formula Firewall mode.",
            category: Category::M,
            examples: &[(
                "Set privacy level",
                r#"{"docId": "d1", "sourceKey": "file:data/sales.csv", "level": "organizational"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        if let Some(gm) = p.global_mode {
            match gm.as_str() {
                "disabled" | "usePackage" | "enabled" => entry.set_privacy_global_mode(gm),
                other => {
                    return Err(OpError::invalid_params(format!(
                        "invalid globalMode '{other}' (expected disabled, usePackage, or enabled)"
                    )));
                }
            }
        }
        if let Some(key) = p.source_key {
            let lvl = p
                .level
                .ok_or_else(|| OpError::invalid_params("setting 'sourceKey' requires 'level'"))?;
            match lvl.as_str() {
                "none" | "public" | "organizational" | "private" => {
                    entry.set_privacy_level(key, lvl);
                }
                other => {
                    return Err(OpError::invalid_params(format!(
                        "invalid privacy level '{other}' (expected none, public, organizational, or private)"
                    )));
                }
            }
        }
        let snap = entry.session().revision_snapshot();
        Ok(build_privacy_out(&entry, &snap.model, snap.revision))
    }
}

// ---------------------------------------------------------------------------
// `query.errors.list`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryErrorsList;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryErrorsListParams {
    pub doc_id: String,
    #[serde(default)]
    pub query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CellLoadErrorOut {
    pub row_index: usize,
    pub column: String,
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TableLoadErrorsOut {
    pub table: String,
    pub error_row_count: usize,
    pub sample_errors: Vec<CellLoadErrorOut>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryErrorsListOut {
    pub tables: Vec<TableLoadErrorsOut>,
}

impl Command for QueryErrorsList {
    type Params = QueryErrorsListParams;
    type Output = QueryErrorsListOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.errors.list",
            title: "List Power Query cell load errors",
            summary: "Returns cell-level errors recorded as NULL during the last refresh.",
            category: Category::M,
            examples: &[("List all load errors", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        let report = entry.session().load_errors(p.query.as_deref());
        Ok(QueryErrorsListOut {
            tables: report
                .tables
                .into_iter()
                .map(|t| TableLoadErrorsOut {
                    table: t.table,
                    error_row_count: t.error_row_count,
                    sample_errors: t
                        .sample_errors
                        .into_iter()
                        .map(|e| CellLoadErrorOut {
                            row_index: e.row_index,
                            column: e.column,
                            reason: e.reason,
                            message: e.message,
                        })
                        .collect(),
                })
                .collect(),
        })
    }
}

// ---------------------------------------------------------------------------
// `query.closeAndApply`
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct QueryCloseAndApply;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryCloseAndApplyParams {
    pub doc_id: String,
    pub apply_changes: bool,
    #[serde(default)]
    pub snapshot_revision: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CloseAndApplyTableErrorOut {
    pub table: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryCloseAndApplyOut {
    pub revision: u64,
    pub refreshed_tables: Vec<String>,
    pub total_error_rows: usize,
    pub errors: Vec<CloseAndApplyTableErrorOut>,
}

impl Command for QueryCloseAndApply {
    type Params = QueryCloseAndApplyParams;
    type Output = QueryCloseAndApplyOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.closeAndApply",
            title: "Close and apply Power Query changes",
            summary: "Applies Power Query edits by refreshing loaded tables, or rolls back to snapshotRevision when applyChanges is false.",
            category: Category::M,
            mutates_document: true,
            examples: &[(
                "Apply and refresh",
                r#"{"docId": "d1", "applyChanges": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &p.doc_id)?;
        if !p.apply_changes {
            if let Some(target_rev) = p.snapshot_revision {
                let steps = entry
                    .session()
                    .revision_snapshot()
                    .revision
                    .saturating_sub(target_rev);
                for _ in 0..steps {
                    if !entry.session().can_undo_document_command() {
                        break;
                    }
                    entry.session().undo_document_command().await?;
                }
            }
            return Ok(QueryCloseAndApplyOut {
                revision: entry.session().revision_snapshot().revision,
                refreshed_tables: Vec::new(),
                total_error_rows: 0,
                errors: Vec::new(),
            });
        }

        let source = entry.options().source;
        let report = entry.refresh(None, source, ctx).await?;
        let mut refreshed_tables = Vec::new();
        let mut total_error_rows = 0usize;
        let mut errors = Vec::new();

        for t in report.tables {
            total_error_rows += t.error_rows;
            match t.status {
                pbi_session::TableStatus::Ok => {
                    refreshed_tables.push(t.name);
                }
                pbi_session::TableStatus::Error { message, .. } => {
                    errors.push(CloseAndApplyTableErrorOut {
                        table: t.name,
                        message,
                    });
                }
                pbi_session::TableStatus::Skipped { .. } => {}
            }
        }

        Ok(QueryCloseAndApplyOut {
            revision: entry.session().revision_snapshot().revision,
            refreshed_tables,
            total_error_rows,
            errors,
        })
    }
}
