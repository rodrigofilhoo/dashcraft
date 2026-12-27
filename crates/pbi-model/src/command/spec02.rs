//! Reversible Spec 02 commands for filters, selection pane, bookmarks, and sync slicers.

use std::collections::HashSet;
use std::mem;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{Applied, ChangeEvent, Command, CommandError, expect_kind};
use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::mechanics_spec02::{
    BookmarkOptions, CLONE_OFFSET, ORDER_MIN_GAP, ORDER_RANGE, ORDER_STEP, TAB_ORDER_STEP,
    clone_position, order_by_position,
};
use crate::names::names_eq;
use crate::props::{PropValue, PropertyBag};
use crate::query::{Condition, FieldExpr, Filter, FilterKind, FilterSortOrder, Literal};
use crate::report::{Bookmark, MAX_GROUP_DEPTH, Page, Visual, generate_pbir_id};

// ---------------------------------------------------------------------------
// Filter container helpers & commands
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterContainer {
    Report {
        report: usize,
    },
    Page {
        report: usize,
        page: usize,
    },
    Visual {
        report: usize,
        page: usize,
        visual: usize,
    },
}

fn locate_filter_container(
    doc: &Document,
    target: ObjectId,
) -> Result<FilterContainer, CommandError> {
    let path = doc.locate(target).ok_or(CommandError::NotFound(target))?;
    match path {
        ObjectPath::Report { report } => Ok(FilterContainer::Report { report }),
        ObjectPath::Page { report, page } => Ok(FilterContainer::Page { report, page }),
        ObjectPath::Visual {
            report,
            page,
            visual,
        } => Ok(FilterContainer::Visual {
            report,
            page,
            visual,
        }),
        other => Err(CommandError::WrongKind {
            id: target,
            expected: ObjectKind::Visual,
            actual: other.kind(),
        }),
    }
}

fn container_slots_mut(
    doc: &mut Document,
    container: FilterContainer,
) -> Result<(&mut Vec<Filter>, &mut PropertyBag), CommandError> {
    match container {
        FilterContainer::Report { report } => {
            let r = doc
                .reports
                .get_mut(report)
                .ok_or(CommandError::NotFound(ObjectId::UNASSIGNED))?;
            Ok((&mut r.filters, &mut r.extra))
        }
        FilterContainer::Page { report, page } => {
            let p = doc
                .reports
                .get_mut(report)
                .and_then(|r| r.pages.get_mut(page))
                .ok_or(CommandError::NotFound(ObjectId::UNASSIGNED))?;
            Ok((&mut p.filters, &mut p.extra))
        }
        FilterContainer::Visual {
            report,
            page,
            visual,
        } => {
            let v = doc
                .reports
                .get_mut(report)
                .and_then(|r| r.pages.get_mut(page))
                .and_then(|p| p.visuals.get_mut(visual))
                .ok_or(CommandError::NotFound(ObjectId::UNASSIGNED))?;
            Ok((&mut v.filters, &mut v.extra))
        }
    }
}

fn filter_sort_key(filter: &Filter) -> String {
    filter
        .display_name
        .clone()
        .or_else(|| {
            filter
                .field
                .as_ref()
                .and_then(|f| f.property())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| filter.name.clone())
        .to_ascii_lowercase()
}

fn filter_sort_order_from_extra(extra: &PropertyBag) -> FilterSortOrder {
    extra
        .get("filterSortOrder")
        .and_then(PropValue::as_str)
        .map(FilterSortOrder::parse)
        .unwrap_or_default()
}

/// Creates a new filter on a report, page, or visual (`EX-FLT-003`).
#[derive(Debug, Clone, PartialEq)]
pub struct CreateFilter {
    pub target: ObjectId,
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub field: Option<FieldExpr>,
    pub kind: FilterKind,
    pub condition: Option<Condition>,
    pub is_hidden_in_view_mode: bool,
    pub is_locked_in_view_mode: bool,
    pub ordinal: Option<i64>,
    pub require_single_select: bool,
    pub is_inverted_selection_mode: bool,
    pub how_created: Option<String>,
    pub raw: Value,
}

impl Command for CreateFilter {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let container = locate_filter_container(doc, self.target)?;
        let filter_id = doc.ids.next_id();
        let (filters, extra) = container_slots_mut(doc, container)?;
        let prev_filters = filters.clone();
        let prev_extra = extra.clone();

        let used: HashSet<String> = filters.iter().map(|f| f.name.clone()).collect();
        let name = match &self.name {
            Some(n) if !n.trim().is_empty() => {
                if used.contains(n) {
                    return Err(CommandError::NameConflict {
                        name: n.clone(),
                        existing: n.clone(),
                    });
                }
                n.clone()
            }
            _ => generate_pbir_id(&used, filter_id.get()),
        };

        let sort_order = filter_sort_order_from_extra(extra);
        let ordinal = if sort_order == FilterSortOrder::Custom {
            self.ordinal.or(Some(filters.len() as i64))
        } else {
            self.ordinal
        };

        let filter = Filter {
            id: filter_id,
            name,
            display_name: self
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            field: self.field.clone(),
            kind: self.kind.clone(),
            condition: self.condition.clone(),
            is_hidden_in_view_mode: self.is_hidden_in_view_mode,
            is_locked_in_view_mode: self.is_locked_in_view_mode,
            ordinal,
            require_single_select: self.require_single_select,
            is_inverted_selection_mode: self.is_inverted_selection_mode,
            how_created: Some(
                self.how_created
                    .clone()
                    .unwrap_or_else(|| "User".to_owned()),
            ),
            raw: self.raw.clone(),
            origin: None,
        };

        if sort_order == FilterSortOrder::Custom
            && let Some(ord) = ordinal
        {
            let pos = (ord.max(0) as usize).min(filters.len());
            filters.insert(pos, filter);
        } else {
            filters.push(filter);
        }

        Ok(Applied::new(
            RestoreContainerFilters {
                target: self.target,
                filters: prev_filters,
                extra: prev_extra,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectAdded { id: filter_id }],
        ))
    }

    fn label(&self) -> String {
        "Add filter".to_owned()
    }
}

/// Updates an existing filter's type, condition, visibility, lock, or display name (`EX-FLT-004`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UpdateFilter {
    pub filter: ObjectId,
    pub kind: Option<FilterKind>,
    pub condition: Option<Option<Condition>>,
    pub clear_condition: bool,
    pub raw: Option<Value>,
    pub display_name: Option<String>,
    pub is_locked_in_view_mode: Option<bool>,
    pub is_hidden_in_view_mode: Option<bool>,
    pub require_single_select: Option<bool>,
    pub is_inverted_selection_mode: Option<bool>,
}

impl Command for UpdateFilter {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let path = expect_kind(doc, self.filter, ObjectKind::Filter)?;
        let slot = filter_slot_mut(doc, path, self.filter)?;
        let prev = slot.clone();

