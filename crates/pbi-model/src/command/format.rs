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
use crate::report::{Bookmark, InteractionKind, Position, Visual, VisualInteraction, VisualKind};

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
        let display_name = self
            .group_name
            .clone()
            .unwrap_or_else(|| format!("Group {}", group_id.get()));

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
