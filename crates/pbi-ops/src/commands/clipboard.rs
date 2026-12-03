//! Report visual clipboard, delete and Format Painter commands:
//! `report.visual.delete`, `report.clipboard.copy`, `report.clipboard.cut`,
//! `report.clipboard.paste`, `report.formatPainter.apply`.

use std::collections::{HashMap, HashSet};

use pbi_core::ReportSource;
use pbi_model::{
    AddVisuals, CommandGroup, DeleteVisuals, FieldExpr, Model, ObjectId, Page, Report,
    SetVisualFormatting, Visual, VisualInteraction, names_eq,
};
use pbi_session::Session;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit::DocumentEditOut;
use super::{BASE, doc};
use crate::clipboard::{CLIPBOARD_FORMAT, CLIPBOARD_VERSION, ClipboardPayload, merge_formatting};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::resolve;
use crate::workspace::Workspace;

/// Cascade offset (page units) on consecutive pastes into the same page.
const CASCADE_STEP: f64 = 16.0;
/// Z-order step per visual layer (Power BI Desktop uses multiples of 1000).
const Z_STEP: f64 = 1000.0;
/// Tab-order step per visual.
const TAB_ORDER_STEP: i64 = 1000;

fn resolve_page(
    session: &Session,
    report_spec: Option<&str>,
    page_spec: Option<&str>,
) -> Result<(usize, Report, usize, Page), OpError> {
    let ri = resolve::report_index(session, report_spec)?;
    let report = resolve::report_at(session, ri)?;
    let pi = resolve::page_index(&report, page_spec)?;
    let page = report
        .pages
        .get(pi)
        .cloned()
        .ok_or_else(|| OpError::not_found("no such page"))?;
    Ok((ri, report, pi, page))
}

struct VisualSelection {
    ids: Vec<ObjectId>,
    names: Vec<String>,
    visuals: Vec<Visual>,
    interactions: Vec<VisualInteraction>,
    legacy_containers: Option<Vec<Value>>,
}

fn collect_selection(
    session: &Session,
    report_index: usize,
    page: &Page,
    requested: &[String],
) -> Result<VisualSelection, OpError> {
    if requested.is_empty() {
        return Err(OpError::invalid_params(
            "give at least one visual name in `visuals`",
        ));
    }

    let mut chosen = vec![false; page.visuals.len()];
    for name in requested {
        let found = resolve::visual(page, name)?;
        let idx = page
            .visuals
            .iter()
            .position(|v| std::ptr::eq(v, found))
            .ok_or_else(|| OpError::not_found(format!("no visual '{name}'")))?;
        if !chosen[idx] {
            chosen[idx] = true;
            for member in page.group_members(idx) {
                chosen[member] = true;
            }
        }
    }

    let mut indices = Vec::new();
    let mut ids = Vec::new();
    let mut names = Vec::new();
    let mut name_set = HashSet::new();
    for (i, v) in page.visuals.iter().enumerate() {
        if chosen[i] {
            indices.push(i);
            ids.push(v.id);
            names.push(v.name.clone());
            name_set.insert(v.name.as_str());
        }
    }

    let mut visuals = Vec::with_capacity(indices.len());
    for &i in &indices {
        let orig = &page.visuals[i];
        let mut cloned = orig.clone();
        cloned.id = ObjectId::UNASSIGNED;
        for f in &mut cloned.filters {
            f.id = ObjectId::UNASSIGNED;
        }
        // If a child visual was copied without its parent group, promote it to
        // a top-level visual in page coordinates.
        if let Some(parent) = cloned.parent_group_name.as_deref()
            && !name_set.contains(parent)
        {
            if page.is_group_relative(orig) {
                let rect = page.page_rect(orig);
                cloned.position.x = rect.x;
                cloned.position.y = rect.y;
            }
            cloned.parent_group_name = None;
        }
        visuals.push(cloned);
    }

    let interactions = page
        .visual_interactions
        .iter()
        .filter(|vi| name_set.contains(vi.source.as_str()) && name_set.contains(vi.target.as_str()))
        .cloned()
        .collect();

    let legacy_containers = extract_legacy_containers(session, report_index, &page.name, &names);

    Ok(VisualSelection {
        ids,
        names,
        visuals,
        interactions,
        legacy_containers,
    })
}

