//! Reversible formatting, arrangement, interaction, mobile-layout,
//! bookmark, and slicer-sync commands for reports, pages, and visuals.

use std::mem;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::rename::validate_name;
use super::{Applied, ChangeEvent, Command, CommandError, expect_kind};
use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::names::names_eq;
use crate::props::PropValue;
use crate::report::{
    Bookmark, InteractionKind, Position, Visual, VisualInteraction, VisualKind, VisualMobileState,
};

// ---------------------------------------------------------------------------
// JSON objects helper (Power BI `{ "<card>": [ { "properties": { ... }, "selector"?: ... } ] }`)
// ---------------------------------------------------------------------------

fn upsert_object_property(
    root: &mut Value,
    card: &str,
    property: &str,
    selector_metadata: Option<&str>,
    value: Option<Value>,
) {
    if !root.is_object() {
        if value.is_none() {
            return;
        }
        *root = Value::Object(Map::new());
    }
    let Some(obj) = root.as_object_mut() else {
        return;
    };

    if value.is_none() {
        let Some(entries) = obj.get_mut(card).and_then(Value::as_array_mut) else {
            return;
        };
        for entry in entries.iter_mut() {
            let matches_selector = match selector_metadata {
                Some(meta) => {
                    entry
                        .get("selector")
                        .and_then(|s| s.get("metadata"))
                        .and_then(Value::as_str)
                        == Some(meta)
                }
                None => entry.get("selector").is_none(),
            };
            if matches_selector
                && let Some(props) = entry.get_mut("properties").and_then(Value::as_object_mut)
            {
                props.remove(property);
            }
        }
        entries.retain(|e| {
            e.get("properties")
                .and_then(Value::as_object)
                .is_some_and(|p| !p.is_empty())
        });
        if entries.is_empty() {
            obj.remove(card);
        }
        if obj.is_empty() {
            *root = Value::Null;
        }
        return;
    }

    let Some(val) = value else {
        return;
    };
    let entries = obj
        .entry(card.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !entries.is_array() {
        *entries = Value::Array(Vec::new());
    }
    let Some(arr) = entries.as_array_mut() else {
        return;
    };
    let existing = arr.iter_mut().find(|entry| match selector_metadata {
        Some(meta) => {
            entry
                .get("selector")
                .and_then(|s| s.get("metadata"))
                .and_then(Value::as_str)
                == Some(meta)
        }
        None => entry.get("selector").is_none(),
    });
    if let Some(entry) = existing {
        if !entry.is_object() {
            *entry = json!({});
        }
        let Some(entry_obj) = entry.as_object_mut() else {
            return;
        };
        let props = entry_obj
            .entry("properties")
            .or_insert_with(|| Value::Object(Map::new()));
        if !props.is_object() {
            *props = Value::Object(Map::new());
        }
        if let Some(props_obj) = props.as_object_mut() {
            props_obj.insert(property.to_owned(), val);
        }
    } else {
        let mut entry = Map::new();
        let mut props = Map::new();
        props.insert(property.to_owned(), val);
        entry.insert("properties".to_owned(), Value::Object(props));
        if let Some(meta) = selector_metadata {
            entry.insert("selector".to_owned(), json!({ "metadata": meta }));
        }
        arr.push(Value::Object(entry));
    }
}

// ---------------------------------------------------------------------------
// SetVisualFormat (objects / container_objects)
// ---------------------------------------------------------------------------

/// Sets or resets a single formatting property on a visual (`objects` or `containerObjects`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualFormat {
    pub visual: ObjectId,
    pub container: bool,
    pub card: String,
    pub property: String,
    pub selector_metadata: Option<String>,
    pub value: Option<Value>,
}

