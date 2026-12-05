//! Report authoring commands: pages, visual creation (59 types, buttons,
//! shapes, images, `.pbiviz` metadata, script/Power Platform placeholders),
//! field projections/buckets, and themes (`CY26SU08` + 23 built-ins).

use std::collections::HashMap;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use pbi_model::{
    AddResourceItem, AddVisuals, AggregationFunction, CreatePage, DeletePage, DuplicatePage,
    FieldExpr, ObjectId, Page, Position, Projection, RenamePage, ReorderPages, ResourceItem,
    ResourcePackage, ResourceRef, SetPageVisibility, SetReportTheme, SetVisualProjections,
    SetVisualType, ThemeRef, Visual, VisualKind,
};
use pbi_render::catalog::{RoleKind, all_visual_capabilities, visual_capability};
use pbi_render::themes_builtin::{BASE_THEME_CY26SU08, BUILT_IN_THEMES, find_builtin_theme};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit::DocumentEditOut;
use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::files::{check_output, write_bytes};
use crate::resolve;
use crate::workspace::Workspace;

/// Aggregation function for column projections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AggregationParam {
    Sum,
    Avg,
    DistinctCount,
    Min,
    Max,
    CountNonNull,
    Median,
    StdDev,
    Var,
}

impl From<AggregationParam> for AggregationFunction {
    fn from(a: AggregationParam) -> Self {
        match a {
            AggregationParam::Sum => AggregationFunction::Sum,
            AggregationParam::Avg => AggregationFunction::Avg,
            AggregationParam::DistinctCount => AggregationFunction::DistinctCount,
            AggregationParam::Min => AggregationFunction::Min,
            AggregationParam::Max => AggregationFunction::Max,
            AggregationParam::CountNonNull => AggregationFunction::CountNonNull,
            AggregationParam::Median => AggregationFunction::Median,
            AggregationParam::StdDev => AggregationFunction::StdDev,
            AggregationParam::Var => AggregationFunction::Var,
        }
    }
}

fn agg_fn_label(agg: AggregationFunction) -> &'static str {
    match agg {
        AggregationFunction::Sum => "Sum",
        AggregationFunction::Avg => "Avg",
        AggregationFunction::DistinctCount => "DistinctCount",
        AggregationFunction::Min => "Min",
        AggregationFunction::Max => "Max",
        AggregationFunction::CountNonNull => "CountNonNull",
        AggregationFunction::Median => "Median",
        AggregationFunction::StdDev => "StdDev",
        AggregationFunction::Var => "Var",
        AggregationFunction::Unknown(_) => "Count",
    }
}

fn mapping_kind_str(kind: pbi_render::catalog::DataMappingKind) -> String {
    match kind {
        pbi_render::catalog::DataMappingKind::Categorical => "categorical".to_owned(),
        pbi_render::catalog::DataMappingKind::Matrix => "matrix".to_owned(),
        pbi_render::catalog::DataMappingKind::Table => "table".to_owned(),
        pbi_render::catalog::DataMappingKind::Single => "single".to_owned(),
        pbi_render::catalog::DataMappingKind::ScriptResult => "scriptResult".to_owned(),
    }
}

const MAX_THEME_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_IMAGE_FILE_BYTES: u64 = 16 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn resolve_page_target(
    session: &pbi_session::Session,
    report: Option<&str>,
    page: Option<&str>,
    page_id: Option<u64>,
) -> Result<(usize, Page), OpError> {
    let ri = resolve::report_index(session, report)?;
    let rep = resolve::report_at(session, ri)?;
    if let Some(pid) = page_id {
        let found = rep
            .pages
            .iter()
            .find(|p| p.id.get() == pid)
            .cloned()
            .ok_or_else(|| OpError::not_found(format!("no page with id {pid}")))?;
        return Ok((ri, found));
    }
    let pi = resolve::page_index(&rep, page)?;
    let found = rep
        .pages
        .get(pi)
        .cloned()
        .ok_or_else(|| OpError::not_found("no such page"))?;
    Ok((ri, found))
}

fn resolve_visual_target(
    session: &pbi_session::Session,
    report: Option<&str>,
    page: Option<&str>,
    visual: Option<&str>,
    visual_id: Option<u64>,
) -> Result<(Page, Visual), OpError> {
    let ri = resolve::report_index(session, report)?;
    let rep = resolve::report_at(session, ri)?;
    if let Some(vid) = visual_id {
        for p in &rep.pages {
            if let Some(v) = p.visuals.iter().find(|v| v.id.get() == vid) {
                return Ok((p.clone(), v.clone()));
            }
        }
        return Err(OpError::not_found(format!("no visual with id {vid}")));
    }
    let pi = resolve::page_index(&rep, page)?;
    let pg = rep
        .pages
        .get(pi)
        .ok_or_else(|| OpError::not_found("no such page"))?;
    let vname = visual.ok_or_else(|| OpError::invalid_params("give visual or visualId"))?;
    let found = resolve::visual(pg, vname)?.clone();
    Ok((pg.clone(), found))
}