fn extract_legacy_containers(
    session: &Session,
    report_index: usize,
    page_name: &str,
    names: &[String],
) -> Option<Vec<Value>> {
    let opened = session.opened();
    let ReportSource::Legacy { report, .. } = opened.report_sources.get(report_index)? else {
        return None;
    };
    let sections = report.layout.sections.as_ref()?;
    let si = sections
        .iter()
        .position(|s| s.name.as_deref() == Some(page_name))?;
    let containers = sections[si].visual_containers.as_ref()?;
    let sec_parts = report.sections.get(si)?;
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let vi = sec_parts
            .visuals
            .iter()
            .position(|vp| vp.config.as_ref().and_then(|c| c.name.as_deref()) == Some(name))?;
        let vc = containers.get(vi)?;
        out.push(serde_json::to_value(vc).ok()?);
    }
    Some(out)
}

fn build_payload(
    doc_id: &str,
    report_name: &str,
    page_name: &str,
    sel: VisualSelection,
) -> ClipboardPayload {
    ClipboardPayload {
        format: CLIPBOARD_FORMAT.to_owned(),
        version: CLIPBOARD_VERSION,
        source_doc_id: doc_id.to_owned(),
        source_report: report_name.to_owned(),
        source_page: page_name.to_owned(),
        paste_count: 0,
        visuals: sel.visuals,
        interactions: sel.interactions,
        legacy_containers: sel.legacy_containers,
    }
}

// ---------------------------------------------------------------------------
// report.visual.delete
// ---------------------------------------------------------------------------

/// `report.visual.delete`.
#[derive(Debug)]
pub struct ReportVisualDelete;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteVisualsParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report.
    #[serde(default)]
    pub report: Option<String>,
    /// Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page.
    #[serde(default)]
    pub page: Option<String>,
    /// Names of the visuals (or visual groups) to delete.
    pub visuals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteVisualsOut {
    pub changed: bool,
    pub revision: u64,
    pub dirty: bool,
    pub changed_object_ids: Vec<u64>,
    /// Names of all deleted visuals (groups expand to include their members).
    pub deleted: Vec<String>,
}

impl Command for ReportVisualDelete {
    type Params = DeleteVisualsParams;
    type Output = DeleteVisualsOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.delete",
            title: "Delete visuals",
            summary: "Deletes one or more visuals or visual groups (and their internal interactions) as one undoable edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Delete a visual",
                r#"{"docId": "d1", "page": "1", "visuals": ["f7a9c9413fef68532313"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, _report, pi, page) =
            resolve_page(session, params.report.as_deref(), params.page.as_deref())?;
        let sel = collect_selection(session, ri, &page, &params.visuals)?;
        let result = session
            .execute_document_command(DeleteVisuals {
                page: page.id,
                visuals: sel.ids,
            })
            .await?;
        entry
            .canvas
            .invalidate_removed_visuals((ri, pi), &sel.names);
        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        Ok(DeleteVisualsOut {
            changed: edit.changed,
            revision: edit.revision,
            dirty: edit.dirty,
            changed_object_ids: edit.changed_object_ids,
            deleted: sel.names,
        })
    }
}

// ---------------------------------------------------------------------------
// report.clipboard.copy
// ---------------------------------------------------------------------------

/// `report.clipboard.copy`.
#[derive(Debug)]
pub struct ReportClipboardCopy;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyVisualsParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report.
    #[serde(default)]
    pub report: Option<String>,
    /// Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page.
    #[serde(default)]
    pub page: Option<String>,
    /// Names of the visuals (or visual groups) to copy.
    pub visuals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardCopyOut {
    /// Names of all copied visuals (groups expand to include their members).
    pub visuals: Vec<String>,
    /// Structured clipboard payload (`dashcraft.visuals` v1).
    pub payload: ClipboardPayload,
}