        if let Some(kind) = &self.kind {
            slot.kind = kind.clone();
        }
        if self.clear_condition {
            slot.condition = None;
            if let Some(obj) = slot.raw.as_object_mut() {
                obj.remove("filter");
            }
        } else if let Some(cond) = &self.condition {
            slot.condition = cond.clone();
        }
        if let Some(raw) = &self.raw {
            slot.raw = raw.clone();
            if self.clear_condition
                && let Some(obj) = slot.raw.as_object_mut()
            {
                obj.remove("filter");
            }
        }
        if let Some(name) = &self.display_name {
            let trimmed = name.trim();
            slot.display_name = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            };
        }
        if let Some(locked) = self.is_locked_in_view_mode {
            slot.is_locked_in_view_mode = locked;
        }
        if let Some(hidden) = self.is_hidden_in_view_mode {
            slot.is_hidden_in_view_mode = hidden;
        }
        if let Some(single) = self.require_single_select {
            slot.require_single_select = single;
        }
        if let Some(inv) = self.is_inverted_selection_mode {
            slot.is_inverted_selection_mode = inv;
        }

        let events = if *slot != prev {
            vec![ChangeEvent::ObjectChanged { id: self.filter }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            RestoreFilter {
                filter: self.filter,
                snapshot: prev,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Update filter".to_owned()
    }
}

/// Deletes a filter from a report, page, or visual.
#[derive(Debug, Clone, PartialEq)]
pub struct DeleteFilter {
    pub filter: ObjectId,
}

impl Command for DeleteFilter {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let path = expect_kind(doc, self.filter, ObjectKind::Filter)?;
        let (target, filters, extra) = match path {
            ObjectPath::ReportFilter { report, filter } => {
                let r = doc
                    .reports
                    .get_mut(report)
                    .ok_or(CommandError::NotFound(self.filter))?;
                if filter >= r.filters.len() {
                    return Err(CommandError::NotFound(self.filter));
                }
                let prev_filters = r.filters.clone();
                let prev_extra = r.extra.clone();
                r.filters.remove(filter);
                (r.id, prev_filters, prev_extra)
            }
            ObjectPath::PageFilter {
                report,
                page,
                filter,
            } => {
                let p = doc
                    .reports
                    .get_mut(report)
                    .and_then(|r| r.pages.get_mut(page))
                    .ok_or(CommandError::NotFound(self.filter))?;
                if filter >= p.filters.len() {
                    return Err(CommandError::NotFound(self.filter));
                }
                let prev_filters = p.filters.clone();
                let prev_extra = p.extra.clone();
                p.filters.remove(filter);
                (p.id, prev_filters, prev_extra)
            }
            ObjectPath::VisualFilter {
                report,
                page,
                visual,
                filter,
            } => {
                let v = doc
                    .reports
                    .get_mut(report)
                    .and_then(|r| r.pages.get_mut(page))
                    .and_then(|p| p.visuals.get_mut(visual))
                    .ok_or(CommandError::NotFound(self.filter))?;
                if filter >= v.filters.len() {
                    return Err(CommandError::NotFound(self.filter));
                }
                let prev_filters = v.filters.clone();
                let prev_extra = v.extra.clone();
                v.filters.remove(filter);
                (v.id, prev_filters, prev_extra)
            }
            _ => return Err(CommandError::NotFound(self.filter)),
        };

        Ok(Applied::new(
            RestoreContainerFilters {
                target,
                filters,
                extra,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectRemoved { id: self.filter }],
        ))
    }

    fn label(&self) -> String {
        "Delete filter".to_owned()
    }
}

/// Reorders filters in a container, forcing `filterSortOrder = Custom` and
/// renumbering `ordinal = 0..n-1` (`EX-FLT-004`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReorderFilters {
    pub target: ObjectId,
    pub ordered_names: Vec<String>,
}

impl Command for ReorderFilters {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let container = locate_filter_container(doc, self.target)?;
        let (filters, extra) = container_slots_mut(doc, container)?;
        if self.ordered_names.len() != filters.len() {
            return Err(CommandError::Rejected(
                "ordered_names must match the number of filters".into(),
            ));
        }
        let mut seen = HashSet::with_capacity(self.ordered_names.len());
        let mut reordered = Vec::with_capacity(filters.len());
        for name in &self.ordered_names {
            if !seen.insert(name.as_str()) {
                return Err(CommandError::Rejected(format!(
                    "duplicate filter name '{name}'"
                )));
            }
            let Some(pos) = filters.iter().position(|f| f.name == *name) else {
                return Err(CommandError::Rejected(format!(
                    "unknown filter name '{name}'"
                )));
            };
            reordered.push(filters[pos].clone());
        }

        let prev_filters = mem::replace(filters, reordered);
        let prev_extra = extra.clone();
        for (i, f) in filters.iter_mut().enumerate() {
            f.ordinal = Some(i as i64);
        }
        extra.insert(
            "filterSortOrder".to_owned(),
            PropValue::Text(FilterSortOrder::Custom.as_str().to_owned()),
        );

        Ok(Applied::new(
            RestoreContainerFilters {
                target: self.target,
                filters: prev_filters,
                extra: prev_extra,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.target }],
        ))
    }

    fn label(&self) -> String {
        "Reorder filters".to_owned()
    }
}

/// Sets the filter sort order (`Ascending`, `Descending`, or `Custom`, `EX-FLT-004`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetFilterSortOrder {
    pub target: ObjectId,
    pub sort_order: FilterSortOrder,
}

impl Command for SetFilterSortOrder {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let container = locate_filter_container(doc, self.target)?;
        let (filters, extra) = container_slots_mut(doc, container)?;
        let prev_filters = filters.clone();
        let prev_extra = extra.clone();

        extra.insert(
            "filterSortOrder".to_owned(),
            PropValue::Text(self.sort_order.as_str().to_owned()),
        );
        match self.sort_order {
            FilterSortOrder::Ascending => {
                filters.sort_by_key(filter_sort_key);
            }
            FilterSortOrder::Descending => {
                filters.sort_by_key(|a| std::cmp::Reverse(filter_sort_key(a)));
            }
            FilterSortOrder::Custom => {
                for (i, f) in filters.iter_mut().enumerate() {
                    if f.ordinal.is_none() {
                        f.ordinal = Some(i as i64);
                    }
                }
            }
            FilterSortOrder::Unknown(_) => {}
        }

        Ok(Applied::new(
            RestoreContainerFilters {
                target: self.target,
                filters: prev_filters,
                extra: prev_extra,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.target }],
        ))
    }

    fn label(&self) -> String {
        "Set filter sort order".to_owned()
    }
}

/// Clears all filter conditions in a container while keeping the filter cards.
#[derive(Debug, Clone, PartialEq)]
pub struct ClearAllFilters {
    pub target: ObjectId,
}