fn unique_visual_name(page: &Page) -> String {
    let mut n = page.visuals.len() + 1;
    loop {
        let candidate = format!("visual_{n:04}");
        if !page.visuals.iter().any(|v| v.name == candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn next_z_order(page: &Page) -> f64 {
    page.visuals
        .iter()
        .map(|v| v.position.z)
        .fold(0.0_f64, f64::max)
        + 1000.0
}

fn default_visual_size(visual_type: &str) -> (f64, f64) {
    match visual_type {
        "card" | "cardVisual" | "kpi" => (240.0, 140.0),
        "slicer" | "advancedSlicerVisual" | "listSlicer" | "textSlicer" | "filterSlicer" => {
            (220.0, 260.0)
        }
        "textbox" => (320.0, 120.0),
        "actionButton" => (140.0, 44.0),
        "pageNavigator" | "bookmarkNavigator" => (480.0, 48.0),
        "shape" | "basicShape" => (180.0, 140.0),
        _ => (420.0, 280.0),
    }
}

fn build_projection(
    session: &pbi_session::Session,
    role_kind: RoleKind,
    table: &str,
    field: &str,
    is_measure_hint: Option<bool>,
    aggregation: Option<AggregationFunction>,
    display_name: Option<String>,
) -> Result<(Projection, bool, Option<String>), OpError> {
    let model = session.model();
    let tbl = model
        .table(table)
        .ok_or_else(|| OpError::not_found(format!("no table '{table}'")))?;

    if let Some(m) = tbl.measure(field) {
        let _ = is_measure_hint;
        let query_ref = format!("{}.{}", tbl.name, m.name);
        let proj = Projection {
            role: String::new(),
            field: FieldExpr::Measure {
                entity: tbl.name.clone(),
                property: m.name.clone(),
            },
            query_ref: query_ref.clone(),
            native_query_ref: Some(m.name.clone()),
            display_name,
            active: Some(true),
            extra: Default::default(),
        };
        return Ok((proj, true, None));
    }

    if let Some(col) = tbl.column(field) {
        let dt_name = format!("{:?}", col.data_type);
        let is_numeric = matches!(
            col.data_type,
            pbi_model::DataType::Int64 | pbi_model::DataType::Double | pbi_model::DataType::Decimal
        );
        let effective_agg = match aggregation {
            Some(a) => Some(a),
            None if role_kind == RoleKind::Measure => {
                if is_numeric {
                    Some(AggregationFunction::Sum)
                } else {
                    Some(AggregationFunction::CountNonNull)
                }
            }
            None => None,
        };

        let (expr, query_ref, native_ref) = if let Some(agg) = effective_agg {
            let fn_name = agg_fn_label(agg);
            let qref = format!("{fn_name}({}.{})", tbl.name, col.name);
            let nref = format!("{fn_name} of {}", col.name);
            (
                FieldExpr::Aggregation {
                    expr: Box::new(FieldExpr::Column {
                        entity: tbl.name.clone(),
                        property: col.name.clone(),
                    }),
                    function: agg,
                },
                qref,
                nref,
            )
        } else {
            let qref = format!("{}.{}", tbl.name, col.name);
            (
                FieldExpr::Column {
                    entity: tbl.name.clone(),
                    property: col.name.clone(),
                },
                qref,
                col.name.clone(),
            )
        };

        let proj = Projection {
            role: String::new(),
            field: expr,
            query_ref,
            native_query_ref: Some(native_ref),
            display_name,
            active: Some(true),
            extra: Default::default(),
        };
        return Ok((proj, false, Some(dt_name)));
    }

    Err(OpError::not_found(format!(
        "no column or measure '{field}' in table '{}'",
        tbl.name
    )))
}

fn role_counts(projections: &[Projection]) -> HashMap<&str, usize> {
    let mut map = HashMap::new();
    for p in projections {
        *map.entry(p.role.as_str()).or_insert(0) += 1;
    }
    map
}

// ---------------------------------------------------------------------------
// Page commands
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PageEditOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub page_id: u64,
    pub page_name: String,
    pub display_name: String,
}

/// `report.page.create`.
#[derive(Debug)]
pub struct ReportPageCreate;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCreateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub index: Option<usize>,
}

impl Command for ReportPageCreate {
    type Params = PageCreateParams;
    type Output = PageEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.create",
            title: "Create report page",
            summary: "Adds a new blank page to a report as an undoable edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create a blank page",
                r#"{"docId": "d1", "displayName": "Summary"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let default_name = format!("Page {}", rep.pages.len() + 1);
        let requested = params
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&default_name)
            .to_owned();

        let result = session
            .execute_document_command(CreatePage {
                report: rep.id,
                display_name: requested,
                width: params.width,
                height: params.height,
                index: params.index,
            })
            .await?;

        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        let new_id = edit.changed_object_ids.first().copied().unwrap_or(0);
        let updated_rep = resolve::report_at(session, ri)?;
        let created = updated_rep
            .pages
            .iter()
            .find(|p| p.id.get() == new_id)
            .ok_or_else(|| OpError::internal("created page missing"))?;

        Ok(PageEditOut {
            edit,
            page_id: created.id.get(),
            page_name: created.name.clone(),
            display_name: created.display_name.clone(),
        })
    }
}

/// `report.page.duplicate`.
#[derive(Debug)]
pub struct ReportPageDuplicate;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDuplicateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub display_name: Option<String>,
}

impl Command for ReportPageDuplicate {
    type Params = PageDuplicateParams;
    type Output = PageEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.duplicate",
            title: "Duplicate report page",
            summary: "Duplicates an existing report page and all its visuals.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Duplicate the first page",
                r#"{"docId": "d1", "page": "1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, target_page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;

        let result = session
            .execute_document_command(DuplicatePage {
                page: target_page.id,
                display_name: params.display_name,
            })
            .await?;

        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        let new_id = edit.changed_object_ids.first().copied().unwrap_or(0);
        let updated_rep = resolve::report_at(session, ri)?;
        let created = updated_rep
            .pages
            .iter()
            .find(|p| p.id.get() == new_id)
            .ok_or_else(|| OpError::internal("duplicated page missing"))?;

        Ok(PageEditOut {
            edit,
            page_id: created.id.get(),
            page_name: created.name.clone(),
            display_name: created.display_name.clone(),
        })
    }
}

/// `report.page.rename`.
#[derive(Debug)]
pub struct ReportPageRename;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRenameParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    pub display_name: String,
}

impl Command for ReportPageRename {
    type Params = PageRenameParams;
    type Output = PageEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.rename",
            title: "Rename report page",
            summary: "Renames a report page's display name.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Rename page 1",
                r#"{"docId": "d1", "page": "1", "displayName": "Overview"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, target_page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;

        let result = session
            .execute_document_command(RenamePage {
                page: target_page.id,
                display_name: params.display_name,
            })
            .await?;

        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        let updated_rep = resolve::report_at(session, ri)?;
        let updated = updated_rep
            .pages
            .iter()
            .find(|p| p.id == target_page.id)
            .ok_or_else(|| OpError::internal("renamed page missing"))?;

        Ok(PageEditOut {
            edit,
            page_id: updated.id.get(),
            page_name: updated.name.clone(),
            display_name: updated.display_name.clone(),
        })
    }
}

/// `report.page.delete`.
#[derive(Debug)]
pub struct ReportPageDelete;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDeleteParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
}