impl Command for ReportClipboardCopy {
    type Params = CopyVisualsParams;
    type Output = ClipboardCopyOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.clipboard.copy",
            title: "Copy visuals",
            summary: "Copies one or more visuals or visual groups to the workspace clipboard and returns the structured payload.",
            category: Category::Edit,
            examples: &[(
                "Copy a visual",
                r#"{"docId": "d1", "page": "1", "visuals": ["f7a9c9413fef68532313"]}"#,
            )],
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
        let (ri, report, _pi, page) =
            resolve_page(session, params.report.as_deref(), params.page.as_deref())?;
        let sel = collect_selection(session, ri, &page, &params.visuals)?;
        let names = sel.names.clone();
        let payload = build_payload(entry.id(), &report.name, &page.name, sel);
        ws.set_clipboard(Some(payload.clone()));
        Ok(ClipboardCopyOut {
            visuals: names,
            payload,
        })
    }
}

// ---------------------------------------------------------------------------
// report.clipboard.cut
// ---------------------------------------------------------------------------

/// `report.clipboard.cut`.
#[derive(Debug)]
pub struct ReportClipboardCut;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardCutOut {
    pub changed: bool,
    pub revision: u64,
    pub dirty: bool,
    pub changed_object_ids: Vec<u64>,
    /// Names of all cut visuals (groups expand to include their members).
    pub visuals: Vec<String>,
    /// Structured clipboard payload (`dashcraft.visuals` v1).
    pub payload: ClipboardPayload,
}

impl Command for ReportClipboardCut {
    type Params = CopyVisualsParams;
    type Output = ClipboardCutOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.clipboard.cut",
            title: "Cut visuals",
            summary: "Copies one or more visuals or visual groups to the clipboard and deletes them as one undoable edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Cut a visual",
                r#"{"docId": "d1", "page": "1", "visuals": ["f7a9c9413fef68532313"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, report, pi, page) =
            resolve_page(session, params.report.as_deref(), params.page.as_deref())?;
        let sel = collect_selection(session, ri, &page, &params.visuals)?;
        let ids = sel.ids.clone();
        let names = sel.names.clone();
        let payload = build_payload(entry.id(), &report.name, &page.name, sel);
        ws.set_clipboard(Some(payload.clone()));

        let result = session
            .execute_document_command(DeleteVisuals {
                page: page.id,
                visuals: ids,
            })
            .await?;
        entry.canvas.invalidate_removed_visuals((ri, pi), &names);
        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        Ok(ClipboardCutOut {
            changed: edit.changed,
            revision: edit.revision,
            dirty: edit.dirty,
            changed_object_ids: edit.changed_object_ids,
            visuals: names,
            payload,
        })
    }
}

// ---------------------------------------------------------------------------
// report.clipboard.paste
// ---------------------------------------------------------------------------