impl Command for SetVisualFormat {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        if self.card.trim().is_empty() || self.property.trim().is_empty() {
            return Err(CommandError::Rejected(
                "card and property must not be empty".into(),
            ));
        }
        let v = &mut doc.reports[report].pages[page].visuals[visual];
        v.extra.shift_remove("autoSelectVisualType");
        let target = if self.container {
            &mut v.container_objects
        } else {
            &mut v.objects
        };
        let prev = target.clone();
        upsert_object_property(
            target,
            &self.card,
            &self.property,
            self.selector_metadata.as_deref(),
            self.value.clone(),
        );
        Ok(Applied::new(
            RestoreVisualObjects {
                visual: self.visual,
                container: self.container,
                objects: prev,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.visual }],
        ))
    }

    fn label(&self) -> String {
        if self.value.is_some() {
            format!("Format {}.{}", self.card, self.property)
        } else {
            format!("Reset {}.{}", self.card, self.property)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreVisualObjects {
    visual: ObjectId,
    container: bool,
    objects: Value,
    label: String,
}

impl Command for RestoreVisualObjects {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let v = &mut doc.reports[report].pages[page].visuals[visual];
        v.extra.shift_remove("autoSelectVisualType");
        let target = if self.container {
            &mut v.container_objects
        } else {
            &mut v.objects
        };
        let prev = mem::replace(target, self.objects.clone());
        Ok(Applied::new(
            RestoreVisualObjects {
                visual: self.visual,
                container: self.container,
                objects: prev,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.visual }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

// ---------------------------------------------------------------------------
// SetPageFormat
// ---------------------------------------------------------------------------

/// Sets or resets a page formatting property (`Page.objects`), syncing `width` / `height`.
#[derive(Debug, Clone, PartialEq)]
pub struct SetPageFormat {
    pub page: ObjectId,
    pub card: String,
    pub property: String,
    pub value: Option<Value>,
}

impl Command for SetPageFormat {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if self.card.trim().is_empty() || self.property.trim().is_empty() {
            return Err(CommandError::Rejected(
                "card and property must not be empty".into(),
            ));
        }
        let p = &mut doc.reports[report].pages[page];
        let prev_objects = p.objects.clone();
        let prev_width = p.width;
        let prev_height = p.height;

        upsert_object_property(
            &mut p.objects,
            &self.card,
            &self.property,
            None,
            self.value.clone(),
        );
        if self.card == "pageSize"
            && let Some(val) = &self.value
            && let Some(n) = val.as_f64().or_else(|| {
                val.get("expr")
                    .and_then(|e| e.get("Literal"))
                    .and_then(|l| l.get("Value"))
                    .and_then(Value::as_str)
                    .and_then(|s| s.trim_end_matches('D').parse::<f64>().ok())
            })
            && n.is_finite()
            && n > 0.0
        {
            if self.property == "width" {
                p.width = n;
            } else if self.property == "height" {
                p.height = n;
            }
        }
        Ok(Applied::new(
            RestorePageFormat {
                page: self.page,
                objects: prev_objects,
                width: prev_width,
                height: prev_height,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        format!("Format page {}.{}", self.card, self.property)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePageFormat {
    page: ObjectId,
    objects: Value,
    width: f64,
    height: f64,
    label: String,
}

impl Command for RestorePageFormat {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev_objects = mem::replace(&mut p.objects, self.objects.clone());
        let prev_width = mem::replace(&mut p.width, self.width);
        let prev_height = mem::replace(&mut p.height, self.height);
        Ok(Applied::new(
            RestorePageFormat {
                page: self.page,
                objects: prev_objects,
                width: prev_width,
                height: prev_height,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

// ---------------------------------------------------------------------------
// SetVisualInteractions
// ---------------------------------------------------------------------------

/// Sets or clears explicit visual-to-visual interactions on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualInteractions {
    pub page: ObjectId,
    pub source_visual: String,
    pub target_visual: String,
    pub kind: Option<InteractionKind>,
}

impl Command for SetVisualInteractions {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        if p.visual(&self.source_visual).is_none() {
            return Err(CommandError::Rejected(format!(
                "source visual '{}' not found",
                self.source_visual
            )));
        }
        if p.visual(&self.target_visual).is_none() {
            return Err(CommandError::Rejected(format!(
                "target visual '{}' not found",
                self.target_visual
            )));
        }
        if self.source_visual == self.target_visual {
            return Err(CommandError::Rejected(
                "source and target visual must differ".into(),
            ));
        }

        let prev = p.visual_interactions.clone();
        p.visual_interactions
            .retain(|i| !(i.source == self.source_visual && i.target == self.target_visual));
        if let Some(kind) = &self.kind {
            p.visual_interactions.push(VisualInteraction {
                source: self.source_visual.clone(),
                target: self.target_visual.clone(),
                kind: kind.clone(),
            });
        }
        Ok(Applied::new(
            RestorePageInteractions {
                page: self.page,
                interactions: prev,
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        "Edit visual interactions".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePageInteractions {
    page: ObjectId,
    interactions: Vec<VisualInteraction>,
}

impl Command for RestorePageInteractions {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev = mem::replace(&mut p.visual_interactions, self.interactions.clone());
        Ok(Applied::new(
            RestorePageInteractions {
                page: self.page,
                interactions: prev,
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        "Edit visual interactions".to_owned()
    }
}

// ---------------------------------------------------------------------------
// SetVisualExtraProp / SetPageExtraProp
// ---------------------------------------------------------------------------

/// Sets or removes a property in `Visual.extra` (e.g. `drillFilterOtherVisuals`, `syncGroup`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualExtraProp {
    pub visual: ObjectId,
    pub key: String,
    pub value: Option<PropValue>,
    pub label_text: String,
}

impl Command for SetVisualExtraProp {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let v = &mut doc.reports[report].pages[page].visuals[visual];
        let prev = v.extra.get(&self.key).cloned();
        match &self.value {
            Some(val) => {
                v.extra.insert(self.key.clone(), val.clone());
            }
            None => {
                v.extra.shift_remove(&self.key);
            }
        }
        Ok(Applied::new(
            SetVisualExtraProp {
                visual: self.visual,
                key: self.key.clone(),
                value: prev,
                label_text: self.label_text.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.visual }],
        ))
    }

    fn label(&self) -> String {
        self.label_text.clone()
    }
}

/// Sets or removes a property in `Page.extra` (e.g. `mobileLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetPageExtraProp {
    pub page: ObjectId,
    pub key: String,
    pub value: Option<PropValue>,
    pub label_text: String,
}

impl Command for SetPageExtraProp {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev = p.extra.get(&self.key).cloned();
        match &self.value {
            Some(val) => {
                p.extra.insert(self.key.clone(), val.clone());
            }
            None => {
                p.extra.shift_remove(&self.key);
            }
        }
        Ok(Applied::new(
            SetPageExtraProp {
                page: self.page,
                key: self.key.clone(),
                value: prev,
                label_text: self.label_text.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        self.label_text.clone()
    }
}

/// Atomically replaces the mobile layout of a page (`Visual.mobile` for all
/// visuals on the page) in a single undo/redo step.
///
/// Visuals present in `layouts` keep their existing `schema`, `objects`,
/// `container_objects`, and `extra` if already placed, while visuals omitted
/// from `layouts` have `mobile` cleared to `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct SetPageMobileLayout {
    pub page: ObjectId,
    pub layouts: Vec<(ObjectId, Position)>,
}

impl Command for SetPageMobileLayout {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];

        // Validate all target visual IDs and reject duplicates before mutating.
        for (i, (id, _)) in self.layouts.iter().enumerate() {
            if !p.visuals.iter().any(|v| v.id == *id) {
                return Err(CommandError::NotFound(*id));
            }
            if self.layouts[..i].iter().any(|(prev_id, _)| prev_id == id) {
                return Err(CommandError::Rejected(format!(
                    "duplicate visual {id:?} in mobile layout"
                )));
            }
        }

        let prev_states: Vec<(ObjectId, Option<Box<VisualMobileState>>)> =
            p.visuals.iter().map(|v| (v.id, v.mobile.clone())).collect();

        let mut events = Vec::new();
        for v in &mut p.visuals {
            let next_pos = self
                .layouts
                .iter()
                .find(|(id, _)| *id == v.id)
                .map(|(_, pos)| pos);
            let changed = match (next_pos, &mut v.mobile) {
                (Some(pos), Some(existing)) => {
                    if existing.position != *pos {
                        existing.position = pos.clone();
                        true
                    } else {
                        false
                    }
                }
                (Some(pos), None) => {
                    v.mobile = Some(Box::new(VisualMobileState {
                        position: pos.clone(),
                        ..VisualMobileState::default()
                    }));
                    true
                }
                (None, Some(_)) => {
                    v.mobile = None;
                    true
                }
                (None, None) => false,
            };
            if changed {
                events.push(ChangeEvent::ObjectChanged { id: v.id });
            }
        }
        if !events.is_empty() {
            events.push(ChangeEvent::ObjectChanged { id: self.page });
        }

        Ok(Applied::new(
            RestorePageMobileLayout {
                page: self.page,
                states: prev_states,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Set mobile layout".into()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePageMobileLayout {
    page: ObjectId,
    states: Vec<(ObjectId, Option<Box<VisualMobileState>>)>,
}

impl Command for RestorePageMobileLayout {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev_states: Vec<(ObjectId, Option<Box<VisualMobileState>>)> =
            p.visuals.iter().map(|v| (v.id, v.mobile.clone())).collect();

        let mut events = Vec::new();
        for (id, state) in &self.states {
            if let Some(v) = p.visuals.iter_mut().find(|v| v.id == *id)
                && v.mobile != *state
            {
                v.mobile = state.clone();
                events.push(ChangeEvent::ObjectChanged { id: *id });
            }
        }
        if !events.is_empty() {
            events.push(ChangeEvent::ObjectChanged { id: self.page });
        }

        Ok(Applied::new(
            RestorePageMobileLayout {
                page: self.page,
                states: prev_states,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Set mobile layout".into()
    }
}

// ---------------------------------------------------------------------------
// Z-order, Align, Distribute, Group / Ungroup / Merge
// ---------------------------------------------------------------------------

/// Z-order direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ZOrderMode {
    Forward,
    Front,
    Backward,
    Back,
}

/// Reorders z-index (`Position.z`) for one or more visuals on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct ReorderVisualZ {
    pub page: ObjectId,
    pub visuals: Vec<ObjectId>,
    pub mode: ZOrderMode,
}

impl Command for ReorderVisualZ {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if self.visuals.is_empty() {
            return Err(CommandError::Rejected("no visuals selected".into()));
        }
        let p = &mut doc.reports[report].pages[page];
        let prev_positions: Vec<(ObjectId, Position)> = p
            .visuals
            .iter()
            .map(|v| (v.id, v.position.clone()))
            .collect();

        // Normalize z values in current paint order, then shift selected.
        let mut order: Vec<usize> = (0..p.visuals.len()).collect();
        order.sort_by(|&a, &b| p.visuals[a].position.z.total_cmp(&p.visuals[b].position.z));
        let is_sel = |idx: usize| self.visuals.contains(&p.visuals[idx].id);

        match self.mode {
            ZOrderMode::Front => {
                let mut rest: Vec<usize> = order.iter().copied().filter(|&i| !is_sel(i)).collect();
                let sel: Vec<usize> = order.iter().copied().filter(|&i| is_sel(i)).collect();
                rest.extend(sel);
                order = rest;
            }
            ZOrderMode::Back => {
                let mut sel: Vec<usize> = order.iter().copied().filter(|&i| is_sel(i)).collect();
                let rest: Vec<usize> = order.iter().copied().filter(|&i| !is_sel(i)).collect();
                sel.extend(rest);
                order = sel;
            }
            ZOrderMode::Forward => {
                for pos in (0..order.len().saturating_sub(1)).rev() {
                    if is_sel(order[pos]) && !is_sel(order[pos + 1]) {
                        order.swap(pos, pos + 1);
                    }
                }
            }
            ZOrderMode::Backward => {
                for pos in 1..order.len() {
                    if is_sel(order[pos]) && !is_sel(order[pos - 1]) {
                        order.swap(pos, pos - 1);
                    }
                }
            }
        }

        let mut events = Vec::new();
        for (z_idx, vis_idx) in order.into_iter().enumerate() {
            let new_z = (z_idx as f64) * 1000.0;
            if (p.visuals[vis_idx].position.z - new_z).abs() > f64::EPSILON {
                p.visuals[vis_idx].position.z = new_z;
                events.push(ChangeEvent::ObjectChanged {
                    id: p.visuals[vis_idx].id,
                });
            }
        }
        Ok(Applied::new(
            RestorePositions {
                page: self.page,
                positions: prev_positions,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        match self.mode {
            ZOrderMode::Forward => "Bring forward".to_owned(),
            ZOrderMode::Front => "Bring to front".to_owned(),
            ZOrderMode::Backward => "Send backward".to_owned(),
            ZOrderMode::Back => "Send to back".to_owned(),
        }
    }
}

/// Alignment direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlignDirection {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Aligns selected visuals (to the page when 1 visual, or to selection bounds when >= 2).
#[derive(Debug, Clone, PartialEq)]
pub struct AlignVisuals {
    pub page: ObjectId,
    pub visuals: Vec<ObjectId>,
    pub direction: AlignDirection,
}

impl Command for AlignVisuals {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if self.visuals.is_empty() {
            return Err(CommandError::Rejected("no visuals selected".into()));
        }
        let p = &mut doc.reports[report].pages[page];
        let indices: Vec<usize> = self
            .visuals
            .iter()
            .filter_map(|id| p.visuals.iter().position(|v| v.id == *id))
            .collect();
        if indices.len() != self.visuals.len() {
            return Err(CommandError::Rejected(
                "one or more visuals not found".into(),
            ));
        }

        let prev_positions: Vec<(ObjectId, Position)> = indices
            .iter()
            .map(|&i| (p.visuals[i].id, p.visuals[i].position.clone()))
            .collect();

        let (min_x, min_y, max_x, max_y) = if indices.len() == 1 {
            (0.0, 0.0, p.width, p.height)
        } else {
            let mut lx = f64::INFINITY;
            let mut ty = f64::INFINITY;
            let mut rx = f64::NEG_INFINITY;
            let mut by = f64::NEG_INFINITY;
            for &i in &indices {
                let pos = &p.visuals[i].position;
                lx = lx.min(pos.x);
                ty = ty.min(pos.y);
                rx = rx.max(pos.x + pos.width);
                by = by.max(pos.y + pos.height);
            }
            (lx, ty, rx, by)
        };

        let mut events = Vec::new();
        for &i in &indices {
            let pos = &mut p.visuals[i].position;
            match self.direction {
                AlignDirection::Left => pos.x = min_x,
                AlignDirection::Center => pos.x = (min_x + max_x - pos.width) / 2.0,
                AlignDirection::Right => pos.x = max_x - pos.width,
                AlignDirection::Top => pos.y = min_y,
                AlignDirection::Middle => pos.y = (min_y + max_y - pos.height) / 2.0,
                AlignDirection::Bottom => pos.y = max_y - pos.height,
            }
            events.push(ChangeEvent::ObjectChanged {
                id: p.visuals[i].id,
            });
        }

        Ok(Applied::new(
            RestorePositions {
                page: self.page,
                positions: prev_positions,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        format!("Align {:?}", self.direction)
    }
}

/// Distribution axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DistributeAxis {
    Horizontal,
    Vertical,
}

/// Evenly distributes 3 or more selected visuals along an axis.
#[derive(Debug, Clone, PartialEq)]
pub struct DistributeVisuals {
    pub page: ObjectId,
    pub visuals: Vec<ObjectId>,
    pub axis: DistributeAxis,
}

impl Command for DistributeVisuals {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if self.visuals.len() < 3 {
            return Err(CommandError::Rejected(
                "distribute requires at least 3 visuals".into(),
            ));
        }
        let p = &mut doc.reports[report].pages[page];
        let mut indices: Vec<usize> = self
            .visuals
            .iter()
            .filter_map(|id| p.visuals.iter().position(|v| v.id == *id))
            .collect();
        if indices.len() != self.visuals.len() {
            return Err(CommandError::Rejected(
                "one or more visuals not found".into(),
            ));
        }

        let prev_positions: Vec<(ObjectId, Position)> = indices
            .iter()
            .map(|&i| (p.visuals[i].id, p.visuals[i].position.clone()))
            .collect();

        match self.axis {
            DistributeAxis::Horizontal => {
                indices
                    .sort_by(|&a, &b| p.visuals[a].position.x.total_cmp(&p.visuals[b].position.x));
                let first_x = p.visuals[indices[0]].position.x;
                let last_idx = indices[indices.len() - 1];
                let last_right =
                    p.visuals[last_idx].position.x + p.visuals[last_idx].position.width;
                let total_w: f64 = indices.iter().map(|&i| p.visuals[i].position.width).sum();
                let gap = (last_right - first_x - total_w) / ((indices.len() - 1) as f64);
                let mut cursor = first_x;
                for &i in &indices {
                    p.visuals[i].position.x = cursor;
                    cursor += p.visuals[i].position.width + gap;
                }
            }
            DistributeAxis::Vertical => {
                indices
                    .sort_by(|&a, &b| p.visuals[a].position.y.total_cmp(&p.visuals[b].position.y));
                let first_y = p.visuals[indices[0]].position.y;
                let last_idx = indices[indices.len() - 1];
                let last_bottom =
                    p.visuals[last_idx].position.y + p.visuals[last_idx].position.height;
                let total_h: f64 = indices.iter().map(|&i| p.visuals[i].position.height).sum();
                let gap = (last_bottom - first_y - total_h) / ((indices.len() - 1) as f64);
                let mut cursor = first_y;
                for &i in &indices {
                    p.visuals[i].position.y = cursor;
                    cursor += p.visuals[i].position.height + gap;
                }
            }
        }

        let events = indices
            .iter()
            .map(|&i| ChangeEvent::ObjectChanged {
                id: p.visuals[i].id,
            })
            .collect();
        Ok(Applied::new(
            RestorePositions {
                page: self.page,
                positions: prev_positions,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        match self.axis {
            DistributeAxis::Horizontal => "Distribute horizontally".to_owned(),
            DistributeAxis::Vertical => "Distribute vertically".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePositions {
    page: ObjectId,
    positions: Vec<(ObjectId, Position)>,
    label: String,
}

impl Command for RestorePositions {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let mut prev = Vec::with_capacity(self.positions.len());
        let mut events = Vec::new();
        for (id, pos) in &self.positions {
            if let Some(v) = p.visuals.iter_mut().find(|v| v.id == *id) {
                prev.push((*id, mem::replace(&mut v.position, pos.clone())));
                events.push(ChangeEvent::ObjectChanged { id: *id });
            }
        }
        Ok(Applied::new(
            RestorePositions {
                page: self.page,
                positions: prev,
                label: self.label.clone(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Groups 2 or more visuals into a new `VisualKind::Group`.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupVisuals {
    pub page: ObjectId,
    pub visuals: Vec<ObjectId>,
    pub group_name: Option<String>,
}

impl Command for GroupVisuals {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if self.visuals.len() < 2 {
            return Err(CommandError::Rejected(
                "grouping requires at least 2 visuals".into(),
            ));
        }
        let p = &doc.reports[report].pages[page];
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut max_z = 0.0_f64;
        for id in &self.visuals {
            let Some(v) = p.visuals.iter().find(|v| v.id == *id) else {
                return Err(CommandError::Rejected("visual not found".into()));
            };
            min_x = min_x.min(v.position.x);
            min_y = min_y.min(v.position.y);
            max_x = max_x.max(v.position.x + v.position.width);
            max_y = max_y.max(v.position.y + v.position.height);
            max_z = max_z.max(v.position.z);
        }

        let group_id = doc.ids.next_id();
        let p_mut = &mut doc.reports[report].pages[page];
        let prev_visuals = p_mut.visuals.clone();

        let internal_name = format!("group_{}", group_id.get());
        let display_name =
            self.group_name.clone().unwrap_or_else(|| {
                let mut n = 1usize;
                loop {
                    let candidate = format!("Group {n}");
                    if !p_mut.visuals.iter().any(|v| {
                        v.is_group() && v.display_name.as_deref() == Some(candidate.as_str())
                    }) {
                        break candidate;
                    }
                    n = n.saturating_add(1);
                }
            });

        let mut extra = crate::props::PropertyBag::new();
        extra.insert(
            "groupMode".to_owned(),
            PropValue::Text("ScaleMode".to_owned()),
        );

        let group_visual = Visual {
            id: group_id,
            name: internal_name.clone(),
            kind: VisualKind::Group,
            display_name: Some(display_name),
            position: Position {
                x: min_x,
                y: min_y,
                width: (max_x - min_x).max(1.0),
                height: (max_y - min_y).max(1.0),
                z: max_z + 1.0,
                tab_order: None,
                angle: None,
            },
            extra,
            ..Visual::default()
        };

        for v in &mut p_mut.visuals {
            if self.visuals.contains(&v.id) {
                v.parent_group_name = Some(internal_name.clone());
            }
        }
        p_mut.visuals.push(group_visual);

        Ok(Applied::new(
            RestorePageVisuals {
                page: self.page,
                visuals: prev_visuals,
                label: "Group visuals".to_owned(),
            },
            vec![ChangeEvent::ObjectAdded { id: group_id }],
        ))
    }

    fn label(&self) -> String {
        "Group visuals".to_owned()
    }
}

/// Ungroups a `VisualKind::Group`, restoring its direct children to page level.
#[derive(Debug, Clone, PartialEq)]
pub struct UngroupVisuals {
    pub page: ObjectId,
    pub group: ObjectId,
}

impl Command for UngroupVisuals {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let Some(pos) = p.visuals.iter().position(|v| v.id == self.group) else {
            return Err(CommandError::NotFound(self.group));
        };
        if !p.visuals[pos].is_group() {
            return Err(CommandError::Rejected("visual is not a group".into()));
        }
        let prev_visuals = p.visuals.clone();
        let group_name = p.visuals[pos].name.clone();
        let parent_of_group = p.visuals[pos].parent_group_name.clone();
        p.visuals.remove(pos);
        for v in &mut p.visuals {
            if v.parent_group_name.as_deref() == Some(&group_name) {
                v.parent_group_name = parent_of_group.clone();
            }
        }
        Ok(Applied::new(
            RestorePageVisuals {
                page: self.page,
                visuals: prev_visuals,
                label: "Ungroup visuals".to_owned(),
            },
            vec![ChangeEvent::ObjectRemoved { id: self.group }],
        ))
    }

    fn label(&self) -> String {
        "Ungroup visuals".to_owned()
    }
}

/// Merges two or more groups into the first group.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeVisualGroups {
    pub page: ObjectId,
    pub groups: Vec<ObjectId>,
}

impl Command for MergeVisualGroups {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if self.groups.len() < 2 {
            return Err(CommandError::Rejected(
                "merging requires at least 2 groups".into(),
            ));
        }
        let p = &mut doc.reports[report].pages[page];
        let mut group_names = Vec::new();
        for id in &self.groups {
            let Some(v) = p.visuals.iter().find(|v| v.id == *id) else {
                return Err(CommandError::NotFound(*id));
            };
            if !v.is_group() {
                return Err(CommandError::Rejected("all targets must be groups".into()));
            }
            group_names.push(v.name.clone());
        }
        let prev_visuals = p.visuals.clone();
        let primary_name = group_names[0].clone();
        let absorbed: Vec<String> = group_names[1..].to_vec();
        for v in &mut p.visuals {
            if let Some(parent) = &v.parent_group_name
                && absorbed.iter().any(|n| n == parent)
            {
                v.parent_group_name = Some(primary_name.clone());
            }
        }
        p.visuals.retain(|v| !absorbed.iter().any(|n| n == &v.name));

        Ok(Applied::new(
            RestorePageVisuals {
                page: self.page,
                visuals: prev_visuals,
                label: "Merge visual groups".to_owned(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.groups[0] }],
        ))
    }

    fn label(&self) -> String {
        "Merge visual groups".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePageVisuals {
    page: ObjectId,
    visuals: Vec<Visual>,
    label: String,
}

impl Command for RestorePageVisuals {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev = mem::replace(&mut p.visuals, self.visuals.clone());
        Ok(Applied::new(
            RestorePageVisuals {
                page: self.page,
                visuals: prev,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

// ---------------------------------------------------------------------------
// Bookmarks
// ---------------------------------------------------------------------------

/// Creates a new bookmark on a report.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateBookmark {
    pub report: ObjectId,
    pub display_name: String,
    pub options: Value,
    pub exploration_state: Value,
}

impl Command for CreateBookmark {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let display = self.display_name.trim();
        validate_name(display)?;
        let id = doc.ids.next_id();
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();
        let internal = format!("Bookmark_{}", id.get());
        rep.bookmarks.push(Bookmark {
            name: internal,
            display_name: display.to_owned(),
            children: Vec::new(),
            options: self.options.clone(),
            exploration_state: self.exploration_state.clone(),
        });
        Ok(Applied::new(
            RestoreBookmarks {
                report: self.report,
                bookmarks: prev,
                label: "Add bookmark".to_owned(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Add bookmark".to_owned()
    }
}

/// Updates an existing bookmark's state/options.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateBookmark {
    pub report: ObjectId,
    pub bookmark: String,
    pub options: Option<Value>,
    pub exploration_state: Option<Value>,
}

impl Command for UpdateBookmark {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();
        let mut found = false;
        for b in &mut rep.bookmarks {
            if b.name == self.bookmark || names_eq(&b.display_name, &self.bookmark) {
                if let Some(o) = &self.options {
                    b.options = o.clone();
                }
                if let Some(s) = &self.exploration_state {
                    b.exploration_state = s.clone();
                }
                found = true;
                break;
            }
            for child in &mut b.children {
                if child.name == self.bookmark || names_eq(&child.display_name, &self.bookmark) {
                    if let Some(o) = &self.options {
                        child.options = o.clone();
                    }
                    if let Some(s) = &self.exploration_state {
                        child.exploration_state = s.clone();
                    }
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
        }
        if !found {
            return Err(CommandError::Rejected(format!(
                "bookmark '{}' not found",
                self.bookmark
            )));
        }
        Ok(Applied::new(
            RestoreBookmarks {
                report: self.report,
                bookmarks: prev,
                label: "Update bookmark".to_owned(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Update bookmark".to_owned()
    }
}

/// Renames a bookmark or bookmark group.
#[derive(Debug, Clone, PartialEq)]
pub struct RenameBookmark {
    pub report: ObjectId,
    pub bookmark: String,
    pub new_name: String,
}

impl Command for RenameBookmark {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let new_name = self.new_name.trim();
        validate_name(new_name)?;
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();
        let mut found = false;
        for b in &mut rep.bookmarks {
            if b.name == self.bookmark || names_eq(&b.display_name, &self.bookmark) {
                b.display_name = new_name.to_owned();
                found = true;
                break;
            }
            for child in &mut b.children {
                if child.name == self.bookmark || names_eq(&child.display_name, &self.bookmark) {
                    child.display_name = new_name.to_owned();
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
        }
        if !found {
            return Err(CommandError::Rejected(format!(
                "bookmark '{}' not found",
                self.bookmark
            )));
        }
        Ok(Applied::new(
            RestoreBookmarks {
                report: self.report,
                bookmarks: prev,
                label: "Rename bookmark".to_owned(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Rename bookmark".to_owned()
    }
}

/// Deletes a bookmark or bookmark group.
#[derive(Debug, Clone, PartialEq)]
pub struct DeleteBookmark {
    pub report: ObjectId,
    pub bookmark: String,
}

impl Command for DeleteBookmark {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();
        let before_len = rep.bookmarks.len();
        rep.bookmarks
            .retain(|b| b.name != self.bookmark && !names_eq(&b.display_name, &self.bookmark));
        let mut removed = rep.bookmarks.len() < before_len;
        if !removed {
            for b in &mut rep.bookmarks {
                let c_before = b.children.len();
                b.children.retain(|c| {
                    c.name != self.bookmark && !names_eq(&c.display_name, &self.bookmark)
                });
                if b.children.len() < c_before {
                    removed = true;
                    break;
                }
            }
        }
        if !removed {
            return Err(CommandError::Rejected(format!(
                "bookmark '{}' not found",
                self.bookmark
            )));
        }
        Ok(Applied::new(
            RestoreBookmarks {
                report: self.report,
                bookmarks: prev,
                label: "Delete bookmark".to_owned(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Delete bookmark".to_owned()
    }
}

/// Groups one or more top-level bookmarks into a bookmark group.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupBookmarks {
    pub report: ObjectId,
    pub group_name: String,
    pub bookmarks: Vec<String>,
}

impl Command for GroupBookmarks {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let gname = self.group_name.trim();
        validate_name(gname)?;
        if self.bookmarks.is_empty() {
            return Err(CommandError::Rejected(
                "at least one bookmark required".into(),
            ));
        }
        let id = doc.ids.next_id();
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();
        let mut children = Vec::new();
        let mut remaining = Vec::new();
        for b in rep.bookmarks.drain(..) {
            if self
                .bookmarks
                .iter()
                .any(|t| b.name == *t || names_eq(&b.display_name, t))
            {
                children.push(b);
            } else {
                remaining.push(b);
            }
        }
        if children.is_empty() {
            rep.bookmarks = prev;
            return Err(CommandError::Rejected("no matching bookmarks found".into()));
        }
        remaining.push(Bookmark {
            name: format!("BookmarkGroup_{}", id.get()),
            display_name: gname.to_owned(),
            children,
            options: Value::Null,
            exploration_state: Value::Null,
        });
        rep.bookmarks = remaining;
        Ok(Applied::new(
            RestoreBookmarks {
                report: self.report,
                bookmarks: prev,
                label: "Group bookmarks".to_owned(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Group bookmarks".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreBookmarks {
    report: ObjectId,
    bookmarks: Vec<Bookmark>,
    label: String,
}

impl Command for RestoreBookmarks {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = mem::replace(&mut rep.bookmarks, self.bookmarks.clone());
        Ok(Applied::new(
            RestoreBookmarks {
                report: self.report,
                bookmarks: prev,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

// ---------------------------------------------------------------------------
// PBIR literal & object entry helpers for Spec 03
// ---------------------------------------------------------------------------

fn pbir_bool(b: bool) -> Value {
    json!({ "expr": { "Literal": { "Value": if b { "true" } else { "false" } } } })
}

fn pbir_number(n: f64) -> Value {
    json!({ "expr": { "Literal": { "Value": format!("{n}D") } } })
}

fn pbir_string(s: &str) -> Value {
    json!({ "expr": { "Literal": { "Value": format!("'{s}'") } } })
}

fn pbir_color(c: &str) -> Value {
    json!({ "solid": { "color": { "expr": { "Literal": { "Value": format!("'{c}'") } } } } })
}

fn read_pbir_u32(root: &Value, card: &str, property: &str) -> Option<u32> {
    let entries = root.get(card)?.as_array()?;
    let entry = entries.iter().find(|e| e.get("selector").is_none())?;
    let val = entry.get("properties")?.get(property)?;
    if let Some(n) = val.as_u64() {
        return u32::try_from(n).ok();
    }
    if let Some(n) = val.as_f64()
        && n.is_finite()
        && n >= 0.0
    {
        return Some(n.round() as u32);
    }
    let lit = val
        .get("expr")
        .and_then(|e| e.get("Literal"))
        .and_then(|l| l.get("Value"))
        .and_then(Value::as_str)?;
    let trimmed = lit.trim_end_matches(['D', 'L']);
    trimmed.parse::<f64>().ok().and_then(|n| {
        if n.is_finite() && n >= 0.0 {
            Some(n.round() as u32)
        } else {
            None
        }
    })
}

fn entry_matches_id(entry: &Value, entry_id: Option<&str>) -> bool {
    let sel_id = entry
        .get("selector")
        .and_then(|s| s.get("id"))
        .and_then(Value::as_str);
    match entry_id {
        Some(id) => sel_id == Some(id),
        None => entry.get("selector").is_none() || sel_id.is_none(),
    }
}

fn upsert_analytics_entry(
    root: &mut Value,
    card: &str,
    entry_id: Option<&str>,
    properties: Option<&Map<String, Value>>,
) {
    if properties.is_none() {
        let Some(obj) = root.as_object_mut() else {
            return;
        };
        let Some(entries) = obj.get_mut(card).and_then(Value::as_array_mut) else {
            return;
        };
        entries.retain(|e| !entry_matches_id(e, entry_id));
        if entries.is_empty() {
            obj.remove(card);
        }
        if obj.is_empty() {
            *root = Value::Null;
        }
        return;
    }

    let Some(new_props) = properties else {
        return;
    };
    if !root.is_object() {
        *root = Value::Object(Map::new());
    }
    let Some(obj) = root.as_object_mut() else {
        return;
    };
    let entries = obj
        .entry(card.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !entries.is_array() {
        *entries = Value::Array(Vec::new());
    }
    let Some(arr) = entries.as_array_mut() else {
        return;
    };

    if let Some(existing) = arr.iter_mut().find(|e| entry_matches_id(e, entry_id)) {
        if !existing.is_object() {
            *existing = json!({});
        }
        if let Some(entry_obj) = existing.as_object_mut() {
            let props = entry_obj
                .entry("properties")
                .or_insert_with(|| Value::Object(Map::new()));
            if !props.is_object() {
                *props = Value::Object(Map::new());
            }
            if let Some(props_obj) = props.as_object_mut() {
                for (k, v) in new_props {
                    props_obj.insert(k.clone(), v.clone());
                }
            }
        }
    } else {
        let mut entry = Map::new();
        entry.insert("properties".to_owned(), Value::Object(new_props.clone()));
        if let Some(id) = entry_id {
            entry.insert("selector".to_owned(), json!({ "id": id }));
        }
        arr.push(Value::Object(entry));
    }
}

// ---------------------------------------------------------------------------
// SetVisualAnalytics
// ---------------------------------------------------------------------------

/// Analytics pane feature kind stored in `Visual.objects`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnalyticsKind {
    Constant,
    Min,
    Max,
    Average,
    Median,
    Percentile,
    Trend,
    ErrorBars,
    Forecast,
    Anomalies,
}

impl AnalyticsKind {
    /// PBIR `Visual.objects` card key for this analytics kind.
    pub fn card_name(self) -> &'static str {
        match self {
            AnalyticsKind::Constant => "yAxisConstantLine",
            AnalyticsKind::Min => "minLine",
            AnalyticsKind::Max => "maxLine",
            AnalyticsKind::Average => "averageLine",
            AnalyticsKind::Median => "medianLine",
            AnalyticsKind::Percentile => "percentileLine",
            AnalyticsKind::Trend => "trendLine",
            AnalyticsKind::ErrorBars => "errorBars",
            AnalyticsKind::Forecast => "forecast",
            AnalyticsKind::Anomalies => "anomalyDetection",
        }
    }
}

/// Upserts or removes an analytics card entry on a visual (`Visual.objects`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetVisualAnalytics {
    pub visual: ObjectId,
    pub kind: AnalyticsKind,
    /// Optional entry selector id (e.g. for multiple reference lines).
    pub entry_id: Option<String>,
    /// `Some(props)` merges into the matching entry's `properties` (creating the entry if absent);
    /// `None` removes the matching entry.
    pub properties: Option<Map<String, Value>>,
}

impl Command for SetVisualAnalytics {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        if let Some(id) = &self.entry_id
            && id.trim().is_empty()
        {
            return Err(CommandError::Rejected(
                "analytics entry_id must not be empty".into(),
            ));
        }

        let v = &mut doc.reports[report].pages[page].visuals[visual];
        let prev = v.objects.clone();
        upsert_analytics_entry(
            &mut v.objects,
            self.kind.card_name(),
            self.entry_id.as_deref(),
            self.properties.as_ref(),
        );
        Ok(Applied::new(
            RestoreVisualObjects {
                visual: self.visual,
                container: false,
                objects: prev,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.visual }],
        ))
    }

    fn label(&self) -> String {
        if self.properties.is_some() {
            format!("Set {} analytics", self.kind.card_name())
        } else {
            format!("Remove {} analytics", self.kind.card_name())
        }
    }
}

// ---------------------------------------------------------------------------
// SetSmallMultiplesLayout
// ---------------------------------------------------------------------------

/// Maximum total facet cells (`rows * cols`) allowed for Small Multiples.
pub const SMALL_MULTIPLES_MAX_CELLS: u32 = 36;

/// Configures Small Multiples grid layout and formatting on a visual (`objects.smallMultiples`).
/// Clamps `rows` and `cols` to at least `1` and ensures `rows * cols <= 36`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSmallMultiplesLayout {
    pub visual: ObjectId,
    /// Grid row count (clamped to `1..=36` and `rows * cols <= 36`).
    pub rows: Option<u32>,
    /// Grid column count (clamped to `1..=36` and `rows * cols <= 36`).
    pub cols: Option<u32>,
    /// Whether facets share a synchronized Y-axis scale.
    pub shared_y_axis: Option<bool>,
    /// Inner padding between facet cells.
    pub padding: Option<f64>,
    /// Additional `smallMultiples` properties (border, header, background, etc.) to merge.
    pub extra_properties: Option<Map<String, Value>>,
}

fn clamp_small_multiples_grid(
    req_rows: Option<u32>,
    req_cols: Option<u32>,
    existing_rows: Option<u32>,
    existing_cols: Option<u32>,
) -> (Option<u32>, Option<u32>) {
    match (req_rows, req_cols) {
        (Some(r), Some(c)) => {
            let r = r.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            let mut c = c.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            if r * c > SMALL_MULTIPLES_MAX_CELLS {
                c = (SMALL_MULTIPLES_MAX_CELLS / r).max(1);
            }
            (Some(r), Some(c))
        }
        (Some(r), None) => {
            let r = r.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            let ec = existing_cols
                .unwrap_or(1)
                .clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            if r * ec > SMALL_MULTIPLES_MAX_CELLS {
                let c = (SMALL_MULTIPLES_MAX_CELLS / r).max(1);
                (Some(r), Some(c))
            } else {
                (Some(r), None)
            }
        }
        (None, Some(c)) => {
            let c = c.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            let er = existing_rows
                .unwrap_or(1)
                .clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            if er * c > SMALL_MULTIPLES_MAX_CELLS {
                let r = (SMALL_MULTIPLES_MAX_CELLS / c).max(1);
                (Some(r), Some(c))
            } else {
                (None, Some(c))
            }
        }
        (None, None) => (None, None),
    }
}

impl Command for SetSmallMultiplesLayout {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        if let Some(p) = self.padding
            && (!p.is_finite() || p < 0.0)
        {
            return Err(CommandError::Rejected(
                "small multiples padding must be finite and non-negative".into(),
            ));
        }

        let v = &mut doc.reports[report].pages[page].visuals[visual];
        let prev = v.objects.clone();

        let existing_rows = read_pbir_u32(&v.objects, "smallMultiples", "rows");
        let existing_cols = read_pbir_u32(&v.objects, "smallMultiples", "columns");
        let (clamped_rows, clamped_cols) =
            clamp_small_multiples_grid(self.rows, self.cols, existing_rows, existing_cols);

        if let Some(r) = clamped_rows {
            upsert_object_property(
                &mut v.objects,
                "smallMultiples",
                "rows",
                None,
                Some(pbir_number(f64::from(r))),
            );
        }
        if let Some(c) = clamped_cols {
            upsert_object_property(
                &mut v.objects,
                "smallMultiples",
                "columns",
                None,
                Some(pbir_number(f64::from(c))),
            );
        }
        if let Some(shared) = self.shared_y_axis {
            upsert_object_property(
                &mut v.objects,
                "smallMultiples",
                "sharedYAxis",
                None,
                Some(pbir_bool(shared)),
            );
        }
        if let Some(pad) = self.padding {
            upsert_object_property(
                &mut v.objects,
                "smallMultiples",
                "padding",
                None,
                Some(pbir_number(pad)),
            );
        }
        if let Some(extra) = &self.extra_properties {
            for (k, val) in extra {
                upsert_object_property(
                    &mut v.objects,
                    "smallMultiples",
                    k,
                    None,
                    Some(val.clone()),
                );
            }
        }

        Ok(Applied::new(
            RestoreVisualObjects {
                visual: self.visual,
                container: false,
                objects: prev,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.visual }],
        ))
    }

    fn label(&self) -> String {
        "Edit small multiples layout".to_owned()
    }
}

// ---------------------------------------------------------------------------
// SetPageCanvas
// ---------------------------------------------------------------------------

/// Standard Power BI page canvas size presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageSizeType {
    /// 16:9 widescreen (`1280 x 720`).
    #[serde(rename = "16:9", alias = "sixteenByNine", alias = "SixteenByNine")]
    SixteenByNine,
    /// 4:3 standard (`960 x 720`).
    #[serde(rename = "4:3", alias = "fourByThree", alias = "FourByThree")]
    FourByThree,
    /// US Letter (`816 x 1056`).
    #[serde(alias = "Letter")]
    Letter,
    /// Report tooltip (`320 x 240`).
    #[serde(alias = "Tooltip")]
    Tooltip,
    /// Custom dimensions.
    #[serde(alias = "Custom")]
    Custom,
}

impl PageSizeType {
    /// Default `(width, height)` in page units for fixed presets.
    pub fn dimensions(self) -> Option<(f64, f64)> {
        match self {
            PageSizeType::SixteenByNine => Some((1280.0, 720.0)),
            PageSizeType::FourByThree => Some((960.0, 720.0)),
            PageSizeType::Letter => Some((816.0, 1056.0)),
            PageSizeType::Tooltip => Some((320.0, 240.0)),
            PageSizeType::Custom => None,
        }
    }

    /// PBIR `pageSize.type` literal string.
    pub fn pbir_name(self) -> &'static str {
        match self {
            PageSizeType::SixteenByNine => "SixteenByNine",
            PageSizeType::FourByThree => "FourByThree",
            PageSizeType::Letter => "Letter",
            PageSizeType::Tooltip => "Tooltip",
            PageSizeType::Custom => "Custom",
        }
    }
}

/// Canvas background or wallpaper (`outspace`) properties for [`SetPageCanvas`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCanvasLayer {
    pub color: Option<String>,
    pub transparency: Option<f64>,
    pub extra: Option<Map<String, Value>>,
}

/// Updates a page's canvas size (`Page.width`, `Page.height`, `objects.pageSize`),
/// canvas background (`objects.background`), and wallpaper (`objects.outspace`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetPageCanvas {
    pub page: ObjectId,
    pub size_type: Option<PageSizeType>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub background: Option<PageCanvasLayer>,
    pub outspace: Option<PageCanvasLayer>,
}

fn validate_canvas_layer(layer: &PageCanvasLayer, name: &str) -> Result<(), CommandError> {
    if let Some(t) = layer.transparency
        && (!t.is_finite() || !(0.0..=100.0).contains(&t))
    {
        return Err(CommandError::Rejected(format!(
            "{name} transparency must be between 0 and 100"
        )));
    }
    Ok(())
}

fn apply_canvas_layer(objects: &mut Value, card: &str, layer: &PageCanvasLayer) {
    if let Some(color) = &layer.color {
        upsert_object_property(objects, card, "color", None, Some(pbir_color(color)));
    }
    if let Some(t) = layer.transparency {
        upsert_object_property(objects, card, "transparency", None, Some(pbir_number(t)));
    }
    if let Some(extra) = &layer.extra {
        for (k, v) in extra {
            upsert_object_property(objects, card, k, None, Some(v.clone()));
        }
    }
}

impl Command for SetPageCanvas {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if let Some(w) = self.width
            && (!w.is_finite() || w <= 0.0)
        {
            return Err(CommandError::Rejected(
                "page width must be finite and positive".into(),
            ));
        }
        if let Some(h) = self.height
            && (!h.is_finite() || h <= 0.0)
        {
            return Err(CommandError::Rejected(
                "page height must be finite and positive".into(),
            ));
        }
        if let Some(bg) = &self.background {
            validate_canvas_layer(bg, "background")?;
        }
        if let Some(out) = &self.outspace {
            validate_canvas_layer(out, "outspace")?;
        }

        let p = &mut doc.reports[report].pages[page];
        let prev_objects = p.objects.clone();
        let prev_width = p.width;
        let prev_height = p.height;

        let preset_dims = self.size_type.and_then(PageSizeType::dimensions);
        if let Some(st) = self.size_type {
            upsert_object_property(
                &mut p.objects,
                "pageSize",
                "type",
                None,
                Some(pbir_string(st.pbir_name())),
            );
        }
        if let Some(w) = self.width.or(preset_dims.map(|d| d.0)) {
            p.width = w;
            upsert_object_property(
                &mut p.objects,
                "pageSize",
                "width",
                None,
                Some(pbir_number(w)),
            );
        }
        if let Some(h) = self.height.or(preset_dims.map(|d| d.1)) {
            p.height = h;
            upsert_object_property(
                &mut p.objects,
                "pageSize",
                "height",
                None,
                Some(pbir_number(h)),
            );
        }
        if let Some(bg) = &self.background {
            apply_canvas_layer(&mut p.objects, "background", bg);
        }
        if let Some(out) = &self.outspace {
            apply_canvas_layer(&mut p.objects, "outspace", out);
        }

        Ok(Applied::new(
            RestorePageFormat {
                page: self.page,
                objects: prev_objects,
                width: prev_width,
                height: prev_height,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        "Edit page canvas".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::History;
    use crate::report::{Page, Report, Visual};

    fn sample_doc() -> (Document, ObjectId, ObjectId) {
        let mut doc = Document::default();
        let visual = Visual {
            name: "Visual1".into(),
            visual_type: "lineChart".into(),
            ..Visual::default()
        };
        let page = Page {
            name: "Page1".into(),
            visuals: vec![visual],
            ..Page::default()
        };
        let rep = Report {
            name: "Report".into(),
            pages: vec![page],
            ..Report::default()
        };
        doc.reports.push(rep);
        doc.assign_ids();
        let page_id = doc.reports[0].pages[0].id;
        let visual_id = doc.reports[0].pages[0].visuals[0].id;
        (doc, page_id, visual_id)
    }

    #[test]
    fn analytics_upsert_remove_and_undo_preserves_unknown_fields() {
        let (mut doc, _, visual_id) = sample_doc();
        doc.reports[0].pages[0].visuals[0].objects = json!({
            "yAxisConstantLine": [{
                "selector": { "id": "c1" },
                "properties": { "customUnknown": 42 },
                "extraEntryField": "keep-me"
            }]
        });
        let baseline = doc.clone();

        let mut props = Map::new();
        props.insert("value".into(), json!(100));
        let mut history = History::new();
        history
            .execute(
                &mut doc,
                SetVisualAnalytics {
                    visual: visual_id,
                    kind: AnalyticsKind::Constant,
                    entry_id: Some("c1".into()),
                    properties: Some(props),
                },
            )
            .unwrap();

        let entry = &doc.reports[0].pages[0].visuals[0].objects["yAxisConstantLine"][0];
        assert_eq!(entry["extraEntryField"], "keep-me");
        assert_eq!(entry["properties"]["customUnknown"], 42);
        assert_eq!(entry["properties"]["value"], 100);

        history.undo(&mut doc).unwrap();
        assert_eq!(doc, baseline);

        history.redo(&mut doc).unwrap();
        history
            .execute(
                &mut doc,
                SetVisualAnalytics {
                    visual: visual_id,
                    kind: AnalyticsKind::Constant,
                    entry_id: Some("c1".into()),
                    properties: None,
                },
            )
            .unwrap();
        assert!(doc.reports[0].pages[0].visuals[0].objects.is_null());
    }

    #[test]
    fn small_multiples_clamps_product_to_36_and_undoes() {
        let (mut doc, _, visual_id) = sample_doc();
        let baseline = doc.clone();
        let mut history = History::new();

        history
            .execute(
                &mut doc,
                SetSmallMultiplesLayout {
                    visual: visual_id,
                    rows: Some(10),
                    cols: Some(8),
                    shared_y_axis: Some(true),
                    padding: Some(6.0),
                    extra_properties: None,
                },
            )
            .unwrap();

        let sm = &doc.reports[0].pages[0].visuals[0].objects;
        let r = read_pbir_u32(sm, "smallMultiples", "rows").unwrap();
        let c = read_pbir_u32(sm, "smallMultiples", "columns").unwrap();
        assert_eq!(r, 10);
        assert_eq!(c, 3);
        assert!(r * c <= 36);

        history.undo(&mut doc).unwrap();
        assert_eq!(doc, baseline);
    }

    #[test]
    fn page_canvas_sets_preset_background_outspace_and_undoes() {
        let (mut doc, page_id, _) = sample_doc();
        let baseline = doc.clone();
        let mut history = History::new();

        history
            .execute(
                &mut doc,
                SetPageCanvas {
                    page: page_id,
                    size_type: Some(PageSizeType::FourByThree),
                    width: None,
                    height: None,
                    background: Some(PageCanvasLayer {
                        color: Some("#FFFFFF".into()),
                        transparency: Some(10.0),
                        extra: None,
                    }),
                    outspace: Some(PageCanvasLayer {
                        color: Some("#F3F2F1".into()),
                        transparency: Some(0.0),
                        extra: None,
                    }),
                },
            )
            .unwrap();

        let page = &doc.reports[0].pages[0];
        assert_eq!(page.width, 960.0);
        assert_eq!(page.height, 720.0);
        assert!(page.objects.get("background").is_some());
        assert!(page.objects.get("outspace").is_some());

        history.undo(&mut doc).unwrap();
        assert_eq!(doc, baseline);
    }

    #[test]
    fn set_page_mobile_layout_preserves_state_and_round_trips_undo_redo() {
        let (mut doc, page_id, v1_id) = sample_doc();
        let mut v2 = Visual {
            name: "Visual2".into(),
            visual_type: "cardVisual".into(),
            ..Visual::default()
        };
        v2.mobile = Some(Box::new(VisualMobileState {
            schema: Some("https://example.com/mobile.json".into()),
            position: Position {
                x: 0.0,
                y: 0.0,
                z: 1.0,
                width: 162.0,
                height: 100.0,
                tab_order: Some(1),
                angle: None,
            },
            objects: json!({ "labels": [{ "properties": { "show": false } }] }),
            container_objects: json!({ "title": [{ "properties": { "show": true } }] }),
            extra: [("customProp".into(), PropValue::Json(json!("keep-me")))]
                .into_iter()
                .collect(),
        }));
        let mut v3 = Visual {
            name: "Visual3".into(),
            visual_type: "slicer".into(),
            ..Visual::default()
        };
        v3.mobile = Some(Box::new(VisualMobileState {
            position: Position {
                x: 0.0,
                y: 120.0,
                z: 2.0,
                width: 324.0,
                height: 80.0,
                tab_order: Some(2),
                angle: None,
            },
            ..VisualMobileState::default()
        }));
        doc.reports[0].pages[0].visuals.push(v2);
        doc.reports[0].pages[0].visuals.push(v3);
        doc.assign_ids();

        let v2_id = doc.reports[0].pages[0].visuals[1].id;
        let baseline = doc.clone();
        let mut history = History::new();

        let pos1 = Position {
            x: 0.0,
            y: 0.0,
            z: 1000.0,
            width: 324.0,
            height: 180.0,
            tab_order: Some(1),
            angle: None,
        };
        let pos2 = Position {
            x: 18.0,
            y: 200.0,
            z: 2000.0,
            width: 144.0,
            height: 120.0,
            tab_order: Some(2),
            angle: None,
        };

        // Place v1, update v2's position (preserving its objects/extra), remove v3.
        history
            .execute(
                &mut doc,
                SetPageMobileLayout {
                    page: page_id,
                    layouts: vec![(v1_id, pos1.clone()), (v2_id, pos2.clone())],
                },
            )
            .unwrap();

        let visuals = &doc.reports[0].pages[0].visuals;
        assert_eq!(visuals[0].mobile.as_ref().unwrap().position, pos1);
        let v2_mobile = visuals[1].mobile.as_ref().unwrap();
        assert_eq!(v2_mobile.position, pos2);
        assert_eq!(
            v2_mobile.schema.as_deref(),
            Some("https://example.com/mobile.json")
        );
        assert_eq!(
            v2_mobile.objects["labels"][0]["properties"]["show"],
            json!(false)
        );
        assert_eq!(
            v2_mobile.container_objects["title"][0]["properties"]["show"],
            json!(true)
        );
        assert_eq!(
            v2_mobile.extra.get("customProp"),
            Some(&PropValue::Json(json!("keep-me")))
        );
        assert!(visuals[2].mobile.is_none());

        let after_apply = doc.clone();

        // Undo must restore the exact baseline (including v3's mobile state).
        history.undo(&mut doc).unwrap();
        assert_eq!(doc, baseline);

        // Redo must restore the exact post-apply state.
        history.redo(&mut doc).unwrap();
        assert_eq!(doc, after_apply);
    }

    #[test]
    fn set_page_mobile_layout_rejects_unknown_or_duplicate_visuals_without_mutating() {
        let (mut doc, page_id, v1_id) = sample_doc();
        let baseline = doc.clone();
        let mut history = History::new();
        let pos = Position {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            width: 108.0,
            height: 120.0,
            tab_order: None,
            angle: None,
        };

        let bogus_id = ObjectId(999_999);
        let err = history
            .execute(
                &mut doc,
                SetPageMobileLayout {
                    page: page_id,
                    layouts: vec![(v1_id, pos.clone()), (bogus_id, pos.clone())],
                },
            )
            .unwrap_err();
        assert!(matches!(err, CommandError::NotFound(id) if id == bogus_id));
        assert_eq!(doc, baseline);

        let err_dup = history
            .execute(
                &mut doc,
                SetPageMobileLayout {
                    page: page_id,
                    layouts: vec![(v1_id, pos.clone()), (v1_id, pos)],
                },
            )
            .unwrap_err();
        assert!(matches!(err_dup, CommandError::Rejected(_)));
        assert_eq!(doc, baseline);
    }
}