impl Command for ReportPageDelete {
    type Params = PageDeleteParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.delete",
            title: "Delete report page",
            summary: "Deletes a report page (refuses to delete the last remaining page).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[("Delete page 2", r#"{"docId": "d1", "page": "2"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;

        let result = session
            .execute_document_command(DeletePage {
                page: target_page.id,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

/// `report.page.reorder`.
#[derive(Debug)]
pub struct ReportPageReorder;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReorderParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub page_order: Vec<u64>,
}

impl Command for ReportPageReorder {
    type Params = PageReorderParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.reorder",
            title: "Reorder report pages",
            summary: "Reorders pages in a report using a full permutation of page IDs.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[("Reorder pages", r#"{"docId": "d1", "pageOrder": [2, 1]}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let order = params
            .page_order
            .into_iter()
            .map(|pid| {
                rep.pages
                    .iter()
                    .find(|p| p.id.get() == pid)
                    .map(|p| p.id)
                    .ok_or_else(|| OpError::not_found(format!("no page with id {pid}")))
            })
            .collect::<Result<Vec<ObjectId>, OpError>>()?;
        let result = session
            .execute_document_command(ReorderPages {
                report: rep.id,
                page_order: order,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

/// `report.page.setVisibility`.
#[derive(Debug)]
pub struct ReportPageSetVisibility;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetVisibilityParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    pub hidden: bool,
}

impl Command for ReportPageSetVisibility {
    type Params = PageSetVisibilityParams;
    type Output = PageEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.setVisibility",
            title: "Set page visibility",
            summary: "Shows or hides a report page in reading view.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Hide page 2",
                r#"{"docId": "d1", "page": "2", "hidden": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, target_page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;

        let result = session
            .execute_document_command(SetPageVisibility {
                page: target_page.id,
                is_hidden: params.hidden,
            })
            .await?;
        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        let updated_rep = resolve::report_at(session, ri)?;
        let updated = updated_rep
            .pages
            .iter()
            .find(|p| p.id == target_page.id)
            .ok_or_else(|| OpError::internal("page missing"))?;

        Ok(PageEditOut {
            edit,
            page_id: updated.id.get(),
            page_name: updated.name.clone(),
            display_name: updated.display_name.clone(),
        })
    }
}

// ---------------------------------------------------------------------------
// Visual creation, capabilities, resources, projections, type switching
// ---------------------------------------------------------------------------

/// `report.visual.capabilities`.
#[derive(Debug)]
pub struct ReportVisualCapabilities;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualCapabilitiesParams {
    #[serde(default)]
    pub visual_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualCapabilitiesOut {
    pub visuals: Value,
}

impl Command for ReportVisualCapabilities {
    type Params = VisualCapabilitiesParams;
    type Output = VisualCapabilitiesOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.capabilities",
            title: "List visual capabilities",
            summary: "Returns typed dataRoles, conditions, mappings, and flags for built-in visuals.",
            category: Category::Inspect,
            examples: &[(
                "Inspect clusteredBarChart capabilities",
                r#"{"visualType": "clusteredBarChart"}"#,
            )],
            ..BASE
        }
    }

    async fn run(
        _ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        if let Some(vt) = params.visual_type.as_deref() {
            let cap = visual_capability(vt)
                .ok_or_else(|| OpError::not_found(format!("unknown visual type '{vt}'")))?;
            let v = serde_json::to_value(cap).map_err(|e| OpError::internal(e.to_string()))?;
            return Ok(VisualCapabilitiesOut {
                visuals: Value::Array(vec![v]),
            });
        }
        let v = serde_json::to_value(all_visual_capabilities())
            .map_err(|e| OpError::internal(e.to_string()))?;
        Ok(VisualCapabilitiesOut { visuals: v })
    }
}

/// `report.visual.create`.
#[derive(Debug)]
pub struct ReportVisualCreate;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualCreateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    pub visual_type: String,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub button_type: Option<String>,
    #[serde(default)]
    pub shape_type: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub resource_name: Option<String>,
    #[serde(default)]
    pub pbiviz_path: Option<String>,
    #[serde(default)]
    pub objects: Option<Value>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualCreateOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub visual_id: u64,
    pub visual_name: String,
    pub visual_type: String,
}

impl Command for ReportVisualCreate {
    type Params = VisualCreateParams;
    type Output = VisualCreateOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.create",
            title: "Create visual on page",
            summary: "Adds a visual, button, navigator, shape, textbox, image, or custom visual metadata container to a page.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add a clustered bar chart",
                r#"{"docId": "d1", "page": "1", "visualType": "clusteredBarChart"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;

        let mut visual_type = params.visual_type.trim().to_owned();
        if visual_type.is_empty() {
            return Err(OpError::invalid_params("visualType cannot be empty"));
        }

        let (def_w, def_h) = default_visual_size(&visual_type);
        let w = params.width.unwrap_or(def_w);
        let h = params.height.unwrap_or(def_h);
        if !w.is_finite() || w <= 0.0 || !h.is_finite() || h <= 0.0 {
            return Err(OpError::invalid_params("width and height must be positive"));
        }
        let x = params
            .x
            .unwrap_or_else(|| (target_page.width - w).max(0.0) / 2.0);
        let y = params
            .y
            .unwrap_or_else(|| (target_page.height - h).max(0.0) / 2.0);
        if !x.is_finite() || !y.is_finite() {
            return Err(OpError::invalid_params("x and y must be finite"));
        }

        let mut objects = params.objects.unwrap_or(Value::Null);
        let mut extra = pbi_model::PropertyBag::new();

        if let Some(ref btype) = params.button_type {
            objects = json!({
                "icon": [{ "properties": { "shapeType": { "expr": { "Literal": { "Value": format!("'{btype}'") } } } } }],
                "text": [{ "properties": { "show": { "expr": { "Literal": { "Value": "true" } } }, "text": { "expr": { "Literal": { "Value": format!("'{btype}'") } } } } }]
            });
        } else if let Some(ref stype) = params.shape_type {
            objects = json!({
                "shape": [{ "properties": { "tileShape": { "expr": { "Literal": { "Value": format!("'{stype}'") } } } } }]
            });
        } else if let Some(ref txt) = params.text {
            objects = json!({
                "general": [{ "properties": { "paragraphs": [{ "textRuns": [{ "value": txt }] }] } }]
            });
        } else if let Some(ref res_name) = params.resource_name {
            objects = json!({
                "image": [{ "properties": { "sourceType": { "expr": { "Literal": { "Value": "'image'" } } }, "name": { "expr": { "Literal": { "Value": format!("'{res_name}'") } } } } }]
            });
        }

        if let Some(ref pbiviz_path) = params.pbiviz_path {
            // Safe metadata-only import: never execute embedded JS in .pbiviz.
            let resolved = ws.policy().resolve_read(Path::new(pbiviz_path))?.path;
            let meta = std::fs::metadata(&resolved)
                .map_err(|e| OpError::not_found(format!("cannot read pbiviz: {e}")))?;
            if meta.len() > MAX_IMAGE_FILE_BYTES {
                return Err(OpError::invalid_params("pbiviz file exceeds size cap"));
            }
            let bytes = std::fs::read(&resolved)
                .map_err(|e| OpError::not_found(format!("cannot read pbiviz: {e}")))?;
            let fname = resolved.file_name().and_then(|s| s.to_str());
            let info = pbi_core::detect::detect_bytes(fname, &bytes);
            if visual_type == "customVisual" || visual_type == "pbiviz" {
                let stem = resolved
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("customVisual");
                visual_type = stem.to_owned();
            }
            extra.insert(
                "isPrivateVisual".to_owned(),
                pbi_model::PropValue::Bool(true),
            );
            extra.insert(
                "pbivizFormat".to_owned(),
                pbi_model::PropValue::Text(format!("{:?}", info.format)),
            );
        }

        let visual_name = unique_visual_name(&target_page);
        let visual = Visual {
            name: visual_name.clone(),
            kind: VisualKind::Visual,
            visual_type: visual_type.clone(),
            display_name: params.display_name,
            position: Position {
                x,
                y,
                width: w,
                height: h,
                z: next_z_order(&target_page),
                tab_order: Some(target_page.visuals.len() as i64 * 1000),
                ..Position::default()
            },
            objects,
            extra,
            ..Visual::default()
        };

        let result = session
            .execute_document_command(AddVisuals {
                page: target_page.id,
                visuals: vec![visual],
                interactions: Vec::new(),
            })
            .await?;

        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        let visual_id = edit.changed_object_ids.first().copied().unwrap_or(0);

        Ok(VisualCreateOut {
            edit,
            visual_id,
            visual_name,
            visual_type,
        })
    }
}

/// `report.resource.addImage`.
#[derive(Debug)]
pub struct ReportResourceAddImage;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceAddImageParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub data_base64: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAddImageOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub resource_name: String,
    pub resource_path: String,
}