/// `report.clipboard.paste`.
#[derive(Debug)]
pub struct ReportClipboardPaste;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasteOffset {
    /// Horizontal offset in page units.
    pub x: f64,
    /// Vertical offset in page units.
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasteVisualsParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Target report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report.
    #[serde(default)]
    pub report: Option<String>,
    /// Target page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page.
    #[serde(default)]
    pub page: Option<String>,
    /// Optional structured clipboard payload; defaults to the workspace clipboard.
    #[serde(default)]
    pub payload: Option<ClipboardPayload>,
    /// Explicit position delta (page units). Default: `+16, +16` cascade on the same source page, `0, 0` elsewhere.
    #[serde(default)]
    pub offset: Option<PasteOffset>,
    /// Explicit names to assign to the pasted visuals (must match `payload.visuals.len()`).
    #[serde(default)]
    pub names: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardPasteOut {
    pub changed: bool,
    pub revision: u64,
    pub dirty: bool,
    pub changed_object_ids: Vec<u64>,
    /// Names assigned to the newly pasted visuals, in order.
    pub visuals: Vec<String>,
    /// Field reference warnings against the target semantic model, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

impl Command for ReportClipboardPaste {
    type Params = PasteVisualsParams;
    type Output = ClipboardPasteOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.clipboard.paste",
            title: "Paste visuals",
            summary: "Pastes visuals from the workspace clipboard or a payload onto a report page as one undoable edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Paste from workspace clipboard",
                r#"{"docId": "d1", "page": "1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, report, pi, page) =
            resolve_page(session, params.report.as_deref(), params.page.as_deref())?;

        let from_workspace = params.payload.is_none();
        let payload = match params.payload {
            Some(p) => p,
            None => ws.clipboard().ok_or_else(|| {
                OpError::invalid_params(
                    "the clipboard is empty; copy or cut visuals first, or pass `payload`",
                )
            })?,
        };
        validate_payload(&payload)?;

        if let Some(off) = params.offset
            && (!off.x.is_finite() || !off.y.is_finite())
        {
            return Err(OpError::invalid_params("offset x and y must be finite"));
        }

        let assigned_names = assign_paste_names(session, &page, &payload.visuals, params.names)?;
        let name_map: HashMap<&str, String> = payload
            .visuals
            .iter()
            .zip(&assigned_names)
            .map(|(v, new_name)| (v.name.as_str(), new_name.clone()))
            .collect();

        let same_page = payload.source_doc_id == entry.id()
            && payload.source_report == report.name
            && payload.source_page == page.name;

        let requested_delta = match params.offset {
            Some(off) => (off.x, off.y),
            None if same_page => {
                let step = f64::from(payload.paste_count.saturating_add(1)) * CASCADE_STEP;
                (step, step)
            }
            None => (0.0, 0.0),
        };

        let temp_page = Page {
            visuals: payload.visuals.clone(),
            ..Page::default()
        };
        let (dx, dy) = clamp_delta_to_page(&temp_page, page.width, page.height, requested_delta);

        let mut new_visuals = build_pasted_visuals(
            &temp_page,
            &page,
            &payload.visuals,
            &assigned_names,
            &name_map,
            (dx, dy),
        );
        let new_interactions = remap_interactions(&payload.interactions, &name_map);

        // Validate field references against the target model (non-fatal warnings).
        let document = session.document();
        let warnings = collect_field_warnings(document.model.as_ref(), &report, &new_visuals);

        // Clean legacy numeric container ID so pasted legacy visuals do not duplicate IDs.
        for v in &mut new_visuals {
            v.extra.shift_remove("id");
        }

        // Record deterministic replay parameters for the recovery journal before running.
        entry.set_journal_params(json!({
            "docId": entry.id(),
            "report": report.name,
            "page": page.name,
            "payload": payload,
            "offset": { "x": dx, "y": dy },
            "names": assigned_names,
        }));

        let result = session
            .execute_document_command(AddVisuals {
                page: page.id,
                visuals: new_visuals,
                interactions: new_interactions,
            })
            .await?;

        if from_workspace && same_page {
            ws.with_clipboard_mut(|slot| {
                if let Some(cb) = slot.as_mut()
                    && cb.source_doc_id == payload.source_doc_id
                    && cb.source_report == payload.source_report
                    && cb.source_page == payload.source_page
                {
                    cb.paste_count = cb.paste_count.saturating_add(1);
                }
            });
        }

        entry.canvas.invalidate_page_render((ri, pi));
        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        Ok(ClipboardPasteOut {
            changed: edit.changed,
            revision: edit.revision,
            dirty: edit.dirty,
            changed_object_ids: edit.changed_object_ids,
            visuals: assigned_names,
            warnings,
        })
    }
}

fn validate_payload(payload: &ClipboardPayload) -> Result<(), OpError> {
    if payload.format != CLIPBOARD_FORMAT {
        return Err(OpError::invalid_params(format!(
            "unsupported clipboard format '{}': expected '{CLIPBOARD_FORMAT}'",
            payload.format
        )));
    }
    if payload.version != CLIPBOARD_VERSION {
        return Err(OpError::unsupported(format!(
            "unsupported clipboard version {}: expected {CLIPBOARD_VERSION}",
            payload.version
        )));
    }
    if payload.visuals.is_empty() {
        return Err(OpError::invalid_params(
            "clipboard payload contains no visuals",
        ));
    }
    Ok(())
}

fn assign_paste_names(
    session: &Session,
    page: &Page,
    visuals: &[Visual],
    explicit: Option<Vec<String>>,
) -> Result<Vec<String>, OpError> {
    let existing: HashSet<String> = page.visuals.iter().map(|v| v.name.to_lowercase()).collect();
    if let Some(names) = explicit {
        if names.len() != visuals.len() {
            return Err(OpError::invalid_params(format!(
                "`names` has {} item(s), expected {}",
                names.len(),
                visuals.len()
            )));
        }
        let mut seen = HashSet::with_capacity(names.len());
        for name in &names {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err(OpError::invalid_params("visual name cannot be empty"));
            }
            let key = name.to_lowercase();
            if existing.contains(&key) {
                return Err(OpError::invalid_params(format!(
                    "visual '{name}' already exists on page '{}'",
                    page.name
                )));
            }
            if !seen.insert(key) {
                return Err(OpError::invalid_params(format!(
                    "duplicate visual name '{name}' in `names`"
                )));
            }
        }
        return Ok(names);
    }

