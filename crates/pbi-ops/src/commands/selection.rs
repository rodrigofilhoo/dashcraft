//! Selection Pane commands (`report.selection.*`): visibility, renaming,
//! Z-order (layer order), Tab order, and group tree movement.

use pbi_model::{
    MoveVisualInTree, ObjectId, Page, RenameVisualOrGroup, SetTabOrder, SetVisualVisibility,
    SetVisualZOrder,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::edit::DocumentEditOut;
use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::resolve;
use crate::workspace::Workspace;

fn resolve_page_target(
    session: &pbi_session::Session,
    report: Option<&str>,
    page: Option<&str>,
    page_id: Option<u64>,
) -> Result<(usize, usize, Page), OpError> {
    let ri = resolve::report_index(session, report)?;
    let rep = resolve::report_at(session, ri)?;
    if let Some(pid) = page_id {
        let pi = rep
            .pages
            .iter()
            .position(|p| p.id.get() == pid)
            .ok_or_else(|| OpError::not_found(format!("no page with id {pid}")))?;
        return Ok((ri, pi, rep.pages[pi].clone()));
    }
    let pi = resolve::page_index(&rep, page)?;
    let found = rep
        .pages
        .get(pi)
        .cloned()
        .ok_or_else(|| OpError::not_found("no such page"))?;
    Ok((ri, pi, found))
}

fn resolve_visual_id(
    page: &Page,
    visual_name: Option<&str>,
    visual_id: Option<u64>,
) -> Result<ObjectId, OpError> {
    if let Some(vid) = visual_id {
        return page
            .visuals
            .iter()
            .find(|v| v.id.get() == vid)
            .map(|v| v.id)
            .ok_or_else(|| OpError::not_found(format!("no visual with id {vid}")));
    }
    let name = visual_name
        .ok_or_else(|| OpError::invalid_params("visual or visualId must be provided"))?;
    resolve::visual(page, name).map(|v| v.id)
}

fn resolve_optional_visual_id(
    page: &Page,
    visual_name: Option<&str>,
    visual_id: Option<u64>,
) -> Result<Option<ObjectId>, OpError> {
    if visual_name.is_none() && visual_id.is_none() {
        return Ok(None);
    }
    resolve_visual_id(page, visual_name, visual_id).map(Some)
}

fn resolve_visual_ids(
    page: &Page,
    visuals: &[String],
    visual_ids: &[u64],
) -> Result<Vec<ObjectId>, OpError> {
    let mut out = Vec::new();
    for vid in visual_ids {
        let id = page
            .visuals
            .iter()
            .find(|v| v.id.get() == *vid)
            .map(|v| v.id)
            .ok_or_else(|| OpError::not_found(format!("no visual with id {vid}")))?;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    for name in visuals {
        let id = resolve::visual(page, name)?.id;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    if out.is_empty() {
        return Err(OpError::invalid_params("at least one visual is required"));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// report.selection.setVisibility
// ---------------------------------------------------------------------------

/// `report.selection.setVisibility`.
#[derive(Debug)]
pub struct ReportSelectionSetVisibility;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionSetVisibilityParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visuals: Vec<String>,
    #[serde(default)]
    pub visual_ids: Vec<u64>,
    pub hidden: bool,
    #[serde(default)]
    pub keep_selection: bool,
}

impl Command for ReportSelectionSetVisibility {
    type Params = SelectionSetVisibilityParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.selection.setVisibility",
            title: "Set Visual Visibility",
            summary: "Shows or hides one or more visuals on a page and clears highlights when hiding.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Hide two visuals",
                r#"{"docId": "d1", "page": "1", "visuals": ["v1", "v2"], "hidden": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, pi, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vids = resolve_visual_ids(&page, &params.visuals, &params.visual_ids)?;
        let hidden_names: Vec<String> = page
            .visuals
            .iter()
            .filter(|v| vids.contains(&v.id))
            .map(|v| v.name.clone())
            .collect();

        let result = session
            .execute_document_command(SetVisualVisibility {
                page: page.id,
                visuals: vids,
                hidden: params.hidden,
            })
            .await?;

        entry.canvas.clear_active_bookmark(ri);
        if params.hidden && !params.keep_selection {
            entry
                .canvas
                .clear_highlights_for_visuals((ri, pi), &hidden_names);
        } else {
            entry.canvas.invalidate_page_render((ri, pi));
        }

        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.selection.rename
// ---------------------------------------------------------------------------

/// `report.selection.rename`.
#[derive(Debug)]
pub struct ReportSelectionRename;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionRenameParams {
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
    pub display_name: String,
}

impl Command for ReportSelectionRename {
    type Params = SelectionRenameParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.selection.rename",
            title: "Rename Visual or Group",
            summary: "Renames a visual's title or a visual group's display name in the Selection Pane.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Rename a visual",
                r#"{"docId": "d1", "page": "1", "visual": "v1", "displayName": "Sales by Region"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, pi, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let result = session
            .execute_document_command(RenameVisualOrGroup {
                visual: vid,
                display_name: params.display_name,
            })
            .await?;

        entry.canvas.clear_active_bookmark(ri);
        entry.canvas.invalidate_page_render((ri, pi));
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.selection.setZOrder
// ---------------------------------------------------------------------------

/// `report.selection.setZOrder`.
#[derive(Debug)]
pub struct ReportSelectionSetZOrder;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionSetZOrderParams {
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
    #[serde(default)]
    pub before_visual: Option<String>,
    #[serde(default)]
    pub before_visual_id: Option<u64>,
    #[serde(default)]
    pub after_visual: Option<String>,
    #[serde(default)]
    pub after_visual_id: Option<u64>,
    #[serde(default)]
    pub ordered_visuals: Option<Vec<String>>,
    #[serde(default)]
    pub ordered_visual_ids: Option<Vec<u64>>,
}

impl Command for ReportSelectionSetZOrder {
    type Params = SelectionSetZOrderParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.selection.setZOrder",
            title: "Set Visual Z-Order",
            summary: "Moves a visual relative to neighbors or applies an explicit layer order using midpoint spacing.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Reorder layers",
                r#"{"docId": "d1", "page": "1", "orderedVisuals": ["v2", "v1"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, pi, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let visual = resolve_optional_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let before_visual = resolve_optional_visual_id(
            &page,
            params.before_visual.as_deref(),
            params.before_visual_id,
        )?;
        let after_visual = resolve_optional_visual_id(
            &page,
            params.after_visual.as_deref(),
            params.after_visual_id,
        )?;
        let ordered_visuals = if let Some(ref ids) = params.ordered_visual_ids {
            Some(resolve_visual_ids(&page, &[], ids)?)
        } else if let Some(ref names) = params.ordered_visuals {
            Some(resolve_visual_ids(&page, names, &[])?)
        } else {
            None
        };

        let result = session
            .execute_document_command(SetVisualZOrder {
                page: page.id,
                visual,
                before_visual,
                after_visual,
                ordered_visuals,
            })
            .await?;

        entry.canvas.clear_active_bookmark(ri);
        entry.canvas.invalidate_page_render((ri, pi));
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.selection.setTabOrder
// ---------------------------------------------------------------------------

/// `report.selection.setTabOrder`.
#[derive(Debug)]
pub struct ReportSelectionSetTabOrder;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabOrderEntryParam {
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    #[serde(default)]
    pub tab_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionSetTabOrderParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub ordered_visuals: Option<Vec<String>>,
    #[serde(default)]
    pub ordered_visual_ids: Option<Vec<u64>>,
    #[serde(default)]
    pub entries: Vec<TabOrderEntryParam>,
    #[serde(default)]
    pub reset_by_position: bool,
}

impl Command for ReportSelectionSetTabOrder {
    type Params = SelectionSetTabOrderParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.selection.setTabOrder",
            title: "Set Visual Tab Order",
            summary: "Sets explicit tab order values, hides visuals from tab order (<0), or resets by position.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Reset tab order by position",
                r#"{"docId": "d1", "page": "1", "resetByPosition": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, pi, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let ordered_visuals = if let Some(ref ids) = params.ordered_visual_ids {
            Some(resolve_visual_ids(&page, &[], ids)?)
        } else if let Some(ref names) = params.ordered_visuals {
            Some(resolve_visual_ids(&page, names, &[])?)
        } else {
            None
        };
        let mut entries = Vec::with_capacity(params.entries.len());
        for item in &params.entries {
            let id = resolve_visual_id(&page, item.visual.as_deref(), item.visual_id)?;
            entries.push((id, item.tab_order));
        }

        let result = session
            .execute_document_command(SetTabOrder {
                page: page.id,
                ordered_visuals,
                entries,
                reset_by_position: params.reset_by_position,
            })
            .await?;

        entry.canvas.clear_active_bookmark(ri);
        entry.canvas.invalidate_page_render((ri, pi));
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.selection.moveInTree
// ---------------------------------------------------------------------------

/// `report.selection.moveInTree`.
#[derive(Debug)]
pub struct ReportSelectionMoveInTree;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionMoveInTreeParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visuals: Vec<String>,
    #[serde(default)]
    pub visual_ids: Vec<u64>,
    #[serde(default)]
    pub target_group: Option<String>,
    #[serde(default)]
    pub target_group_id: Option<u64>,
    #[serde(default)]
    pub merge: bool,
}

impl Command for ReportSelectionMoveInTree {
    type Params = SelectionMoveInTreeParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.selection.moveInTree",
            title: "Move Visuals in Selection Tree",
            summary: "Moves visuals into a group, out to the page root, or merges them into an existing group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Move visual to page root",
                r#"{"docId": "d1", "page": "1", "visuals": ["v1"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, pi, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let visuals = resolve_visual_ids(&page, &params.visuals, &params.visual_ids)?;
        let target_group = resolve_optional_visual_id(
            &page,
            params.target_group.as_deref(),
            params.target_group_id,
        )?;

        let result = session
            .execute_document_command(MoveVisualInTree {
                page: page.id,
                visuals,
                target_group,
                merge: params.merge,
            })
            .await?;

        entry.canvas.clear_active_bookmark(ri);
        entry.canvas.invalidate_page_render((ri, pi));
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}