impl Command for ReportResourceAddImage {
    type Params = ResourceAddImageParams;
    type Output = ResourceAddImageOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.resource.addImage",
            title: "Add image resource",
            summary: "Adds an image asset to the report's RegisteredResources package.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add an image from disk",
                r#"{"docId": "d1", "path": "logo.png"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let (raw_name, bytes) = if let Some(ref path) = params.path {
            let resolved = ws.policy().resolve_read(Path::new(path))?.path;
            let meta = std::fs::metadata(&resolved)
                .map_err(|e| OpError::not_found(format!("cannot read image: {e}")))?;
            if meta.len() > MAX_IMAGE_FILE_BYTES {
                return Err(OpError::invalid_params("image exceeds 16 MB limit"));
            }
            let data = std::fs::read(&resolved)
                .map_err(|e| OpError::not_found(format!("cannot read image: {e}")))?;
            let fname = resolved
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("image.png")
                .to_owned();
            (fname, data)
        } else if let Some(ref b64) = params.data_base64 {
            let data = BASE64
                .decode(b64)
                .map_err(|e| OpError::invalid_params(format!("invalid base64: {e}")))?;
            if data.len() as u64 > MAX_IMAGE_FILE_BYTES {
                return Err(OpError::invalid_params("image exceeds 16 MB limit"));
            }
            let fname = params
                .name
                .clone()
                .unwrap_or_else(|| "image.png".to_owned());
            (fname, data)
        } else {
            return Err(OpError::invalid_params("give path or dataBase64"));
        };

        let resource_name = params.name.unwrap_or_else(|| raw_name.clone());
        let mut item_extra = pbi_model::PropertyBag::new();
        item_extra.insert(
            "inlineBase64".to_owned(),
            pbi_model::PropValue::Text(BASE64.encode(&bytes)),
        );
        let item = ResourceItem {
            name: resource_name.clone(),
            path: resource_name.clone(),
            kind: Some("Image".to_owned()),
            extra: item_extra,
        };

        let result = session
            .execute_document_command(AddResourceItem {
                report: rep.id,
                package_name: "RegisteredResources".to_owned(),
                package_kind: Some("RegisteredResources".to_owned()),
                item,
            })
            .await?;

        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        Ok(ResourceAddImageOut {
            edit,
            resource_name: resource_name.clone(),
            resource_path: format!("RegisteredResources/{resource_name}"),
        })
    }
}

/// `report.visual.setType`.
#[derive(Debug)]
pub struct ReportVisualSetType;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualSetTypeParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub visual_type: String,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualProjectionEditOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub visual_id: u64,
    pub visual_type: String,
    pub projection_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_mapping: Option<String>,
}

impl Command for ReportVisualSetType {
    type Params = VisualSetTypeParams;
    type Output = VisualProjectionEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.setType",
            title: "Switch visual type",
            summary: "Changes a visual's type and migrates compatible field projections.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Switch visual to lineChart",
                r#"{"docId": "d1", "visualId": 10, "visualType": "lineChart"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_visual) = resolve_visual_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let new_cap = visual_capability(&params.visual_type);
        let mut migrated = Vec::new();
        if let Some(cap) = new_cap {
            let mut counts: HashMap<&str, usize> = HashMap::new();
            for p in &target_visual.projections {
                if let Some(role) = cap.role(&p.role) {
                    let cur = counts.get(role.name).copied().unwrap_or(0);
                    let max_ok = cap
                        .role_max(role.name, &counts)
                        .is_none_or(|m| cur < usize::from(m));
                    if max_ok {
                        migrated.push(p.clone());
                        *counts.entry(role.name).or_insert(0) += 1;
                    }
                }
            }
        } else {
            migrated = target_visual.projections.clone();
        }

        let active_mapping = new_cap
            .and_then(|c| c.active_mapping(&role_counts(&migrated)))
            .map(mapping_kind_str);
        let projection_count = migrated.len();

        let result = session
            .execute_document_command(SetVisualType {
                visual: target_visual.id,
                visual_type: params.visual_type.clone(),
                projections: migrated,
            })
            .await?;

        Ok(VisualProjectionEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual_id: target_visual.id.get(),
            visual_type: params.visual_type,
            projection_count,
            active_mapping,
        })
    }
}

/// `report.visual.projection.add`.
#[derive(Debug)]
pub struct ReportVisualProjectionAdd;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionAddParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub role: String,
    pub table: String,
    pub field: String,
    #[serde(default)]
    pub is_measure: Option<bool>,
    #[serde(default)]
    pub aggregation: Option<AggregationParam>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub index: Option<usize>,
}

impl Command for ReportVisualProjectionAdd {
    type Params = ProjectionAddParams;
    type Output = VisualProjectionEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.projection.add",
            title: "Add field to visual bucket",
            summary: "Validates dataRole constraints and adds a column or measure projection to a visual.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add Sales[Amount] to Y",
                r#"{"docId": "d1", "visualId": 10, "role": "Y", "table": "Sales", "field": "Amount"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_visual) = resolve_visual_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let cap = visual_capability(&target_visual.visual_type);
        let role_kind = if let Some(c) = cap {
            c.role(&params.role).map(|r| r.kind).ok_or_else(|| {
                OpError::invalid_params(format!(
                    "visual '{}' has no role '{}'",
                    target_visual.visual_type, params.role
                ))
            })?
        } else {
            RoleKind::GroupingOrMeasure
        };

        let (mut proj, is_measure, data_type) = build_projection(
            session,
            role_kind,
            &params.table,
            &params.field,
            params.is_measure,
            params.aggregation.map(Into::into),
            params.display_name,
        )?;
        proj.role = params.role.clone();

        if let Some(c) = cap {
            c.accepts_field(&params.role, is_measure, data_type.as_deref())
                .map_err(OpError::invalid_params)?;
            let counts = role_counts(&target_visual.projections);
            let cur = counts.get(params.role.as_str()).copied().unwrap_or(0);
            if let Some(max) = c.role_max(&params.role, &counts)
                && cur >= usize::from(max)
            {
                return Err(OpError::invalid_params(format!(
                    "role '{}' on '{}' allows at most {} field(s)",
                    params.role, target_visual.visual_type, max
                )));
            }
        }

        let mut next = target_visual.projections.clone();
        if let Some(idx) = params.index {
            let role_indices: Vec<usize> = next
                .iter()
                .enumerate()
                .filter(|(_, p)| p.role == params.role)
                .map(|(i, _)| i)
                .collect();
            let pos = role_indices
                .get(idx)
                .copied()
                .unwrap_or_else(|| role_indices.last().map_or(next.len(), |&last| last + 1));
            next.insert(pos, proj);
        } else {
            next.push(proj);
        }

        let active_mapping = cap
            .and_then(|c| c.active_mapping(&role_counts(&next)))
            .map(mapping_kind_str);
        let projection_count = next.len();

        let result = session
            .execute_document_command(SetVisualProjections {
                visual: target_visual.id,
                projections: next,
            })
            .await?;

        Ok(VisualProjectionEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual_id: target_visual.id.get(),
            visual_type: target_visual.visual_type,
            projection_count,
            active_mapping,
        })
    }
}

/// `report.visual.projection.remove`.
#[derive(Debug)]
pub struct ReportVisualProjectionRemove;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionRemoveParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub role: String,
    #[serde(default)]
    pub index: Option<usize>,
    #[serde(default)]
    pub query_ref: Option<String>,
}

impl Command for ReportVisualProjectionRemove {
    type Params = ProjectionRemoveParams;
    type Output = VisualProjectionEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.projection.remove",
            title: "Remove field from visual bucket",
            summary: "Removes a projection from a visual's data role.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Remove first field from Y",
                r#"{"docId": "d1", "visualId": 10, "role": "Y", "index": 0}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_visual) = resolve_visual_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let mut next = target_visual.projections.clone();
        let remove_pos = if let Some(qref) = params.query_ref.as_deref() {
            next.iter()
                .position(|p| p.role == params.role && p.query_ref == qref)
        } else {
            let idx = params.index.unwrap_or(0);
            next.iter()
                .enumerate()
                .filter(|(_, p)| p.role == params.role)
                .nth(idx)
                .map(|(i, _)| i)
        };

        let pos = remove_pos.ok_or_else(|| {
            OpError::not_found(format!("no matching projection in role '{}'", params.role))
        })?;
        next.remove(pos);