    let mut taken = existing;
    let mut out = Vec::with_capacity(visuals.len());
    for _ in visuals {
        let mut candidate = session.new_visual_name();
        while !taken.insert(candidate.to_lowercase()) {
            candidate = session.new_visual_name();
        }
        out.push(candidate);
    }
    Ok(out)
}

fn clamp_delta_to_page(
    temp_page: &Page,
    page_width: f64,
    page_height: f64,
    (dx, dy): (f64, f64),
) -> (f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_right = f64::NEG_INFINITY;
    let mut max_bottom = f64::NEG_INFINITY;
    for v in &temp_page.visuals {
        let r = temp_page.page_rect(v);
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_right = max_right.max(r.x + r.width);
        max_bottom = max_bottom.max(r.y + r.height);
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return (dx, dy);
    }

    let clamp_axis = |min_v: f64, max_v: f64, page_len: f64, delta: f64| -> f64 {
        let span = max_v - min_v;
        if page_len > 0.0 && span <= page_len {
            let new_min = (min_v + delta).clamp(0.0, page_len - span);
            new_min - min_v
        } else {
            let new_min = (min_v + delta).max(0.0);
            new_min - min_v
        }
    };

    (
        clamp_axis(min_x, max_right, page_width, dx),
        clamp_axis(min_y, max_bottom, page_height, dy),
    )
}

fn build_pasted_visuals(
    temp_page: &Page,
    target_page: &Page,
    src_visuals: &[Visual],
    assigned_names: &[String],
    name_map: &HashMap<&str, String>,
    (dx, dy): (f64, f64),
) -> Vec<Visual> {
    let base_z = target_page
        .visuals
        .iter()
        .map(|v| v.position.z)
        .filter(|z| z.is_finite())
        .fold(0.0_f64, f64::max)
        + if target_page.visuals.is_empty() {
            0.0
        } else {
            Z_STEP
        };

    let mut z_order: Vec<usize> = (0..src_visuals.len()).collect();
    z_order.sort_by(|&a, &b| {
        src_visuals[a]
            .position
            .z
            .total_cmp(&src_visuals[b].position.z)
            .then_with(|| a.cmp(&b))
    });
    let mut z_ranks = vec![0usize; src_visuals.len()];
    for (rank, idx) in z_order.into_iter().enumerate() {
        z_ranks[idx] = rank;
    }

    let base_tab = target_page
        .visuals
        .iter()
        .filter_map(|v| v.position.tab_order)
        .max()
        .map_or(0, |m| m.saturating_add(TAB_ORDER_STEP));

    let mut tab_order_indices: Vec<usize> = (0..src_visuals.len()).collect();
    tab_order_indices.sort_by(|&a, &b| {
        let ta = src_visuals[a].position.tab_order.unwrap_or(i64::MAX);
        let tb = src_visuals[b].position.tab_order.unwrap_or(i64::MAX);
        ta.cmp(&tb).then_with(|| a.cmp(&b))
    });
    let mut tab_ranks = vec![0usize; src_visuals.len()];
    for (rank, idx) in tab_order_indices.into_iter().enumerate() {
        tab_ranks[idx] = rank;
    }

    let mut out = Vec::with_capacity(src_visuals.len());
    for (i, orig) in src_visuals.iter().enumerate() {
        let mut cloned = orig.clone();
        cloned.id = ObjectId::UNASSIGNED;
        cloned.name = assigned_names[i].clone();
        for f in &mut cloned.filters {
            f.id = ObjectId::UNASSIGNED;
        }
        cloned.parent_group_name = cloned
            .parent_group_name
            .as_deref()
            .and_then(|parent| name_map.get(parent).cloned());

        // Relative children keep their offset relative to their pasted parent
        // group; top-level visuals and page-unit children shift by (dx, dy).
        let is_relative = cloned.parent_group_name.is_some() && temp_page.is_group_relative(orig);
        if !is_relative {
            cloned.position.x += dx;
            cloned.position.y += dy;
        }

        #[allow(clippy::cast_precision_loss)]
        {
            cloned.position.z = base_z + (z_ranks[i] as f64) * Z_STEP;
        }
        let rank_i64 = i64::try_from(tab_ranks[i]).unwrap_or(i64::MAX);
        cloned.position.tab_order =
            Some(base_tab.saturating_add(rank_i64.saturating_mul(TAB_ORDER_STEP)));

        out.push(cloned);
    }
    out
}