impl Command for ClearAllFilters {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let container = locate_filter_container(doc, self.target)?;
        let (filters, extra) = container_slots_mut(doc, container)?;
        let prev_filters = filters.clone();
        let prev_extra = extra.clone();

        let mut events = Vec::new();
        for f in filters.iter_mut() {
            let had_cond = f.condition.take().is_some();
            let had_raw = f
                .raw
                .as_object_mut()
                .and_then(|o| o.remove("filter"))
                .is_some();
            if had_cond || had_raw {
                events.push(ChangeEvent::ObjectChanged { id: f.id });
            }
        }

        Ok(Applied::new(
            RestoreContainerFilters {
                target: self.target,
                filters: prev_filters,
                extra: prev_extra,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Clear all filters".to_owned()
    }
}

fn filter_slot_mut(
    doc: &mut Document,
    path: ObjectPath,
    id: ObjectId,
) -> Result<&mut Filter, CommandError> {
    match path {
        ObjectPath::ReportFilter { report, filter } => doc
            .reports
            .get_mut(report)
            .and_then(|r| r.filters.get_mut(filter)),
        ObjectPath::PageFilter {
            report,
            page,
            filter,
        } => doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.filters.get_mut(filter)),
        ObjectPath::VisualFilter {
            report,
            page,
            visual,
            filter,
        } => doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .and_then(|v| v.filters.get_mut(filter)),
        _ => None,
    }
    .ok_or(CommandError::NotFound(id))
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreFilter {
    filter: ObjectId,
    snapshot: Filter,
    label: String,
}

impl Command for RestoreFilter {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let path = expect_kind(doc, self.filter, ObjectKind::Filter)?;
        let slot = filter_slot_mut(doc, path, self.filter)?;
        let prev = mem::replace(slot, self.snapshot.clone());
        Ok(Applied::new(
            RestoreFilter {
                filter: self.filter,
                snapshot: prev,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.filter }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreContainerFilters {
    target: ObjectId,
    filters: Vec<Filter>,
    extra: PropertyBag,
    label: String,
}

impl Command for RestoreContainerFilters {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let container = locate_filter_container(doc, self.target)?;
        let (filters, extra) = container_slots_mut(doc, container)?;
        let prev_filters = mem::replace(filters, self.filters.clone());
        let prev_extra = mem::replace(extra, self.extra.clone());
        Ok(Applied::new(
            RestoreContainerFilters {
                target: self.target,
                filters: prev_filters,
                extra: prev_extra,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.target }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

// ---------------------------------------------------------------------------
// Selection Pane commands
// ---------------------------------------------------------------------------

/// Sets `is_hidden` on one or more visuals on a page in a single undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualVisibility {
    pub page: ObjectId,
    pub visuals: Vec<ObjectId>,
    pub hidden: bool,
}

impl Command for SetVisualVisibility {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        for id in &self.visuals {
            if !p.visuals.iter().any(|v| v.id == *id) {
                return Err(CommandError::NotFound(*id));
            }
        }
        let mut prev = Vec::with_capacity(self.visuals.len());
        let mut events = Vec::new();
        for id in &self.visuals {
            if let Some(v) = p.visuals.iter_mut().find(|v| v.id == *id) {
                let old = mem::replace(&mut v.is_hidden, self.hidden);
                prev.push((*id, old));
                if old != self.hidden {
                    events.push(ChangeEvent::ObjectChanged { id: *id });
                }
            }
        }
        Ok(Applied::new(
            RestoreVisualVisibility {
                page: self.page,
                entries: prev,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        if self.hidden {
            "Hide visuals".to_owned()
        } else {
            "Show visuals".to_owned()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreVisualVisibility {
    page: ObjectId,
    entries: Vec<(ObjectId, bool)>,
    label: String,
}

impl Command for RestoreVisualVisibility {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let mut prev = Vec::with_capacity(self.entries.len());
        let mut events = Vec::new();
        for &(id, hidden) in &self.entries {
            if let Some(v) = p.visuals.iter_mut().find(|v| v.id == id) {
                let old = mem::replace(&mut v.is_hidden, hidden);
                prev.push((id, old));
                if old != hidden {
                    events.push(ChangeEvent::ObjectChanged { id });
                }
            }
        }
        Ok(Applied::new(
            RestoreVisualVisibility {
                page: self.page,
                entries: prev,
                label: self.label.clone(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Renames a visual (`container_objects.title[0].properties.text`) or a visual
/// group (`visual.display_name`). Empty string is a no-op (`EX-SEL-008`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenameVisualOrGroup {
    pub visual: ObjectId,
    pub display_name: String,
}

impl Command for RenameVisualOrGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let trimmed = self.display_name.trim();
        let v = &mut doc.reports[report].pages[page].visuals[visual];
        let prev_display_name = v.display_name.clone();
        let prev_container = v.container_objects.clone();

        if trimmed.is_empty() {
            return Ok(Applied::new(
                RestoreVisualRename {
                    visual: self.visual,
                    display_name: prev_display_name,
                    container_objects: prev_container,
                    label: self.label(),
                },
                Vec::new(),
            ));
        }

        if v.is_group() {
            v.display_name = Some(trimmed.to_owned());
        } else {
            if !v.container_objects.is_object() {
                v.container_objects = Value::Object(Map::new());
            }
            if let Some(obj) = v.container_objects.as_object_mut() {
                let entries = obj
                    .entry("title".to_owned())
                    .or_insert_with(|| Value::Array(Vec::new()));
                if !entries.is_array() {
                    *entries = Value::Array(Vec::new());
                }
                if let Some(arr) = entries.as_array_mut() {
                    let lit_val =
                        json!({ "expr": { "Literal": { "Value": Literal::text(trimmed).raw } } });
                    if let Some(first) = arr.iter_mut().find(|e| e.get("selector").is_none()) {
                        if !first.is_object() {
                            *first = json!({});
                        }
                        if let Some(first_obj) = first.as_object_mut() {
                            let props = first_obj
                                .entry("properties".to_owned())
                                .or_insert_with(|| Value::Object(Map::new()));
                            if !props.is_object() {
                                *props = Value::Object(Map::new());
                            }
                            if let Some(props_obj) = props.as_object_mut() {
                                props_obj.insert("text".to_owned(), lit_val);
                            }
                        }
                    } else {
                        arr.push(json!({ "properties": { "text": lit_val } }));
                    }
                }
            }
        }

        Ok(Applied::new(
            RestoreVisualRename {
                visual: self.visual,
                display_name: prev_display_name,
                container_objects: prev_container,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.visual }],
        ))
    }

    fn label(&self) -> String {
        "Rename visual".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreVisualRename {
    visual: ObjectId,
    display_name: Option<String>,
    container_objects: Value,
    label: String,
}

impl Command for RestoreVisualRename {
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
        let prev_display_name = mem::replace(&mut v.display_name, self.display_name.clone());
        let prev_container = mem::replace(&mut v.container_objects, self.container_objects.clone());
        let changed = prev_display_name != v.display_name || prev_container != v.container_objects;
        Ok(Applied::new(
            RestoreVisualRename {
                visual: self.visual,
                display_name: prev_display_name,
                container_objects: prev_container,
                label: self.label.clone(),
            },
            if changed {
                vec![ChangeEvent::ObjectChanged { id: self.visual }]
            } else {
                Vec::new()
            },
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Reorders visual Z-order using Power BI midpoint spacing (`ORDER_STEP = 1000`,
/// `ORDER_MIN_GAP = 5`, `ORDER_RANGE = 1e7`, `EX-SEL-005/006`).
///
/// Either `ordered_visuals` (top layer first, highest `z` first) or
/// `visual` + `before_visual` / `after_visual` (in top-layer-first order) can be given.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualZOrder {
    pub page: ObjectId,
    pub visual: Option<ObjectId>,
    pub before_visual: Option<ObjectId>,
    pub after_visual: Option<ObjectId>,
    pub ordered_visuals: Option<Vec<ObjectId>>,
}

impl Command for SetVisualZOrder {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev_visuals = p.visuals.clone();
        let mut events = Vec::new();

        if let Some(ordered) = &self.ordered_visuals {
            if ordered.len() != p.visuals.len() {
                return Err(CommandError::Rejected(
                    "ordered_visuals must include all visuals on the page".into(),
                ));
            }
            let n = ordered.len().max(1) as f64;
            let step = (ORDER_RANGE / n).min(ORDER_STEP);
            let count = ordered.len();
            let mut seen = HashSet::with_capacity(count);
            for (i, id) in ordered.iter().enumerate() {
                if !seen.insert(*id) {
                    return Err(CommandError::Rejected("duplicate visual id".into()));
                }
                let Some(v) = p.visuals.iter_mut().find(|v| v.id == *id) else {
                    return Err(CommandError::NotFound(*id));
                };
                let new_z = (count - i) as f64 * step;
                if (v.position.z - new_z).abs() > f64::EPSILON {
                    v.position.z = new_z;
                    events.push(ChangeEvent::ObjectChanged { id: *id });
                }
            }
            return Ok(Applied::new(
                RestoreVisualsSlice {
                    page: self.page,
                    visuals: prev_visuals,
                    label: self.label(),
                },
                events,
            ));
        }

        let target_id = self
            .visual
            .ok_or_else(|| CommandError::Rejected("visual or ordered_visuals required".into()))?;
        if !p.visuals.iter().any(|v| v.id == target_id) {
            return Err(CommandError::NotFound(target_id));
        }

        // Top layer first (highest z first).
        let mut top_first: Vec<usize> = (0..p.visuals.len()).collect();
        top_first.sort_by(|&a, &b| p.visuals[b].position.z.total_cmp(&p.visuals[a].position.z));
        let Some(from_pos) = top_first
            .iter()
            .position(|&idx| p.visuals[idx].id == target_id)
        else {
            return Err(CommandError::NotFound(target_id));
        };
        let moved_idx = top_first.remove(from_pos);

        let insert_pos = if let Some(before_id) = self.before_visual {
            top_first
                .iter()
                .position(|&idx| p.visuals[idx].id == before_id)
                .ok_or(CommandError::NotFound(before_id))?
        } else if let Some(after_id) = self.after_visual {
            top_first
                .iter()
                .position(|&idx| p.visuals[idx].id == after_id)
                .ok_or(CommandError::NotFound(after_id))?
                + 1
        } else {
            return Err(CommandError::Rejected(
                "before_visual, after_visual, or ordered_visuals required".into(),
            ));
        };
        top_first.insert(insert_pos, moved_idx);

        let above_z = insert_pos
            .checked_sub(1)
            .map(|i| p.visuals[top_first[i]].position.z);
        let below_z = top_first
            .get(insert_pos + 1)
            .map(|&i| p.visuals[i].position.z);

        let need_normalize = match (above_z, below_z) {
            (Some(a), Some(b)) => (a - b).abs() < ORDER_MIN_GAP,
            _ => false,
        };

        if need_normalize {
            let n = top_first.len().max(1) as f64;
            let step = (ORDER_RANGE / n).min(ORDER_STEP);
            let count = top_first.len();
            for (i, &vis_idx) in top_first.iter().enumerate() {
                let new_z = (count - i) as f64 * step;
                if (p.visuals[vis_idx].position.z - new_z).abs() > f64::EPSILON {
                    p.visuals[vis_idx].position.z = new_z;
                    events.push(ChangeEvent::ObjectChanged {
                        id: p.visuals[vis_idx].id,
                    });
                }
            }
        } else {
            let new_z = match (above_z, below_z) {
                (Some(a), Some(b)) => (a + b) / 2.0,
                (None, Some(b)) => b + ORDER_STEP,
                (Some(a), None) => a - ORDER_STEP,
                (None, None) => ORDER_STEP,
            };
            if (p.visuals[moved_idx].position.z - new_z).abs() > f64::EPSILON {
                p.visuals[moved_idx].position.z = new_z;
                events.push(ChangeEvent::ObjectChanged { id: target_id });
            }
        }

        Ok(Applied::new(
            RestoreVisualsSlice {
                page: self.page,
                visuals: prev_visuals,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Reorder visual layers".to_owned()
    }
}

/// Sets tab order explicitly (including `< 0` for skip from tab order), by
/// ordered visual list (`i * 5`), or by visual position (`y` then `x`, `i * 5`, `EX-SEL-007`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SetTabOrder {
    pub page: ObjectId,
    pub ordered_visuals: Option<Vec<ObjectId>>,
    pub entries: Vec<(ObjectId, Option<i64>)>,
    pub reset_by_position: bool,
}

impl Command for SetTabOrder {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev_visuals = p.visuals.clone();
        let mut events = Vec::new();

        if self.reset_by_position {
            let positions: Vec<(f32, f32)> = p
                .visuals
                .iter()
                .map(|v| (v.position.x as f32, v.position.y as f32))
                .collect();
            let tabs = order_by_position(&positions);
            for (v, tab) in p.visuals.iter_mut().zip(tabs) {
                let next = Some(tab as i64);
                if v.position.tab_order != next {
                    v.position.tab_order = next;
                    events.push(ChangeEvent::ObjectChanged { id: v.id });
                }
            }
        } else if let Some(ordered) = &self.ordered_visuals {
            for (i, id) in ordered.iter().enumerate() {
                let Some(v) = p.visuals.iter_mut().find(|v| v.id == *id) else {
                    return Err(CommandError::NotFound(*id));
                };
                let next = Some((i as f64 * TAB_ORDER_STEP) as i64);
                if v.position.tab_order != next {
                    v.position.tab_order = next;
                    events.push(ChangeEvent::ObjectChanged { id: *id });
                }
            }
        } else {
            for &(id, tab_order) in &self.entries {
                let Some(v) = p.visuals.iter_mut().find(|v| v.id == id) else {
                    return Err(CommandError::NotFound(id));
                };
                if v.position.tab_order != tab_order {
                    v.position.tab_order = tab_order;
                    events.push(ChangeEvent::ObjectChanged { id });
                }
            }
        }

        Ok(Applied::new(
            RestoreVisualsSlice {
                page: self.page,
                visuals: prev_visuals,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Set tab order".to_owned()
    }
}

/// Moves visuals in the selection tree into `target_group` (or root when `None`),
/// optionally merging source groups into `target_group` (`EX-SEL-012/013`).
#[derive(Debug, Clone, PartialEq)]
pub struct MoveVisualInTree {
    pub page: ObjectId,
    pub visuals: Vec<ObjectId>,
    pub target_group: Option<ObjectId>,
    pub merge: bool,
}

impl Command for MoveVisualInTree {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let target_name = match self.target_group {
            Some(gid) => {
                let Some(g) = p.visuals.iter().find(|v| v.id == gid) else {
                    return Err(CommandError::NotFound(gid));
                };
                if !g.is_group() {
                    return Err(CommandError::Rejected(
                        "target_group must be a visual group".into(),
                    ));
                }
                Some(g.name.clone())
            }
            None => None,
        };

        for id in &self.visuals {
            if !p.visuals.iter().any(|v| v.id == *id) {
                return Err(CommandError::NotFound(*id));
            }
            if let Some(gid) = self.target_group
                && *id == gid
            {
                return Err(CommandError::Rejected(
                    "cannot move a group into itself".into(),
                ));
            }
        }

        // Prevent moving an ancestor group into one of its descendants.
        if let Some(gid) = self.target_group {
            let mut cursor = p.visuals.iter().find(|v| v.id == gid);
            for _ in 0..MAX_GROUP_DEPTH {
                let Some(curr) = cursor else {
                    break;
                };
                if let Some(parent) = p.parent_group(curr) {
                    if self.visuals.contains(&parent.id) {
                        return Err(CommandError::Rejected(
                            "cannot move a group into its own descendant".into(),
                        ));
                    }
                    cursor = Some(parent);
                } else {
                    break;
                }
            }
        }

        let prev_visuals = p.visuals.clone();
        let mut events = Vec::new();
        let mut absorbed_groups = Vec::new();

        if self.merge
            && let Some(ref tgt_name) = target_name
        {
            for id in &self.visuals {
                if let Some(v) = p.visuals.iter().find(|v| v.id == *id)
                    && v.is_group()
                {
                    absorbed_groups.push(v.name.clone());
                }
            }
            for v in &mut p.visuals {
                if let Some(parent) = &v.parent_group_name
                    && absorbed_groups.iter().any(|g| g == parent)
                {
                    v.parent_group_name = Some(tgt_name.clone());
                    events.push(ChangeEvent::ObjectChanged { id: v.id });
                }
            }
        }

        for v in &mut p.visuals {
            if self.visuals.contains(&v.id)
                && !absorbed_groups.iter().any(|g| g == &v.name)
                && v.parent_group_name != target_name
            {
                v.parent_group_name = target_name.clone();
                events.push(ChangeEvent::ObjectChanged { id: v.id });
            }
        }

        if !absorbed_groups.is_empty() {
            p.visuals
                .retain(|v| !absorbed_groups.iter().any(|g| g == &v.name));
        }

        Ok(Applied::new(
            RestoreVisualsSlice {
                page: self.page,
                visuals: prev_visuals,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        if self.merge {
            "Merge into group".to_owned()
        } else {
            "Move visual in selection tree".to_owned()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreVisualsSlice {
    page: ObjectId,
    visuals: Vec<Visual>,
    label: String,
}

impl Command for RestoreVisualsSlice {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let p = &mut doc.reports[report].pages[page];
        let prev = mem::replace(&mut p.visuals, self.visuals.clone());
        Ok(Applied::new(
            RestoreVisualsSlice {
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
// Bookmark commands
// ---------------------------------------------------------------------------

/// Updates bookmark options (`suppressData`, `suppressDisplay`,
/// `suppressActiveSection`, `applyOnlyToTargetVisuals`, `targetVisualNames`, `EX-BMK-006`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetBookmarkOptions {
    pub report: ObjectId,
    pub bookmark: String,
    pub data: bool,
    pub display: bool,
    pub current_page: bool,
    pub target_visuals: Option<Vec<String>>,
}

impl Command for SetBookmarkOptions {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();
        let opts = BookmarkOptions {
            data: self.data,
            display: self.display,
            current_page: self.current_page,
            selected_visuals_only: self.target_visuals.is_some(),
        };
        let target_refs: Vec<&str> = self
            .target_visuals
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(String::as_str)
            .collect();
        let json_opts = opts.to_json(&target_refs);

        let mut found = false;
        for b in &mut rep.bookmarks {
            if b.name == self.bookmark || names_eq(&b.display_name, &self.bookmark) {
                b.options = json_opts.clone();
                found = true;
                break;
            }
            for c in &mut b.children {
                if c.name == self.bookmark || names_eq(&c.display_name, &self.bookmark) {
                    c.options = json_opts.clone();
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
            RestoreBookmarksSlice {
                report: self.report,
                bookmarks: prev,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Set bookmark options".to_owned()
    }
}

/// Reorders bookmarks at root level or within a bookmark group (`EX-BMK-007`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReorderBookmarks {
    pub report: ObjectId,
    pub ordered_ids: Vec<String>,
    pub group_id: Option<String>,
}

impl Command for ReorderBookmarks {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = rep.bookmarks.clone();

        // Collect all non-group and group entries by name so bookmarks can move
        // between root and a group or be reordered within either.
        if let Some(ref gid) = self.group_id {
            let group_exists = rep
                .bookmarks
                .iter()
                .any(|b| b.name == *gid || names_eq(&b.display_name, gid));
            if !group_exists {
                return Err(CommandError::Rejected(format!(
                    "bookmark group '{gid}' not found"
                )));
            }
            let mut extracted = Vec::with_capacity(self.ordered_ids.len());
            for id in &self.ordered_ids {
                if let Some(b) = take_bookmark(&mut rep.bookmarks, id) {
                    if b.is_group() {
                        rep.bookmarks = prev;
                        return Err(CommandError::Rejected(
                            "cannot nest a bookmark group inside another group".into(),
                        ));
                    }
                    extracted.push(b);
                } else {
                    rep.bookmarks = prev;
                    return Err(CommandError::Rejected(format!("bookmark '{id}' not found")));
                }
            }
            if let Some(group) = rep
                .bookmarks
                .iter_mut()
                .find(|b| b.name == *gid || names_eq(&b.display_name, gid))
            {
                let mut rest = mem::take(&mut group.children);
                extracted.append(&mut rest);
                group.children = extracted;
            }
        } else {
            let mut extracted = Vec::with_capacity(self.ordered_ids.len());
            for id in &self.ordered_ids {
                if let Some(b) = take_bookmark(&mut rep.bookmarks, id) {
                    extracted.push(b);
                } else {
                    rep.bookmarks = prev;
                    return Err(CommandError::Rejected(format!("bookmark '{id}' not found")));
                }
            }
            extracted.append(&mut rep.bookmarks);
            rep.bookmarks = extracted;
        }

        Ok(Applied::new(
            RestoreBookmarksSlice {
                report: self.report,
                bookmarks: prev,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Reorder bookmarks".to_owned()
    }
}

fn take_bookmark(list: &mut Vec<Bookmark>, id: &str) -> Option<Bookmark> {
    if let Some(pos) = list
        .iter()
        .position(|b| b.name == id || names_eq(&b.display_name, id))
    {
        return Some(list.remove(pos));
    }
    for b in list.iter_mut() {
        if let Some(pos) = b
            .children
            .iter()
            .position(|c| c.name == id || names_eq(&c.display_name, id))
        {
            return Some(b.children.remove(pos));
        }
    }
    None
}

/// Ungroups a bookmark group, promoting its children to the group's position
/// in the root bookmark list (`EX-BMK-007`).
#[derive(Debug, Clone, PartialEq)]
pub struct UngroupBookmarks {
    pub report: ObjectId,
    pub group_id: String,
}

impl Command for UngroupBookmarks {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let Some(pos) = rep
            .bookmarks
            .iter()
            .position(|b| b.name == self.group_id || names_eq(&b.display_name, &self.group_id))
        else {
            return Err(CommandError::Rejected(format!(
                "bookmark group '{}' not found",
                self.group_id
            )));
        };
        if !rep.bookmarks[pos].is_group() {
            return Err(CommandError::Rejected(
                "target bookmark is not a group".into(),
            ));
        }
        let prev = rep.bookmarks.clone();
        let group = rep.bookmarks.remove(pos);
        for (offset, child) in group.children.into_iter().enumerate() {
            rep.bookmarks.insert(pos + offset, child);
        }

        Ok(Applied::new(
            RestoreBookmarksSlice {
                report: self.report,
                bookmarks: prev,
                label: self.label(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Ungroup bookmarks".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreBookmarksSlice {
    report: ObjectId,
    bookmarks: Vec<Bookmark>,
    label: String,
}

impl Command for RestoreBookmarksSlice {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = mem::replace(&mut rep.bookmarks, self.bookmarks.clone());
        Ok(Applied::new(
            RestoreBookmarksSlice {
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
// Sync Slicers matrix command
// ---------------------------------------------------------------------------

/// Target state for one page in [`ApplySyncMatrix`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPageTarget {
    pub page: ObjectId,
    pub sync: bool,
    pub visible: bool,
}

/// Applies the Sync Slicers matrix as one atomic, reversible transaction
/// (`EX-SYNC-002/003/009`).
#[derive(Debug, Clone, PartialEq)]
pub struct ApplySyncMatrix {
    pub report: ObjectId,
    pub source_page: ObjectId,
    pub source_visual: ObjectId,
    pub group_name: String,
    pub field_changes: bool,
    pub filter_changes: bool,
    pub pages: Vec<SyncPageTarget>,
}

impl Command for ApplySyncMatrix {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        if self.group_name.trim().is_empty() {
            return Err(CommandError::Rejected(
                "sync group name must not be empty".into(),
            ));
        }

        let src_template = {
            let rep = &doc.reports[report];
            let src_page = rep
                .pages
                .iter()
                .find(|p| p.id == self.source_page)
                .ok_or(CommandError::NotFound(self.source_page))?;
            src_page
                .visuals
                .iter()
                .find(|v| v.id == self.source_visual)
                .ok_or(CommandError::NotFound(self.source_visual))?
                .clone()
        };
        let src_refs: Vec<&str> = src_template
            .projections
            .iter()
            .map(|p| p.query_ref.as_str())
            .collect();

        // Validate all target pages exist before mutating.
        for target in &self.pages {
            if !doc.reports[report]
                .pages
                .iter()
                .any(|p| p.id == target.page)
            {
                return Err(CommandError::NotFound(target.page));
            }
        }

        // Allocate IDs for any pages that will need a newly cloned slicer.
        let mut new_ids: Vec<(ObjectId, ObjectId)> = Vec::new();
        for target in &self.pages {
            if target.sync {
                let p = doc.reports[report]
                    .pages
                    .iter()
                    .find(|p| p.id == target.page)
                    .ok_or(CommandError::NotFound(target.page))?;
                let has_match =
                    find_matching_slicer(p, &self.group_name, &src_template.visual_type, &src_refs)
                        .is_some();
                if !has_match {
                    new_ids.push((target.page, doc.ids.next_id()));
                }
            }
        }

        let rep = &mut doc.reports[report];
        let prev_pages = rep.pages.clone();
        let mut events = Vec::new();

        let sync_group_json = json!({
            "groupName": self.group_name,
            "fieldChanges": self.field_changes,
            "filterChanges": self.filter_changes,
        });

        for target in &self.pages {
            let Some(p) = rep.pages.iter_mut().find(|p| p.id == target.page) else {
                continue;
            };
            let matched_idx =
                find_matching_slicer(p, &self.group_name, &src_template.visual_type, &src_refs);

            if target.sync {
                if let Some(idx) = matched_idx {
                    let v = &mut p.visuals[idx];
                    v.extra.insert(
                        "syncGroup".to_owned(),
                        PropValue::Json(sync_group_json.clone()),
                    );
                    v.is_hidden = !target.visible;
                    if self.filter_changes && v.id != self.source_visual {
                        v.objects = src_template.objects.clone();
                        v.filters = src_template.filters.clone();
                    }
                    events.push(ChangeEvent::ObjectChanged { id: v.id });
                } else if let Some((_, new_id)) =
                    new_ids.iter().find(|(pid, _)| *pid == target.page)
                {
                    let used_names: HashSet<String> =
                        p.visuals.iter().map(|v| v.name.clone()).collect();
                    let new_name = generate_pbir_id(&used_names, new_id.get());
                    let others: Vec<[f32; 4]> = p
                        .visuals
                        .iter()
                        .map(|v| {
                            [
                                v.position.x as f32,
                                v.position.y as f32,
                                v.position.width as f32,
                                v.position.height as f32,
                            ]
                        })
                        .collect();
                    let src_rect = [
                        src_template.position.x as f32,
                        src_template.position.y as f32,
                        src_template.position.width as f32,
                        src_template.position.height as f32,
                    ];
                    let pos_rect =
                        clone_position(src_rect, &others, (p.width as f32, p.height as f32));
                    let max_z = p
                        .visuals
                        .iter()
                        .map(|v| v.position.z)
                        .fold(0.0_f64, f64::max);
                    let next_tab = p
                        .visuals
                        .iter()
                        .filter_map(|v| v.position.tab_order)
                        .max()
                        .map(|t| t + TAB_ORDER_STEP as i64)
                        .or(Some(0));

                    let mut cloned = src_template.clone();
                    cloned.id = *new_id;
                    cloned.name = new_name;
                    cloned.parent_group_name = None;
                    cloned.is_hidden = !target.visible;
                    cloned.position.x = f64::from(pos_rect[0]);
                    cloned.position.y = f64::from(pos_rect[1]);
                    cloned.position.z = max_z + ORDER_STEP;
                    cloned.position.tab_order = next_tab;
                    // Avoid unused import warning for CLONE_OFFSET if only used via clone_position
                    let _ = CLONE_OFFSET;
                    cloned.extra.insert(
                        "syncGroup".to_owned(),
                        PropValue::Json(sync_group_json.clone()),
                    );
                    p.visuals.push(cloned);
                    events.push(ChangeEvent::ObjectAdded { id: *new_id });
                }
            } else if let Some(idx) = matched_idx {
                let v = &mut p.visuals[idx];
                let had_group = v.extra.shift_remove("syncGroup").is_some();
                let was_hidden = v.is_hidden;
                v.is_hidden = false;
                if had_group || was_hidden {
                    events.push(ChangeEvent::ObjectChanged { id: v.id });
                }
            }
        }

        Ok(Applied::new(
            RestoreReportPages {
                report: self.report,
                pages: prev_pages,
                label: self.label(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Update sync slicers".to_owned()
    }
}

fn find_matching_slicer(
    page: &Page,
    group_name: &str,
    visual_type: &str,
    src_refs: &[&str],
) -> Option<usize> {
    if let Some(pos) = page
        .visuals
        .iter()
        .position(|v| v.sync_group().is_some_and(|sg| sg.group_name == group_name))
    {
        return Some(pos);
    }
    page.visuals.iter().position(|v| {
        v.visual_type == visual_type
            && v.projections.len() == src_refs.len()
            && v.projections
                .iter()
                .zip(src_refs)
                .all(|(p, r)| p.query_ref == *r)
    })
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreReportPages {
    report: ObjectId,
    pages: Vec<Page>,
    label: String,
}

impl Command for RestoreReportPages {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let rep = &mut doc.reports[report];
        let prev = mem::replace(&mut rep.pages, self.pages.clone());
        Ok(Applied::new(
            RestoreReportPages {
                report: self.report,
                pages: prev,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::command::{GroupVisuals, History};
    use crate::query::LiteralValue;
    use crate::report::Projection;
    use crate::test_support::sample_document;

    fn assert_round_trip(
        doc: &mut Document,
        command: impl Command + 'static,
        check: impl FnOnce(&Document, &[ChangeEvent]),
    ) {
        let original = doc.clone();
        let mut history = History::new();
        history.execute(doc, command).unwrap();
        let after = doc.clone();
        assert_ne!(after, original);
        history.undo(doc).unwrap();
        let mut expected_original = original.clone();
        expected_original.ids = doc.ids.clone();
        assert_eq!(*doc, expected_original);
        history.redo(doc).unwrap();
        check(doc, &[]);
        let mut expected_after = after.clone();
        expected_after.ids = doc.ids.clone();
        assert_eq!(*doc, expected_after);
        history.undo(doc).unwrap();
        expected_original.ids = doc.ids.clone();
        assert_eq!(*doc, expected_original);
    }

    #[test]
    fn filter_crud_reorder_sort_and_clear_round_trip() {
        let mut doc = sample_document();
        let page_id = doc.reports[0].pages[0].id;

        assert_round_trip(
            &mut doc,
            CreateFilter {
                target: page_id,
                name: None,
                display_name: Some("Region".into()),
                field: Some(FieldExpr::column("Store", "Region")),
                kind: FilterKind::Categorical,
                condition: Some(Condition::In {
                    exprs: vec![FieldExpr::column("Store", "Region")],
                    values: vec![vec![Literal::text("West")]],
                }),
                is_hidden_in_view_mode: false,
                is_locked_in_view_mode: false,
                ordinal: None,
                require_single_select: true,
                is_inverted_selection_mode: false,
                how_created: None,
                raw: Value::Null,
            },
            |d, _| {
                let f = d.reports[0].pages[0].filters.last().unwrap();
                assert_eq!(f.name.len(), 20);
                assert_eq!(f.how_created.as_deref(), Some("User"));
                assert!(f.require_single_select);
            },
        );

        let filter_id = doc.reports[0].pages[0].filters[0].id;
        assert_round_trip(
            &mut doc,
            UpdateFilter {
                filter: filter_id,
                display_name: Some("Updated".into()),
                is_locked_in_view_mode: Some(true),
                clear_condition: true,
                ..UpdateFilter::default()
            },
            |d, _| {
                let f = &d.reports[0].pages[0].filters[0];
                assert_eq!(f.display_name.as_deref(), Some("Updated"));
                assert!(f.is_locked_in_view_mode);
                assert!(f.condition.is_none());
            },
        );

        assert_round_trip(
            &mut doc,
            SetFilterSortOrder {
                target: page_id,
                sort_order: FilterSortOrder::Descending,
            },
            |d, _| {
                assert_eq!(
                    d.reports[0].pages[0]
                        .extra
                        .get("filterSortOrder")
                        .and_then(PropValue::as_str),
                    Some("Descending")
                );
            },
        );

        let f_names: Vec<String> = doc.reports[0].pages[0]
            .filters
            .iter()
            .map(|f| f.name.clone())
            .collect();
        if f_names.len() >= 2 {
            let mut rev = f_names;
            rev.reverse();
            assert_round_trip(
                &mut doc,
                ReorderFilters {
                    target: page_id,
                    ordered_names: rev.clone(),
                },
                |d, _| {
                    let actual: Vec<String> = d.reports[0].pages[0]
                        .filters
                        .iter()
                        .map(|f| f.name.clone())
                        .collect();
                    assert_eq!(actual, rev);
                    assert_eq!(d.reports[0].pages[0].filters[0].ordinal, Some(0));
                },
            );
        }

        assert_round_trip(&mut doc, ClearAllFilters { target: page_id }, |d, _| {
            assert!(
                d.reports[0].pages[0]
                    .filters
                    .iter()
                    .all(|f| f.condition.is_none())
            );
        });

        assert_round_trip(&mut doc, DeleteFilter { filter: filter_id }, |d, _| {
            assert!(
                !d.reports[0].pages[0]
                    .filters
                    .iter()
                    .any(|f| f.id == filter_id)
            );
        });
    }

    #[test]
    fn selection_visibility_rename_z_tab_and_tree_round_trip() {
        let mut doc = sample_document();
        let page_id = doc.reports[0].pages[0].id;
        let v0 = doc.reports[0].pages[0].visuals[0].id;
        let v1 = doc.reports[0].pages[0].visuals[1].id;

        assert_round_trip(
            &mut doc,
            SetVisualVisibility {
                page: page_id,
                visuals: vec![v0],
                hidden: true,
            },
            |d, _| {
                assert!(d.reports[0].pages[0].visuals[0].is_hidden);
                let name = &d.reports[0].pages[0].visuals[0].name;
                assert!(d.reports[0].pages[0].effectively_hidden(name));
            },
        );

        assert_round_trip(
            &mut doc,
            RenameVisualOrGroup {
                visual: v0,
                display_name: "Sales Chart".into(),
            },
            |d, _| {
                assert_eq!(
                    d.reports[0].pages[0].visuals[0].title_text().as_deref(),
                    Some("Sales Chart")
                );
            },
        );

        // Empty rename is a no-op
        let before = doc.clone();
        let mut history = History::new();
        let ev = history
            .execute(
                &mut doc,
                RenameVisualOrGroup {
                    visual: v0,
                    display_name: "   ".into(),
                },
            )
            .unwrap();
        assert!(ev.is_empty());
        assert_eq!(doc, before);

        assert_round_trip(
            &mut doc,
            SetTabOrder {
                page: page_id,
                ordered_visuals: None,
                entries: vec![(v0, Some(-1))],
                reset_by_position: false,
            },
            |d, _| {
                assert_eq!(
                    d.reports[0].pages[0].visuals[0].position.tab_order,
                    Some(-1)
                );
            },
        );

        assert_round_trip(
            &mut doc,
            SetTabOrder {
                page: page_id,
                reset_by_position: true,
                ..SetTabOrder::default()
            },
            |d, _| {
                assert!(
                    d.reports[0].pages[0]
                        .visuals
                        .iter()
                        .all(|v| v.position.tab_order.is_some())
                );
            },
        );

        assert_round_trip(
            &mut doc,
            SetVisualZOrder {
                page: page_id,
                visual: Some(v0),
                before_visual: Some(v1),
                after_visual: None,
                ordered_visuals: None,
            },
            |d, _| {
                assert!(
                    d.reports[0].pages[0].visuals[0].position.z
                        > d.reports[0].pages[0].visuals[1].position.z
                );
            },
        );

        // Group visuals checks unique "Group N" and ScaleMode
        let mut h = History::new();
        h.execute(
            &mut doc,
            GroupVisuals {
                page: page_id,
                visuals: vec![v0, v1],
                group_name: None,
            },
        )
        .unwrap();
        let grp = doc.reports[0].pages[0].visuals.last().unwrap().clone();
        assert!(grp.is_group());
        assert_eq!(grp.display_name.as_deref(), Some("Group 1"));
        assert_eq!(
            grp.extra.get("groupMode").and_then(PropValue::as_str),
            Some("ScaleMode")
        );

        assert_round_trip(
            &mut doc,
            MoveVisualInTree {
                page: page_id,
                visuals: vec![v0],
                target_group: None,
                merge: false,
            },
            |d, _| {
                assert!(d.reports[0].pages[0].visuals[0].parent_group_name.is_none());
            },
        );
    }

    #[test]
    fn bookmark_options_reorder_ungroup_and_sync_matrix_round_trip() {
        let mut doc = sample_document();
        let report_id = doc.reports[0].id;
        doc.reports[0].bookmarks = vec![
            Bookmark {
                name: "b1".into(),
                display_name: "First".into(),
                ..Bookmark::default()
            },
            Bookmark {
                name: "b2".into(),
                display_name: "Second".into(),
                ..Bookmark::default()
            },
        ];

        assert_round_trip(
            &mut doc,
            SetBookmarkOptions {
                report: report_id,
                bookmark: "b1".into(),
                data: false,
                display: true,
                current_page: false,
                target_visuals: Some(vec!["v1".into()]),
            },
            |d, _| {
                let opts = &d.reports[0].bookmarks[0].options;
                assert_eq!(opts["suppressData"], true);
                assert_eq!(opts["suppressActiveSection"], true);
                assert!(opts.get("suppressDisplay").is_none());
                assert_eq!(opts["applyOnlyToTargetVisuals"], true);
            },
        );

        assert_round_trip(
            &mut doc,
            ReorderBookmarks {
                report: report_id,
                ordered_ids: vec!["b2".into(), "b1".into()],
                group_id: None,
            },
            |d, _| {
                assert_eq!(d.reports[0].bookmarks[0].name, "b2");
                assert_eq!(d.reports[0].bookmarks[1].name, "b1");
            },
        );

        // Group then UngroupBookmarks
        doc.reports[0].bookmarks = vec![Bookmark {
            name: "g1".into(),
            display_name: "Group 1".into(),
            children: vec![
                Bookmark {
                    name: "b1".into(),
                    display_name: "First".into(),
                    ..Bookmark::default()
                },
                Bookmark {
                    name: "b2".into(),
                    display_name: "Second".into(),
                    ..Bookmark::default()
                },
            ],
            ..Bookmark::default()
        }];
        assert_round_trip(
            &mut doc,
            UngroupBookmarks {
                report: report_id,
                group_id: "g1".into(),
            },
            |d, _| {
                assert_eq!(d.reports[0].bookmarks.len(), 2);
                assert_eq!(d.reports[0].bookmarks[0].name, "b1");
            },
        );

        // SyncMatrix: add a slicer on page 0 and sync to page 1
        let p0_id = doc.reports[0].pages[0].id;
        let p1_id = doc.reports[0].pages[1].id;
        let slicer_id = doc.ids.next_id();
        doc.reports[0].pages[0].visuals.push(Visual {
            id: slicer_id,
            name: "slicer0".into(),
            visual_type: "slicer".into(),
            projections: vec![Projection {
                role: "Values".into(),
                field: FieldExpr::column("Store", "Region"),
                query_ref: "Store.Region".into(),
                ..Projection::default()
            }],
            ..Visual::default()
        });
        let p1_visuals_before = doc.reports[0].pages[1].visuals.len();

        assert_round_trip(
            &mut doc,
            ApplySyncMatrix {
                report: report_id,
                source_page: p0_id,
                source_visual: slicer_id,
                group_name: "Region1".into(),
                field_changes: true,
                filter_changes: true,
                pages: vec![
                    SyncPageTarget {
                        page: p0_id,
                        sync: true,
                        visible: true,
                    },
                    SyncPageTarget {
                        page: p1_id,
                        sync: true,
                        visible: false,
                    },
                ],
            },
            |d, _| {
                assert_eq!(d.reports[0].pages[1].visuals.len(), p1_visuals_before + 1);
                let cloned = d.reports[0].pages[1].visuals.last().unwrap();
                assert!(cloned.is_hidden);
                let sg = cloned.sync_group().unwrap();
                assert_eq!(sg.group_name, "Region1");
                assert!(sg.field_changes);
                assert!(sg.filter_changes);
            },
        );
        let _ = LiteralValue::Null;
    }
}