        let cap = visual_capability(&target_visual.visual_type);
        let active_mapping = cap
            .and_then(|c| c.active_mapping(&role_counts(&next)))
            .map(mapping_kind_str);
        let projection_count = next.len();

        let result = session
            .execute_document_command(SetVisualProjections {
                visual: target_visual.id,
                projections: next,
            })
            .await?;

        Ok(VisualProjectionEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual_id: target_visual.id.get(),
            visual_type: target_visual.visual_type,
            projection_count,
            active_mapping,
        })
    }
}

/// `report.visual.projection.move`.
#[derive(Debug)]
pub struct ReportVisualProjectionMove;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionMoveParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub from_role: String,
    pub from_index: usize,
    pub to_role: String,
    #[serde(default)]
    pub to_index: Option<usize>,
}

impl Command for ReportVisualProjectionMove {
    type Params = ProjectionMoveParams;
    type Output = VisualProjectionEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.projection.move",
            title: "Move projection between or within buckets",
            summary: "Moves a field projection within a role or to another compatible role.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Move projection from Y to Tooltips",
                r#"{"docId": "d1", "visualId": 10, "fromRole": "Y", "fromIndex": 0, "toRole": "Tooltips"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_visual) = resolve_visual_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let mut next = target_visual.projections.clone();
        let src_pos = next
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == params.from_role)
            .nth(params.from_index)
            .map(|(i, _)| i)
            .ok_or_else(|| OpError::not_found("source projection not found"))?;

        let mut moved = next.remove(src_pos);
        let cap = visual_capability(&target_visual.visual_type);
        if params.from_role != params.to_role
            && let Some(c) = cap
        {
            let is_measure = matches!(moved.field, FieldExpr::Measure { .. });
            c.accepts_field(&params.to_role, is_measure, None)
                .map_err(OpError::invalid_params)?;
            let counts = role_counts(&next);
            let cur = counts.get(params.to_role.as_str()).copied().unwrap_or(0);
            if let Some(max) = c.role_max(&params.to_role, &counts)
                && cur >= usize::from(max)
            {
                return Err(OpError::invalid_params(format!(
                    "role '{}' allows at most {} field(s)",
                    params.to_role, max
                )));
            }
        }
        moved.role = params.to_role.clone();

        let target_indices: Vec<usize> = next
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == params.to_role)
            .map(|(i, _)| i)
            .collect();
        let insert_pos = match params.to_index {
            Some(idx) => target_indices
                .get(idx)
                .copied()
                .unwrap_or_else(|| target_indices.last().map_or(next.len(), |&last| last + 1)),
            None => target_indices.last().map_or(next.len(), |&last| last + 1),
        };
        next.insert(insert_pos, moved);

        let active_mapping = cap
            .and_then(|c| c.active_mapping(&role_counts(&next)))
            .map(mapping_kind_str);
        let projection_count = next.len();

        let result = session
            .execute_document_command(SetVisualProjections {
                visual: target_visual.id,
                projections: next,
            })
            .await?;

        Ok(VisualProjectionEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual_id: target_visual.id.get(),
            visual_type: target_visual.visual_type,
            projection_count,
            active_mapping,
        })
    }
}

/// `report.visual.projection.setAggregation`.
#[derive(Debug)]
pub struct ReportVisualProjectionSetAggregation;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionSetAggregationParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub role: String,
    pub index: usize,
    #[serde(default)]
    pub aggregation: Option<AggregationParam>,
}

impl Command for ReportVisualProjectionSetAggregation {
    type Params = ProjectionSetAggregationParams;
    type Output = VisualProjectionEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.projection.setAggregation",
            title: "Set projection aggregation",
            summary: "Changes or clears the implicit aggregation of a column projection.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set aggregation to avg",
                r#"{"docId": "d1", "visualId": 10, "role": "Y", "index": 0, "aggregation": "avg"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_visual) = resolve_visual_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let mut next = target_visual.projections.clone();
        let pos = next
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == params.role)
            .nth(params.index)
            .map(|(i, _)| i)
            .ok_or_else(|| OpError::not_found("projection not found"))?;

        let slot = &mut next[pos];
        let (table, column) = match &slot.field {
            FieldExpr::Column { entity, property } => (entity.clone(), property.clone()),
            FieldExpr::Aggregation { expr, .. } => match expr.as_ref() {
                FieldExpr::Column { entity, property } => (entity.clone(), property.clone()),
                _ => {
                    return Err(OpError::invalid_params(
                        "only column projections support aggregation changes",
                    ));
                }
            },
            _ => {
                return Err(OpError::invalid_params(
                    "only column projections support aggregation changes",
                ));
            }
        };

        if let Some(agg_param) = params.aggregation {
            let agg: AggregationFunction = agg_param.into();
            let fn_name = agg_fn_label(agg);
            slot.field = FieldExpr::Aggregation {
                expr: Box::new(FieldExpr::Column {
                    entity: table.clone(),
                    property: column.clone(),
                }),
                function: agg,
            };
            slot.query_ref = format!("{fn_name}({table}.{column})");
            slot.native_query_ref = Some(format!("{fn_name} of {column}"));
        } else {
            slot.field = FieldExpr::Column {
                entity: table.clone(),
                property: column.clone(),
            };
            slot.query_ref = format!("{table}.{column}");
            slot.native_query_ref = Some(column);
        }

        let cap = visual_capability(&target_visual.visual_type);
        let active_mapping = cap
            .and_then(|c| c.active_mapping(&role_counts(&next)))
            .map(mapping_kind_str);
        let projection_count = next.len();

        let result = session
            .execute_document_command(SetVisualProjections {
                visual: target_visual.id,
                projections: next,
            })
            .await?;

        Ok(VisualProjectionEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual_id: target_visual.id.get(),
            visual_type: target_visual.visual_type,
            projection_count,
            active_mapping,
        })
    }
}

/// `report.visual.projection.rename`.
#[derive(Debug)]
pub struct ReportVisualProjectionRename;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionRenameParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub role: String,
    pub index: usize,
    #[serde(default)]
    pub display_name: Option<String>,
}

impl Command for ReportVisualProjectionRename {
    type Params = ProjectionRenameParams;
    type Output = VisualProjectionEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.projection.rename",
            title: "Rename visual projection",
            summary: "Sets or clears the display name of a field projection on a visual.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Rename projection",
                r#"{"docId": "d1", "visualId": 10, "role": "Y", "index": 0, "displayName": "Total Revenue"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_, target_visual) = resolve_visual_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let mut next = target_visual.projections.clone();
        let pos = next
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == params.role)
            .nth(params.index)
            .map(|(i, _)| i)
            .ok_or_else(|| OpError::not_found("projection not found"))?;

        next[pos].display_name = params
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let cap = visual_capability(&target_visual.visual_type);
        let active_mapping = cap
            .and_then(|c| c.active_mapping(&role_counts(&next)))
            .map(mapping_kind_str);
        let projection_count = next.len();

        let result = session
            .execute_document_command(SetVisualProjections {
                visual: target_visual.id,
                projections: next,
            })
            .await?;

        Ok(VisualProjectionEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual_id: target_visual.id.get(),
            visual_type: target_visual.visual_type,
            projection_count,
            active_mapping,
        })
    }
}

// ---------------------------------------------------------------------------
// Theme commands
// ---------------------------------------------------------------------------