fn remap_interactions(
    interactions: &[VisualInteraction],
    name_map: &HashMap<&str, String>,
) -> Vec<VisualInteraction> {
    interactions
        .iter()
        .filter_map(|vi| {
            Some(VisualInteraction {
                source: name_map.get(vi.source.as_str())?.clone(),
                target: name_map.get(vi.target.as_str())?.clone(),
                kind: vi.kind.clone(),
            })
        })
        .collect()
}

fn collect_field_warnings(
    model: Option<&Model>,
    report: &Report,
    visuals: &[Visual],
) -> Vec<String> {
    let Some(model) = model else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut warnings = Vec::new();
    for v in visuals {
        v.visit_fields(&mut |field| {
            if let Some(msg) = check_field(model, report, &v.name, field)
                && seen.insert(msg.clone())
            {
                warnings.push(msg);
            }
        });
    }
    warnings
}

fn check_field(
    model: &Model,
    report: &Report,
    visual_name: &str,
    field: &FieldExpr,
) -> Option<String> {
    match field.base() {
        FieldExpr::Column { entity, property } => {
            let Some(table) = model.table(entity) else {
                return Some(format!(
                    "visual '{visual_name}': table '{entity}' does not exist in the target model"
                ));
            };
            if table.column(property).is_none() {
                return Some(format!(
                    "visual '{visual_name}': column '{}[{property}]' does not exist in the target model",
                    table.name
                ));
            }
            None
        }
        FieldExpr::Measure { entity, property } => {
            if report
                .measures
                .iter()
                .any(|m| names_eq(&m.table, entity) && names_eq(&m.name, property))
            {
                return None;
            }
            let Some(table) = model.table(entity) else {
                return Some(format!(
                    "visual '{visual_name}': table '{entity}' does not exist in the target model"
                ));
            };
            if table.measure(property).is_none() {
                return Some(format!(
                    "visual '{visual_name}': measure '{}[{property}]' does not exist in the target model",
                    table.name
                ));
            }
            None
        }
        FieldExpr::HierarchyLevel {
            entity,
            hierarchy,
            level,
            variation,
        } => {
            let Some(table) = model.table(entity) else {
                return Some(format!(
                    "visual '{visual_name}': table '{entity}' does not exist in the target model"
                ));
            };
            if let Some(var) = variation {
                if table.column(&var.property).is_none() {
                    return Some(format!(
                        "visual '{visual_name}': column '{}[{}]' does not exist in the target model",
                        table.name, var.property
                    ));
                }
                return None;
            }
            let Some(h) = table.hierarchy(hierarchy) else {
                return Some(format!(
                    "visual '{visual_name}': hierarchy '{hierarchy}' does not exist on table '{}'",
                    table.name
                ));
            };
            if h.level(level).is_none() {
                return Some(format!(
                    "visual '{visual_name}': level '{level}' does not exist in hierarchy '{}[{hierarchy}]'",
                    table.name
                ));
            }
            None
        }
        FieldExpr::Aggregation { .. } | FieldExpr::Literal(_) | FieldExpr::Unknown(_) => None,
    }
}

// ---------------------------------------------------------------------------
// report.formatPainter.apply
// ---------------------------------------------------------------------------