/// `report.theme.listBuiltIn`.
#[derive(Debug)]
pub struct ReportThemeListBuiltIn;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeListBuiltInParams {}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ThemeListBuiltInOut {
    pub base_theme: Value,
    pub built_in: Value,
}

impl Command for ReportThemeListBuiltIn {
    type Params = ThemeListBuiltInParams;
    type Output = ThemeListBuiltInOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.theme.listBuiltIn",
            title: "List built-in report themes",
            summary: "Returns the CY26SU08 base theme and all 23 built-in Power BI report themes.",
            category: Category::Inspect,
            examples: &[("List built-in themes", r#"{}"#)],
            ..BASE
        }
    }

    async fn run(
        _ws: &Workspace,
        _params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let base_theme = serde_json::to_value(BASE_THEME_CY26SU08)
            .map_err(|e| OpError::internal(e.to_string()))?;
        let built_in =
            serde_json::to_value(BUILT_IN_THEMES).map_err(|e| OpError::internal(e.to_string()))?;
        Ok(ThemeListBuiltInOut {
            base_theme,
            built_in,
        })
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ThemeEditOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub theme_name: String,
    pub theme_json: Value,
}

fn ensure_base_theme(theme: &mut ThemeRef) {
    if theme.base_theme.is_none() {
        theme.base_theme = Some(ResourceRef {
            name: "CY26SU08".to_owned(),
            kind: Some("SharedResources".to_owned()),
            ..ResourceRef::default()
        });
    }
    if theme.inline_base_theme.is_none() {
        theme.inline_base_theme = Some(BASE_THEME_CY26SU08.to_theme_json());
    }
}

fn deep_merge_json(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(dst), Value::Object(src)) => {
            for (k, v) in src {
                if let Some(existing) = dst.get_mut(k) {
                    deep_merge_json(existing, v);
                } else {
                    dst.insert(k.clone(), v.clone());
                }
            }
        }
        (dst, src) => *dst = src.clone(),
    }
}

/// `report.theme.setBuiltIn`.
#[derive(Debug)]
pub struct ReportThemeSetBuiltIn;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeSetBuiltInParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub theme_id: String,
}

impl Command for ReportThemeSetBuiltIn {
    type Params = ThemeSetBuiltInParams;
    type Output = ThemeEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.theme.setBuiltIn",
            title: "Apply built-in report theme",
            summary: "Applies one of the 23 built-in report themes over the CY26SU08 base theme.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Apply Bloom theme",
                r#"{"docId": "d1", "themeId": "Bloom"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let builtin = find_builtin_theme(&params.theme_id).ok_or_else(|| {
            OpError::not_found(format!("unknown built-in theme '{}'", params.theme_id))
        })?;
        let theme_json = builtin.to_theme_json();

        let mut next_theme = rep.theme.clone();
        ensure_base_theme(&mut next_theme);
        next_theme.custom_theme = Some(ResourceRef {
            name: builtin.file.to_owned(),
            kind: Some("SharedResources".to_owned()),
            ..ResourceRef::default()
        });
        next_theme.inline_custom_theme = Some(theme_json.clone());

        let result = session
            .execute_document_command(SetReportTheme {
                report: rep.id,
                theme: next_theme,
                resource_packages: rep.resource_packages.clone(),
            })
            .await?;

        Ok(ThemeEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            theme_name: builtin.name.to_owned(),
            theme_json,
        })
    }
}

/// `report.theme.import`.
#[derive(Debug)]
pub struct ReportThemeImport;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeImportParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub theme_json: Option<Value>,
    #[serde(default)]
    pub name: Option<String>,
}

impl Command for ReportThemeImport {
    type Params = ThemeImportParams;
    type Output = ThemeEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.theme.import",
            title: "Import custom report theme",
            summary: "Imports a Power BI theme JSON file or object into the report.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Import theme from JSON",
                r##"{"docId": "d1", "themeJson": {"name": "Brand", "dataColors": ["#118DFF"]}}"##,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let (mut json_val, fallback_name) = if let Some(ref p) = params.path {
            let resolved = ws.policy().resolve_read(Path::new(p))?.path;
            let meta = std::fs::metadata(&resolved)
                .map_err(|e| OpError::not_found(format!("cannot read theme: {e}")))?;
            if meta.len() > MAX_THEME_FILE_BYTES {
                return Err(OpError::invalid_params("theme JSON exceeds 4 MB limit"));
            }
            let text = std::fs::read_to_string(&resolved)
                .map_err(|e| OpError::not_found(format!("cannot read theme: {e}")))?;
            let parsed: Value = serde_json::from_str(&text)
                .map_err(|e| OpError::invalid_params(format!("invalid theme JSON: {e}")))?;
            let fname = resolved
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("CustomTheme")
                .to_owned();
            (parsed, fname)
        } else if let Some(v) = params.theme_json {
            (v, "CustomTheme".to_owned())
        } else {
            return Err(OpError::invalid_params("give path or themeJson"));
        };

        if !json_val.is_object() {
            return Err(OpError::invalid_params("theme JSON must be an object"));
        }

        let theme_name = params
            .name
            .clone()
            .or_else(|| {
                json_val
                    .get("name")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .unwrap_or(fallback_name);
        if let Some(obj) = json_val.as_object_mut() {
            obj.entry("name".to_owned())
                .or_insert_with(|| Value::String(theme_name.clone()));
        }

        let file_name = format!("{}.json", theme_name.replace(' ', ""));
        let mut next_theme = rep.theme.clone();
        ensure_base_theme(&mut next_theme);
        next_theme.custom_theme = Some(ResourceRef {
            name: file_name.clone(),
            kind: Some("RegisteredResources".to_owned()),
            ..ResourceRef::default()
        });
        next_theme.inline_custom_theme = Some(json_val.clone());

        let mut next_pkgs = rep.resource_packages.clone();
        let item = ResourceItem {
            name: file_name.clone(),
            path: file_name,
            kind: Some("CustomTheme".to_owned()),
            ..ResourceItem::default()
        };
        if let Some(pkg) = next_pkgs
            .iter_mut()
            .find(|p| p.name == "RegisteredResources")
        {
            pkg.items
                .retain(|i| i.kind.as_deref() != Some("CustomTheme"));
            pkg.items.push(item);
        } else {
            next_pkgs.push(ResourcePackage {
                name: "RegisteredResources".to_owned(),
                kind: Some("RegisteredResources".to_owned()),
                items: vec![item],
                ..ResourcePackage::default()
            });
        }

        let result = session
            .execute_document_command(SetReportTheme {
                report: rep.id,
                theme: next_theme,
                resource_packages: next_pkgs,
            })
            .await?;

        Ok(ThemeEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            theme_name,
            theme_json: json_val,
        })
    }
}

/// `report.theme.export`.
#[derive(Debug)]
pub struct ReportThemeExport;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeExportParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub output_path: Option<String>,
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ThemeExportOut {
    pub theme_name: String,
    pub theme_json: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_path: Option<String>,
}

impl Command for ReportThemeExport {
    type Params = ThemeExportParams;
    type Output = ThemeExportOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.theme.export",
            title: "Export current report theme",
            summary: "Returns the report's active merged theme JSON and optionally writes it to disk.",
            category: Category::Export,
            writes_files: true,
            examples: &[("Export current theme", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(
        ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let mut merged = rep
            .theme
            .inline_base_theme
            .clone()
            .unwrap_or_else(|| BASE_THEME_CY26SU08.to_theme_json());
        if let Some(ref custom) = rep.theme.inline_custom_theme {
            deep_merge_json(&mut merged, custom);
        } else if let Some(ref custom_ref) = rep.theme.custom_theme
            && let Some(builtin) = find_builtin_theme(&custom_ref.name)
        {
            deep_merge_json(&mut merged, &builtin.to_theme_json());
        }

        let theme_name = merged
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("CY26SU08")
            .to_owned();

        let written_path = if let Some(ref out_path) = params.output_path {
            let target = check_output(ws.policy(), Path::new(out_path), params.overwrite)?;
            let pretty = serde_json::to_string_pretty(&merged)
                .map_err(|e| OpError::internal(e.to_string()))?;
            write_bytes(target.path(), params.overwrite, pretty.as_bytes())?;
            Some(target.path().display().to_string())
        } else {
            None
        };

        Ok(ThemeExportOut {
            theme_name,
            theme_json: merged,
            written_path,
        })
    }
}

/// `report.theme.customize`.
#[derive(Debug)]
pub struct ReportThemeCustomize;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeCustomizeParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub patch: Value,
}

impl Command for ReportThemeCustomize {
    type Params = ThemeCustomizeParams;
    type Output = ThemeEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.theme.customize",
            title: "Customize current report theme",
            summary: "Applies a JSON patch (colors, textClasses, visualStyles) to the active report theme.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Update dataColors",
                r##"{"docId": "d1", "patch": {"dataColors": ["#118DFF", "#12239E"]}}"##,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if !params.patch.is_object() {
            return Err(OpError::invalid_params("patch must be a JSON object"));
        }
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let mut custom = rep
            .theme
            .inline_custom_theme
            .clone()
            .or_else(|| {
                rep.theme
                    .custom_theme
                    .as_ref()
                    .and_then(|r| find_builtin_theme(&r.name))
                    .map(|b| b.to_theme_json())
            })
            .unwrap_or_else(|| BASE_THEME_CY26SU08.to_theme_json());

        deep_merge_json(&mut custom, &params.patch);
        let theme_name = params
            .name
            .clone()
            .or_else(|| {
                custom
                    .get("name")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| "CustomTheme".to_owned());
        if let Some(obj) = custom.as_object_mut() {
            obj.insert("name".to_owned(), Value::String(theme_name.clone()));
        }

        let mut next_theme = rep.theme.clone();
        ensure_base_theme(&mut next_theme);
        next_theme.custom_theme = Some(ResourceRef {
            name: format!("{}.json", theme_name.replace(' ', "")),
            kind: Some("RegisteredResources".to_owned()),
            ..ResourceRef::default()
        });
        next_theme.inline_custom_theme = Some(custom.clone());

        let result = session
            .execute_document_command(SetReportTheme {
                report: rep.id,
                theme: next_theme,
                resource_packages: rep.resource_packages.clone(),
            })
            .await?;

        Ok(ThemeEditOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            theme_name,
            theme_json: custom,
        })
    }
}

/// `report.theme.exportSchema`.
#[derive(Debug)]
pub struct ReportThemeExportSchema;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeExportSchemaParams {
    #[serde(default)]
    pub output_path: Option<String>,
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ThemeExportSchemaOut {
    pub schema: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_path: Option<String>,
}

impl Command for ReportThemeExportSchema {
    type Params = ThemeExportSchemaParams;
    type Output = ThemeExportSchemaOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.theme.exportSchema",
            title: "Export report theme JSON Schema",
            summary: "Returns the Power BI report theme JSON Schema and optionally writes it to disk.",
            category: Category::Export,
            writes_files: true,
            examples: &[("Get theme JSON Schema", r#"{}"#)],
            ..BASE
        }
    }

    async fn run(
        ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Power BI Report Theme",
            "type": "object",
            "required": ["name"],
            "properties": {
                "name": { "type": "string" },
                "dataColors": { "type": "array", "items": { "type": "string" } },
                "foreground": { "type": "string" },
                "foregroundNeutralSecondary": { "type": "string" },
                "foregroundNeutralTertiary": { "type": "string" },
                "background": { "type": "string" },
                "backgroundLight": { "type": "string" },
                "backgroundNeutral": { "type": "string" },
                "tableAccent": { "type": "string" },
                "good": { "type": "string" },
                "neutral": { "type": "string" },
                "bad": { "type": "string" },
                "maximum": { "type": "string" },
                "center": { "type": "string" },
                "minimum": { "type": "string" },
                "null": { "type": "string" },
                "hyperlink": { "type": "string" },
                "visitedHyperlink": { "type": "string" },
                "textClasses": {
                    "type": "object",
                    "additionalProperties": {
                        "type": "object",
                        "properties": {
                            "fontSize": { "type": "number" },
                            "fontFace": { "type": "string" },
                            "color": { "type": "string" }
                        }
                    }
                },
                "visualStyles": { "type": "object" }
            }
        });

        let written_path = if let Some(ref out_path) = params.output_path {
            let target = check_output(ws.policy(), Path::new(out_path), params.overwrite)?;
            let pretty = serde_json::to_string_pretty(&schema)
                .map_err(|e| OpError::internal(e.to_string()))?;
            write_bytes(target.path(), params.overwrite, pretty.as_bytes())?;
            Some(target.path().display().to_string())
        } else {
            None
        };

        Ok(ThemeExportSchemaOut {
            schema,
            written_path,
        })
    }
}

// ---------------------------------------------------------------------------
// Optimization presets (`Optimize → Report`)
// ---------------------------------------------------------------------------

/// Optimization preset mode (`Optimize → Optimization presets`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum OptimizationPreset {
    /// Default interactive cross-highlighting and immediate slicers/filters.
    Interactivity,
    /// Reduces queries by disabling default cross-highlighting and adding Apply buttons.
    QueryReduction,
    /// Custom per-flag query-reduction settings.
    Customize,
}

/// `report.settings.setOptimizationPreset`.
#[derive(Debug)]
pub struct ReportSettingsSetOptimizationPreset;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetOptimizationPresetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub preset: OptimizationPreset,
    #[serde(default)]
    pub cross_highlighting_disabled: Option<bool>,
    #[serde(default)]
    pub slicer_apply_button: Option<bool>,
    #[serde(default)]
    pub filter_apply_button: Option<bool>,
    #[serde(default)]
    pub filter_pane_apply_all: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptimizationPresetOut {
    pub edit: DocumentEditOut,
    pub preset: OptimizationPreset,
    pub cross_highlighting_disabled: bool,
    pub slicer_apply_button: bool,
    pub filter_apply_button: bool,
    pub filter_pane_apply_all: bool,
}

impl Command for ReportSettingsSetOptimizationPreset {
    type Params = SetOptimizationPresetParams;
    type Output = OptimizationPresetOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.settings.setOptimizationPreset",
            title: "Set optimization preset",
            summary: "Applies an Optimize tab preset (Interactivity, Query reduction, or Customize) to the report's slowDataSourceSettings.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Enable Query reduction preset",
                r#"{"docId": "d1", "preset": "queryReduction"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;