/// `report.formatPainter.apply`.
#[derive(Debug)]
pub struct ReportFormatPainterApply;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FormatPainterApplyParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Source report: name or 1-based index. Default: the first report.
    #[serde(default)]
    pub source_report: Option<String>,
    /// Source page: internal name, display name or 1-based index. Default: the active page.
    #[serde(default)]
    pub source_page: Option<String>,
    /// Source visual name (must be a single visual, not a visual group).
    pub source_visual: String,
    /// Target report: name or 1-based index. Default: `sourceReport` (or the first report).
    #[serde(default)]
    pub target_report: Option<String>,
    /// Target page: internal name, display name or 1-based index. Default: the active page.
    #[serde(default)]
    pub target_page: Option<String>,
    /// Target visual or visual group name (a group formats all member visuals in one undo step).
    pub target_visual: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FormatPainterApplyOut {
    pub changed: bool,
    pub revision: u64,
    pub dirty: bool,
    pub changed_object_ids: Vec<u64>,
    /// Names of the visuals whose formatting was updated.
    pub applied_to: Vec<String>,
}

impl Command for ReportFormatPainterApply {
    type Params = FormatPainterApplyParams;
    type Output = FormatPainterApplyOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.formatPainter.apply",
            title: "Apply Format Painter",
            summary: "Copies formatting from a source visual onto a target visual or visual group (cascading to group members) in one undoable edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Copy formatting between visuals",
                r#"{"docId": "d1", "sourcePage": "1", "sourceVisual": "f7a9c9413fef68532313", "targetPage": "1", "targetVisual": "569b9ae1b4cfad5aa48d"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();

        let (src_ri, _src_report, src_pi, src_page) = resolve_page(
            session,
            params.source_report.as_deref(),
            params.source_page.as_deref(),
        )?;
        let src_visual = resolve::visual(&src_page, &params.source_visual)?.clone();
        if src_visual.is_group() {
            return Err(OpError::invalid_params(format!(
                "source visual '{}' is a visual group; Format Painter requires a single visual as source",
                src_visual.name
            )));
        }
        let src_idx = src_page
            .visuals
            .iter()
            .position(|v| v.name == src_visual.name)
            .ok_or_else(|| OpError::not_found("source visual not found"))?;

        let target_report_spec = params
            .target_report
            .as_deref()
            .or(params.source_report.as_deref());
        let (dst_ri, _dst_report, dst_pi, dst_page) =
            resolve_page(session, target_report_spec, params.target_page.as_deref())?;
        let dst_ref = resolve::visual(&dst_page, &params.target_visual)?;
        let dst_idx = dst_page
            .visuals
            .iter()
            .position(|v| std::ptr::eq(v, dst_ref))
            .ok_or_else(|| OpError::not_found("target visual not found"))?;

        let target_indices: Vec<usize> = if dst_ref.is_group() {
            dst_page
                .group_members(dst_idx)
                .into_iter()
                .filter(|&i| !dst_page.visuals[i].is_group())
                .collect()
        } else {
            vec![dst_idx]
        };

        let mut group = CommandGroup::new("Format painter");
        let mut applied_to = Vec::new();
        for i in target_indices {
            if (src_ri, src_pi, src_idx) == (dst_ri, dst_pi, i) {
                continue;
            }
            let Some(target) = dst_page.visuals.get(i) else {
                continue;
            };
            let (objects, container_objects) = merge_formatting(&src_visual, target);
            if objects != target.objects || container_objects != target.container_objects {
                group.commands.push(Box::new(SetVisualFormatting {
                    visual: target.id,
                    objects,
                    container_objects,
                }));
                applied_to.push(target.name.clone());
            }
        }

        if group.commands.is_empty() {
            let history = session.document_history();
            return Ok(FormatPainterApplyOut {
                changed: false,
                revision: history.revision,
                dirty: history.dirty,
                changed_object_ids: Vec::new(),
                applied_to: Vec::new(),
            });
        }

        let result = session.execute_document_command(group).await?;
        entry.canvas.invalidate_page_render((dst_ri, dst_pi));
        let edit = DocumentEditOut::committed(ctx, &entry, &result);
        Ok(FormatPainterApplyOut {
            changed: edit.changed,
            revision: edit.revision,
            dirty: edit.dirty,
            changed_object_ids: edit.changed_object_ids,
            applied_to,
        })
    }
}