        let current = pbi_render::query::QueryReduction::of(&rep);
        let (cross, slicer, filter, filter_all) = match params.preset {
            OptimizationPreset::Interactivity => (false, false, false, false),
            OptimizationPreset::QueryReduction => (true, true, true, true),
            OptimizationPreset::Customize => (
                params
                    .cross_highlighting_disabled
                    .unwrap_or(current.cross_highlighting_disabled),
                params
                    .slicer_apply_button
                    .unwrap_or(current.slicer_apply_button),
                params
                    .filter_apply_button
                    .unwrap_or(current.filter_apply_button),
                params
                    .filter_pane_apply_all
                    .unwrap_or(current.filter_pane_apply_all),
            ),
        };

        let val = if !cross && !slicer && !filter && !filter_all {
            None
        } else {
            Some(pbi_model::PropValue::Json(json!({
                "isCrossHighlightingDisabled": cross,
                "isSlicerSelectionsButtonEnabled": slicer,
                "isFilterSelectionsButtonEnabled": filter,
                "isApplyAllButtonEnabled": filter_all,
            })))
        };

        let result = session
            .execute_document_command(pbi_model::SetReportExtra {
                report: rep.id,
                key: "slowDataSourceSettings".to_owned(),
                value: val,
                label: "Set optimization preset".to_owned(),
            })
            .await?;

        Ok(OptimizationPresetOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            preset: params.preset,
            cross_highlighting_disabled: cross,
            slicer_apply_button: slicer,
            filter_apply_button: filter,
            filter_pane_apply_all: filter_all,
        })
    }
}

// ---------------------------------------------------------------------------
// Visual calculations (`newVisualCalc`)
// ---------------------------------------------------------------------------

/// A visual calculation definition on a visual.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualCalcItemParam {
    pub name: String,
    pub expression: String,
    #[serde(default)]
    pub format_string: Option<String>,
    #[serde(default)]
    pub hidden: bool,
}

/// `report.visual.calc.set`.
#[derive(Debug)]
pub struct ReportVisualCalcSet;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualCalcSetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    pub visual: String,
    /// Full ordered list of visual calculations for this visual.
    pub calculations: Vec<VisualCalcItemParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualCalcItemOut {
    pub name: String,
    pub expression: String,
    #[serde(default)]
    pub format_string: Option<String>,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualCalcSetOut {
    pub edit: DocumentEditOut,
    pub visual: String,
    pub calculations: Vec<VisualCalcItemOut>,
}

impl Command for ReportVisualCalcSet {
    type Params = VisualCalcSetParams;
    type Output = VisualCalcSetOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.calc.set",
            title: "Set visual calculations",
            summary: "Sets the ordered list of visual calculations on a visual (newVisualCalc).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add a running sum visual calculation",
                r#"{"docId": "d1", "visual": "v1", "calculations": [{"name": "Running Sales", "expression": "RUNNINGSUM([Sales])"}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let pi = resolve::page_index(&rep, params.page.as_deref())?;
        let pg = rep
            .pages
            .get(pi)
            .ok_or_else(|| OpError::not_found("page"))?;
        let vis = pg
            .visuals
            .iter()
            .find(|v| v.name == params.visual)
            .ok_or_else(|| OpError::not_found(format!("visual '{}'", params.visual)))?;

        for calc in &params.calculations {
            if calc.name.trim().is_empty() {
                return Err(OpError::invalid_params(
                    "visual calculation name cannot be empty",
                ));
            }
            if calc.expression.trim().is_empty() {
                return Err(OpError::invalid_params(
                    "visual calculation expression cannot be empty",
                ));
            }
        }

        let value = if params.calculations.is_empty() {
            None
        } else {
            Some(pbi_model::PropValue::Json(
                serde_json::to_value(&params.calculations)
                    .map_err(|e| OpError::internal(e.to_string()))?,
            ))
        };

        let result = session
            .execute_document_command(pbi_model::SetVisualExtraProp {
                visual: vis.id,
                key: "visualCalculations".to_owned(),
                value,
                label_text: "Edit visual calculations".to_owned(),
            })
            .await?;

        Ok(VisualCalcSetOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual: vis.name.clone(),
            calculations: params
                .calculations
                .into_iter()
                .map(|c| VisualCalcItemOut {
                    name: c.name,
                    expression: c.expression,
                    format_string: c.format_string,
                    hidden: c.hidden,
                })
                .collect(),
        })
    }
}

// ---------------------------------------------------------------------------
// Sparklines (`insertSparklines`)
// ---------------------------------------------------------------------------

/// A sparkline definition on a `tableEx` or `pivotTable` visual.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SparklineParam {
    pub name: String,
    pub y_field: String,
    pub x_field: String,
    #[serde(default = "default_sparkline_type")]
    pub chart_type: String,
    #[serde(default)]
    pub color: Option<String>,
}

fn default_sparkline_type() -> String {
    "line".to_owned()
}

/// `report.visual.sparkline.set`.
#[derive(Debug)]
pub struct ReportVisualSparklineSet;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualSparklineSetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    pub visual: String,
    /// Full ordered list of sparklines on this table or matrix visual.
    pub sparklines: Vec<SparklineParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SparklineOut {
    pub name: String,
    pub y_field: String,
    pub x_field: String,
    pub chart_type: String,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualSparklineSetOut {
    pub edit: DocumentEditOut,
    pub visual: String,
    pub sparklines: Vec<SparklineOut>,
}

impl Command for ReportVisualSparklineSet {
    type Params = VisualSparklineSetParams;
    type Output = VisualSparklineSetOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.sparkline.set",
            title: "Set visual sparklines",
            summary: "Configures sparkline columns on a table or matrix visual (insertSparklines).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add a line sparkline to a table",
                r#"{"docId": "d1", "visual": "v1", "sparklines": [{"name": "Sales Trend", "yField": "Sales.Total", "xField": "Date.Month", "chartType": "line"}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let pi = resolve::page_index(&rep, params.page.as_deref())?;
        let pg = rep
            .pages
            .get(pi)
            .ok_or_else(|| OpError::not_found("page"))?;
        let vis = pg
            .visuals
            .iter()
            .find(|v| v.name == params.visual)
            .ok_or_else(|| OpError::not_found(format!("visual '{}'", params.visual)))?;

        if !matches!(
            vis.visual_type.as_str(),
            "tableEx" | "table" | "pivotTable" | "matrix" | "accessibleTable"
        ) {
            return Err(OpError::invalid_params(
                "sparklines are only supported on table and matrix visuals",
            ));
        }
        for sp in &params.sparklines {
            if sp.name.trim().is_empty()
                || sp.y_field.trim().is_empty()
                || sp.x_field.trim().is_empty()
            {
                return Err(OpError::invalid_params(
                    "sparkline name, yField, and xField cannot be empty",
                ));
            }
        }

        let value = if params.sparklines.is_empty() {
            None
        } else {
            Some(pbi_model::PropValue::Json(
                serde_json::to_value(&params.sparklines)
                    .map_err(|e| OpError::internal(e.to_string()))?,
            ))
        };

        let result = session
            .execute_document_command(pbi_model::SetVisualExtraProp {
                visual: vis.id,
                key: "sparklines".to_owned(),
                value,
                label_text: "Edit visual sparklines".to_owned(),
            })
            .await?;

        Ok(VisualSparklineSetOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            visual: vis.name.clone(),
            sparklines: params
                .sparklines
                .into_iter()
                .map(|s| SparklineOut {
                    name: s.name,
                    y_field: s.y_field,
                    x_field: s.x_field,
                    chart_type: s.chart_type,
                    color: s.color,
                })
                .collect(),
        })
    }
}
