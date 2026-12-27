//! Report, page, visual-type, projection, resource, and theme commands.

use std::collections::HashSet;
use std::mem;

use super::rename::validate_name;
use super::{Applied, ChangeEvent, Command, CommandError, expect_kind};
use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::names::names_eq;
use crate::props::PropValue;
use crate::query::{Filter, SortItem};
use crate::report::{Page, Projection, ResourceItem, ResourcePackage, ThemeRef};

fn unique_page_internal_name(pages: &[Page], prefix: &str) -> String {
    let mut n = pages.len() + 1;
    loop {
        let candidate = format!("{prefix}{n}");
        if !pages.iter().any(|p| p.name == candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn unique_page_display_name(pages: &[Page], base: &str) -> String {
    let trimmed = base.trim();
    let seed = if trimmed.is_empty() { "Page" } else { trimmed };
    if !pages.iter().any(|p| names_eq(&p.display_name, seed)) {
        return seed.to_owned();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{seed} ({n})");
        if !pages.iter().any(|p| names_eq(&p.display_name, &candidate)) {
            return candidate;
        }
        n += 1;
    }
}

/// Inserts a new blank page into a report.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatePage {
    pub report: ObjectId,
    pub display_name: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub index: Option<usize>,
}

impl Command for CreatePage {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let display = self.display_name.trim();
        validate_name(display)?;
        if let Some(w) = self.width
            && (!w.is_finite() || w <= 0.0)
        {
            return Err(CommandError::Rejected("page width must be positive".into()));
        }
        if let Some(h) = self.height
            && (!h.is_finite() || h <= 0.0)
        {
            return Err(CommandError::Rejected(
                "page height must be positive".into(),
            ));
        }

        let id = doc.ids.next_id();
        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let name = unique_page_internal_name(&report_mut.pages, "ReportSection");
        let display_name = unique_page_display_name(&report_mut.pages, display);

        let page = Page {
            id,
            name,
            display_name,
            width: self.width.unwrap_or(1280.0),
            height: self.height.unwrap_or(720.0),
            ..Page::default()
        };

        let insert_at = self
            .index
            .map(|i| i.min(report_mut.pages.len()))
            .unwrap_or(report_mut.pages.len());
        report_mut.pages.insert(insert_at, page);

        Ok(Applied::new(
            RemovePageAt {
                report: self.report,
                page: id,
            },
            vec![ChangeEvent::ObjectAdded { id }],
        ))
    }

    fn label(&self) -> String {
        "New page".to_owned()
    }
}

/// Internal inverse for `CreatePage` and `DuplicatePage` (allows removing even if
/// we restore an exact snapshot; `DeletePage` enforces non-last-page).
#[derive(Debug, Clone, PartialEq)]
struct RemovePageAt {
    report: ObjectId,
    page: ObjectId,
}

impl Command for RemovePageAt {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let removed = report_mut.pages.remove(page);
        let old_active = report_mut.active_page.clone();
        if report_mut.active_page.as_deref() == Some(removed.name.as_str()) {
            report_mut.active_page = report_mut.pages.first().map(|p| p.name.clone());
        }
        let page_id = removed.id;
        Ok(Applied::new(
            RestorePageAt {
                report: self.report,
                index: page,
                page: removed,
                active_page: old_active,
            },
            vec![ChangeEvent::ObjectRemoved { id: page_id }],
        ))
    }

    fn label(&self) -> String {
        "Remove page".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePageAt {
    report: ObjectId,
    index: usize,
    page: Page,
    active_page: Option<String>,
}

impl Command for RestorePageAt {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let idx = self.index.min(report_mut.pages.len());
        let page_id = self.page.id;
        report_mut.pages.insert(idx, self.page.clone());
        report_mut.active_page = self.active_page.clone();
        Ok(Applied::new(
            RemovePageAt {
                report: self.report,
                page: page_id,
            },
            vec![ChangeEvent::ObjectAdded { id: page_id }],
        ))
    }

    fn label(&self) -> String {
        "Restore page".to_owned()
    }
}

/// Duplicates an existing page (and all its visuals/filters with fresh `ObjectId`s).
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicatePage {
    pub page: ObjectId,
    pub display_name: Option<String>,
}

impl Command for DuplicatePage {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let report_ref = doc
            .reports
            .get(report)
            .ok_or(CommandError::NotFound(self.page))?;
        let report_id = report_ref.id;
        let source = report_ref
            .pages
            .get(page)
            .ok_or(CommandError::NotFound(self.page))?
            .clone();

        let requested = self
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("Duplicate of {}", source.display_name));
        let display_name = unique_page_display_name(&report_ref.pages, &requested);
        let internal_name = unique_page_internal_name(&report_ref.pages, "ReportSection");

        let mut cloned = source;
        let new_page_id = doc.ids.next_id();
        cloned.id = new_page_id;
        cloned.name = internal_name;
        cloned.display_name = display_name;
        for f in &mut cloned.filters {
            f.id = doc.ids.next_id();
        }
        for v in &mut cloned.visuals {
            v.id = doc.ids.next_id();
            for f in &mut v.filters {
                f.id = doc.ids.next_id();
            }
        }

        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.page))?;
        report_mut.pages.insert(page + 1, cloned);

        Ok(Applied::new(
            RemovePageAt {
                report: report_id,
                page: new_page_id,
            },
            vec![ChangeEvent::ObjectAdded { id: new_page_id }],
        ))
    }

    fn label(&self) -> String {
        "Duplicate page".to_owned()
    }
}

/// Renames a page's `display_name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePage {
    pub page: ObjectId,
    pub display_name: String,
}

impl Command for RenamePage {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let trimmed = self.display_name.trim();
        validate_name(trimmed)?;
        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.page))?;
        if report_mut
            .pages
            .iter()
            .enumerate()
            .any(|(i, p)| i != page && names_eq(&p.display_name, trimmed))
        {
            return Err(CommandError::NameConflict {
                name: trimmed.to_owned(),
                existing: format!("page '{trimmed}' already exists"),
            });
        }
        let slot = report_mut
            .pages
            .get_mut(page)
            .ok_or(CommandError::NotFound(self.page))?;
        let old = mem::replace(&mut slot.display_name, trimmed.to_owned());
        let events = if old == trimmed {
            Vec::new()
        } else {
            vec![ChangeEvent::ObjectRenamed {
                id: self.page,
                old: old.clone(),
                new: trimmed.to_owned(),
            }]
        };
        Ok(Applied::new(
            RenamePage {
                page: self.page,
                display_name: old,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Rename page".to_owned()
    }
}

/// Deletes a page from a report (refuses to delete the last remaining page).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletePage {
    pub page: ObjectId,
}

impl Command for DeletePage {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.page))?;
        if report_mut.pages.len() <= 1 {
            return Err(CommandError::Rejected(
                "cannot delete the last page of a report".into(),
            ));
        }
        let report_id = report_mut.id;
        let removed = report_mut.pages.remove(page);
        let old_active = report_mut.active_page.clone();
        if report_mut.active_page.as_deref() == Some(removed.name.as_str()) {
            let next_idx = page.min(report_mut.pages.len().saturating_sub(1));
            report_mut.active_page = report_mut.pages.get(next_idx).map(|p| p.name.clone());
        }
        Ok(Applied::new(
            RestorePageAt {
                report: report_id,
                index: page,
                page: removed,
                active_page: old_active,
            },
            vec![ChangeEvent::ObjectRemoved { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        "Delete page".to_owned()
    }
}

/// Reorders a report's pages. `page_order` must be a permutation of the report's page IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderPages {
    pub report: ObjectId,
    pub page_order: Vec<ObjectId>,
}

impl Command for ReorderPages {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let report_mut = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        if self.page_order.len() != report_mut.pages.len() {
            return Err(CommandError::Rejected(
                "pageOrder must include every page in the report".into(),
            ));
        }
        let seen: HashSet<ObjectId> = self.page_order.iter().copied().collect();
        if seen.len() != self.page_order.len() {
            return Err(CommandError::Rejected(
                "pageOrder contains duplicate page IDs".into(),
            ));
        }
        let old_order: Vec<ObjectId> = report_mut.pages.iter().map(|p| p.id).collect();
        let mut new_pages = Vec::with_capacity(report_mut.pages.len());
        for &pid in &self.page_order {
            let found = report_mut
                .pages
                .iter()
                .find(|p| p.id == pid)
                .cloned()
                .ok_or(CommandError::NotFound(pid))?;
            new_pages.push(found);
        }
        report_mut.pages = new_pages;
        Ok(Applied::new(
            ReorderPages {
                report: self.report,
                page_order: old_order,
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Reorder pages".to_owned()
    }
}

/// Shows or hides a page in reading view (`is_hidden`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetPageVisibility {
    pub page: ObjectId,
    pub is_hidden: bool,
}

impl Command for SetPageVisibility {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .ok_or(CommandError::NotFound(self.page))?;
        let old = mem::replace(&mut slot.is_hidden, self.is_hidden);
        let events = if old == self.is_hidden {
            Vec::new()
        } else {
            vec![ChangeEvent::ObjectChanged { id: self.page }]
        };
        Ok(Applied::new(
            SetPageVisibility {
                page: self.page,
                is_hidden: old,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        if self.is_hidden {
            "Hide page".to_owned()
        } else {
            "Show page".to_owned()
        }
    }
}

/// Changes a visual's `visual_type` and migrates its `projections` (e.g. `VisualLab::select`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualType {
    pub visual: ObjectId,
    pub visual_type: String,
    pub projections: Vec<Projection>,
}

impl Command for SetVisualType {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        validate_name(&self.visual_type)?;
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let old_type = mem::replace(&mut slot.visual_type, self.visual_type.clone());
        let old_projections = mem::replace(&mut slot.projections, self.projections.clone());
        let cleared_auto = slot.extra.shift_remove("autoSelectVisualType").is_some();
        let changed =
            old_type != self.visual_type || old_projections != self.projections || cleared_auto;
        let events = if changed {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            SetVisualType {
                visual: self.visual,
                visual_type: old_type,
                projections: old_projections,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        format!("Change visual to {}", self.visual_type)
    }
}

/// Replaces a visual's `projections` atomically (add/remove/move/setAggregation/rename).
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualProjections {
    pub visual: ObjectId,
    pub projections: Vec<Projection>,
}

impl Command for SetVisualProjections {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let old = mem::replace(&mut slot.projections, self.projections.clone());
        let events = if old == self.projections {
            Vec::new()
        } else {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        };
        Ok(Applied::new(
            SetVisualProjections {
                visual: self.visual,
                projections: old,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Edit visual fields".to_owned()
    }
}

/// Updates a report's theme references and resource packages atomically.
#[derive(Debug, Clone, PartialEq)]
pub struct SetReportTheme {
    pub report: ObjectId,
    pub theme: ThemeRef,
    pub resource_packages: Vec<ResourcePackage>,
}

impl Command for SetReportTheme {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let old_theme = mem::replace(&mut slot.theme, self.theme.clone());
        let old_pkgs = mem::replace(&mut slot.resource_packages, self.resource_packages.clone());
        let changed = old_theme != self.theme || old_pkgs != self.resource_packages;
        let events = if changed {
            vec![ChangeEvent::ObjectChanged { id: self.report }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            SetReportTheme {
                report: self.report,
                theme: old_theme,
                resource_packages: old_pkgs,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Change report theme".to_owned()
    }
}

/// Adds a resource item (e.g. an image) to a report's `RegisteredResources` package.
#[derive(Debug, Clone, PartialEq)]
pub struct AddResourceItem {
    pub report: ObjectId,
    pub package_name: String,
    pub package_kind: Option<String>,
    pub item: ResourceItem,
}

impl Command for AddResourceItem {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let old_pkgs = slot.resource_packages.clone();

        if let Some(pkg) = slot
            .resource_packages
            .iter_mut()
            .find(|p| p.name == self.package_name)
        {
            if let Some(existing) = pkg.items.iter_mut().find(|i| i.name == self.item.name) {
                *existing = self.item.clone();
            } else {
                pkg.items.push(self.item.clone());
            }
        } else {
            slot.resource_packages.push(ResourcePackage {
                name: self.package_name.clone(),
                kind: self.package_kind.clone(),
                items: vec![self.item.clone()],
                ..ResourcePackage::default()
            });
        }

        Ok(Applied::new(
            RestoreResourcePackages {
                report: self.report,
                resource_packages: old_pkgs,
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Add report resource".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreResourcePackages {
    report: ObjectId,
    resource_packages: Vec<ResourcePackage>,
}

impl Command for RestoreResourcePackages {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let current = mem::replace(&mut slot.resource_packages, self.resource_packages.clone());
        Ok(Applied::new(
            RestoreResourcePackages {
                report: self.report,
                resource_packages: current,
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        "Restore report resources".to_owned()
    }
}

/// Sets or removes a key in [`Report::extra`] (e.g. `slowDataSourceSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct SetReportExtra {
    pub report: ObjectId,
    pub key: String,
    pub value: Option<crate::PropValue>,
    pub label: String,
}

impl Command for SetReportExtra {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Report { report } = expect_kind(doc, self.report, ObjectKind::Report)?
        else {
            return Err(CommandError::NotFound(self.report));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .ok_or(CommandError::NotFound(self.report))?;
        let previous = match &self.value {
            Some(v) => slot.extra.insert(self.key.clone(), v.clone()),
            None => slot.extra.shift_remove(&self.key),
        };
        Ok(Applied::new(
            SetReportExtra {
                report: self.report,
                key: self.key.clone(),
                value: previous,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.report }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Replaces `visual.objects["general"][0]["properties"]["paragraphs"]` while preserving
/// other keys of `visual.objects`.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualTextRuns {
    pub visual: ObjectId,
    pub paragraphs: Option<serde_json::Value>,
}

impl Command for SetVisualTextRuns {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let old_objects = slot.objects.clone();
        set_object_card_property(
            &mut slot.objects,
            "general",
            "paragraphs",
            self.paragraphs.clone(),
        );
        let changed = old_objects != slot.objects;
        let events = if changed {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            RestoreVisualObjectsRaw {
                visual: self.visual,
                container: false,
                value: old_objects,
                label: "Edit textbox".to_owned(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Edit textbox".to_owned()
    }
}

/// Replaces `visual.container_objects["visualLink"]` while preserving other container objects.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualAction {
    pub visual: ObjectId,
    /// The `visualLink` array value (e.g. `[{"properties": {...}}]`), or `None` to remove it.
    pub action: Option<serde_json::Value>,
}

impl Command for SetVisualAction {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let old_container = slot.container_objects.clone();
        set_object_card(
            &mut slot.container_objects,
            "visualLink",
            self.action.clone(),
        );
        let changed = old_container != slot.container_objects;
        let events = if changed {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            RestoreVisualObjectsRaw {
                visual: self.visual,
                container: true,
                value: old_container,
                label: "Set visual action".to_owned(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Set visual action".to_owned()
    }
}

/// Replaces `visual.container_objects["visualTooltip"]` while preserving other container objects.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualTooltipConfig {
    pub visual: ObjectId,
    /// The `visualTooltip` array value (e.g. `[{"properties": {...}}]`), or `None` to remove it.
    pub tooltip: Option<serde_json::Value>,
}

impl Command for SetVisualTooltipConfig {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let old_container = slot.container_objects.clone();
        set_object_card(
            &mut slot.container_objects,
            "visualTooltip",
            self.tooltip.clone(),
        );
        let changed = old_container != slot.container_objects;
        let events = if changed {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            RestoreVisualObjectsRaw {
                visual: self.visual,
                container: true,
                value: old_container,
                label: "Set visual tooltip".to_owned(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Set visual tooltip".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreVisualObjectsRaw {
    visual: ObjectId,
    container: bool,
    value: serde_json::Value,
    label: String,
}

impl Command for RestoreVisualObjectsRaw {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let target = if self.container {
            &mut slot.container_objects
        } else {
            &mut slot.objects
        };
        let prev = mem::replace(target, self.value.clone());
        let events = if prev != *target {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            RestoreVisualObjectsRaw {
                visual: self.visual,
                container: self.container,
                value: prev,
                label: self.label.clone(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Replaces `visual.sort` (and `visual.extra["isDefaultSort"]`) atomically.
#[derive(Debug, Clone, PartialEq)]
pub struct SetVisualSortDefinition {
    pub visual: ObjectId,
    pub sort: Vec<SortItem>,
    pub is_default_sort: Option<bool>,
}

impl Command for SetVisualSortDefinition {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let old_sort = mem::replace(&mut slot.sort, self.sort.clone());
        let old_is_default = slot.extra.get("isDefaultSort").and_then(PropValue::as_bool);
        let old_extra_entry = if self.sort.is_empty() {
            slot.extra.shift_remove("isDefaultSort")
        } else {
            match self.is_default_sort {
                Some(b) => slot
                    .extra
                    .insert("isDefaultSort".to_owned(), PropValue::Bool(b)),
                None => slot.extra.shift_remove("isDefaultSort"),
            }
        };
        let new_is_default = slot.extra.get("isDefaultSort").and_then(PropValue::as_bool);
        let changed = old_sort != slot.sort || old_is_default != new_is_default;
        let events = if changed {
            vec![ChangeEvent::ObjectChanged { id: self.visual }]
        } else {
            Vec::new()
        };
        Ok(Applied::new(
            RestoreVisualSortDefinition {
                visual: self.visual,
                sort: old_sort,
                extra_is_default: old_extra_entry,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Set visual sort".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreVisualSortDefinition {
    visual: ObjectId,
    sort: Vec<SortItem>,
    extra_is_default: Option<PropValue>,
}

impl Command for RestoreVisualSortDefinition {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Visual {
            report,
            page,
            visual,
        } = expect_kind(doc, self.visual, ObjectKind::Visual)?
        else {
            return Err(CommandError::NotFound(self.visual));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .and_then(|p| p.visuals.get_mut(visual))
            .ok_or(CommandError::NotFound(self.visual))?;
        let prev_sort = mem::replace(&mut slot.sort, self.sort.clone());
        let prev_extra = match &self.extra_is_default {
            Some(v) => slot.extra.insert("isDefaultSort".to_owned(), v.clone()),
            None => slot.extra.shift_remove("isDefaultSort"),
        };
        let events = vec![ChangeEvent::ObjectChanged { id: self.visual }];
        Ok(Applied::new(
            RestoreVisualSortDefinition {
                visual: self.visual,
                sort: prev_sort,
                extra_is_default: prev_extra,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Restore visual sort".to_owned()
    }
}

/// Updates a page's binding (`page.extra["type"]`, `page.extra["pageBinding"]`),
/// optionally updating its bound page filters, visibility, and dimensions.
#[derive(Debug, Clone, PartialEq)]
pub struct SetPageBinding {
    pub page: ObjectId,
    /// `None` removes `"type"` (normal page); `Some("Tooltip")` / `Some("Drillthrough")`.
    pub page_type: Option<String>,
    /// `None` removes `"pageBinding"`; `Some(json)` sets `"pageBinding"`.
    pub page_binding: Option<serde_json::Value>,
    /// Replacement page filters when provided (`None` leaves `page.filters` unchanged).
    pub filters: Option<Vec<Filter>>,
    /// Replacement `is_hidden` when provided.
    pub is_hidden: Option<bool>,
    /// Replacement page width when provided.
    pub width: Option<f64>,
    /// Replacement page height when provided.
    pub height: Option<f64>,
}

impl Command for SetPageBinding {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        if let Some(w) = self.width
            && (!w.is_finite() || w <= 0.0)
        {
            return Err(CommandError::Rejected("page width must be positive".into()));
        }
        if let Some(h) = self.height
            && (!h.is_finite() || h <= 0.0)
        {
            return Err(CommandError::Rejected(
                "page height must be positive".into(),
            ));
        }

        let mut assigned_filters = self.filters.clone();
        if let Some(list) = &mut assigned_filters {
            for f in list.iter_mut() {
                if !f.id.is_assigned() {
                    f.id = doc.ids.next_id();
                }
            }
        }

        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .ok_or(CommandError::NotFound(self.page))?;

        let old_type = match &self.page_type {
            Some(t) => slot
                .extra
                .insert("type".to_owned(), PropValue::from(t.clone())),
            None => slot.extra.shift_remove("type"),
        };
        let old_binding = match &self.page_binding {
            Some(b) => slot
                .extra
                .insert("pageBinding".to_owned(), PropValue::Json(b.clone())),
            None => slot.extra.shift_remove("pageBinding"),
        };
        let old_filters = assigned_filters.map(|f| mem::replace(&mut slot.filters, f));
        let old_hidden = self.is_hidden.map(|h| mem::replace(&mut slot.is_hidden, h));
        let old_width = self.width.map(|w| mem::replace(&mut slot.width, w));
        let old_height = self.height.map(|h| mem::replace(&mut slot.height, h));

        Ok(Applied::new(
            RestorePageBinding {
                page: self.page,
                old_type,
                old_binding,
                old_filters,
                old_hidden,
                old_width,
                old_height,
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        "Set page binding".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestorePageBinding {
    page: ObjectId,
    old_type: Option<PropValue>,
    old_binding: Option<PropValue>,
    old_filters: Option<Vec<Filter>>,
    old_hidden: Option<bool>,
    old_width: Option<f64>,
    old_height: Option<f64>,
}

impl Command for RestorePageBinding {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Page { report, page } = expect_kind(doc, self.page, ObjectKind::Page)?
        else {
            return Err(CommandError::NotFound(self.page));
        };
        let slot = doc
            .reports
            .get_mut(report)
            .and_then(|r| r.pages.get_mut(page))
            .ok_or(CommandError::NotFound(self.page))?;
        let prev_type = match &self.old_type {
            Some(v) => slot.extra.insert("type".to_owned(), v.clone()),
            None => slot.extra.shift_remove("type"),
        };
        let prev_binding = match &self.old_binding {
            Some(v) => slot.extra.insert("pageBinding".to_owned(), v.clone()),
            None => slot.extra.shift_remove("pageBinding"),
        };
        let prev_filters = self
            .old_filters
            .as_ref()
            .map(|f| mem::replace(&mut slot.filters, f.clone()));
        let prev_hidden = self
            .old_hidden
            .map(|h| mem::replace(&mut slot.is_hidden, h));
        let prev_width = self.old_width.map(|w| mem::replace(&mut slot.width, w));
        let prev_height = self.old_height.map(|h| mem::replace(&mut slot.height, h));

        Ok(Applied::new(
            RestorePageBinding {
                page: self.page,
                old_type: prev_type,
                old_binding: prev_binding,
                old_filters: prev_filters,
                old_hidden: prev_hidden,
                old_width: prev_width,
                old_height: prev_height,
            },
            vec![ChangeEvent::ObjectChanged { id: self.page }],
        ))
    }

    fn label(&self) -> String {
        "Restore page binding".to_owned()
    }
}

fn set_object_card(root: &mut serde_json::Value, card: &str, value: Option<serde_json::Value>) {
    match value {
        Some(v) => {
            if !root.is_object() {
                *root = serde_json::Value::Object(serde_json::Map::new());
            }
            if let Some(obj) = root.as_object_mut() {
                obj.insert(card.to_owned(), v);
            }
        }
        None => {
            if let Some(obj) = root.as_object_mut() {
                obj.remove(card);
                if obj.is_empty() {
                    *root = serde_json::Value::Null;
                }
            }
        }
    }
}

fn set_object_card_property(
    root: &mut serde_json::Value,
    card: &str,
    property: &str,
    value: Option<serde_json::Value>,
) {
    if value.is_none() {
        let Some(obj) = root.as_object_mut() else {
            return;
        };
        if let Some(entries) = obj.get_mut(card).and_then(serde_json::Value::as_array_mut) {
            for entry in entries.iter_mut() {
                if entry.get("selector").is_none()
                    && let Some(props) = entry
                        .get_mut("properties")
                        .and_then(serde_json::Value::as_object_mut)
                {
                    props.remove(property);
                }
            }
            entries.retain(|e| {
                e.get("properties")
                    .and_then(serde_json::Value::as_object)
                    .is_some_and(|p| !p.is_empty())
            });
            if entries.is_empty() {
                obj.remove(card);
            }
        }
        if obj.is_empty() {
            *root = serde_json::Value::Null;
        }
        return;
    }

    let Some(val) = value else {
        return;
    };
    if !root.is_object() {
        *root = serde_json::Value::Object(serde_json::Map::new());
    }
    let Some(obj) = root.as_object_mut() else {
        return;
    };
    let entries = obj
        .entry(card.to_owned())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if !entries.is_array() {
        *entries = serde_json::Value::Array(Vec::new());
    }
    let Some(arr) = entries.as_array_mut() else {
        return;
    };
    if let Some(existing) = arr.iter_mut().find(|e| e.get("selector").is_none()) {
        if !existing.is_object() {
            *existing = serde_json::json!({});
        }
        if let Some(entry_obj) = existing.as_object_mut() {
            let props = entry_obj
                .entry("properties".to_owned())
                .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
            if !props.is_object() {
                *props = serde_json::Value::Object(serde_json::Map::new());
            }
            if let Some(props_obj) = props.as_object_mut() {
                props_obj.insert(property.to_owned(), val);
            }
        }
    } else {
        let mut props = serde_json::Map::new();
        props.insert(property.to_owned(), val);
        let mut entry = serde_json::Map::new();
        entry.insert("properties".to_owned(), serde_json::Value::Object(props));
        arr.push(serde_json::Value::Object(entry));
    }
}

#[cfg(test)]
mod authoring_tests {
    use super::*;
    use crate::command::History;
    use crate::query::{FieldExpr, SortDirection};
    use crate::report::{Report, Visual};

    fn sample_doc() -> (Document, ObjectId, ObjectId) {
        let mut doc = Document::default();
        let report_id = doc.ids.next_id();
        let page_id = doc.ids.next_id();
        let visual_id = doc.ids.next_id();
        doc.reports.push(Report {
            id: report_id,
            name: "Report".into(),
            pages: vec![Page {
                id: page_id,
                name: "ReportSection1".into(),
                display_name: "Page 1".into(),
                visuals: vec![Visual {
                    id: visual_id,
                    name: "v1".into(),
                    visual_type: "textbox".into(),
                    ..Visual::default()
                }],
                ..Page::default()
            }],
            ..Report::default()
        });
        (doc, page_id, visual_id)
    }

    #[test]
    fn spec01_commands_roundtrip_undo_redo() {
        let (mut doc, page_id, visual_id) = sample_doc();
        let baseline = doc.clone();
        let mut history = History::new();

        // 1. SetVisualTextRuns
        let para = serde_json::json!([{"textRuns": [{"value": "Hello"}]}]);
        history
            .execute(
                &mut doc,
                SetVisualTextRuns {
                    visual: visual_id,
                    paragraphs: Some(para.clone()),
                },
            )
            .unwrap();
        assert_eq!(
            doc.reports[0].pages[0].visuals[0].objects["general"][0]["properties"]["paragraphs"],
            para
        );
        history.undo(&mut doc).unwrap();
        assert_eq!(doc, baseline);
        history.redo(&mut doc).unwrap();
        assert_eq!(
            doc.reports[0].pages[0].visuals[0].objects["general"][0]["properties"]["paragraphs"],
            para
        );

        // 2. SetVisualAction
        let before_action = doc.clone();
        let link =
            serde_json::json!([{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}]);
        history
            .execute(
                &mut doc,
                SetVisualAction {
                    visual: visual_id,
                    action: Some(link.clone()),
                },
            )
            .unwrap();
        assert_eq!(
            doc.reports[0].pages[0].visuals[0].container_objects["visualLink"],
            link
        );
        history.undo(&mut doc).unwrap();
        assert_eq!(doc, before_action);

        // 3. SetVisualTooltipConfig
        let before_tip = doc.clone();
        let tip = serde_json::json!([{"properties": {"type": {"expr": {"Literal": {"Value": "'ReportPage'"}}}}}]);
        history
            .execute(
                &mut doc,
                SetVisualTooltipConfig {
                    visual: visual_id,
                    tooltip: Some(tip.clone()),
                },
            )
            .unwrap();
        assert_eq!(
            doc.reports[0].pages[0].visuals[0].container_objects["visualTooltip"],
            tip
        );
        history.undo(&mut doc).unwrap();
        assert_eq!(doc, before_tip);

        // 4. SetVisualSortDefinition
        let before_sort = doc.clone();
        history
            .execute(
                &mut doc,
                SetVisualSortDefinition {
                    visual: visual_id,
                    sort: vec![SortItem {
                        field: FieldExpr::measure("Sales", "Total"),
                        direction: SortDirection::Descending,
                    }],
                    is_default_sort: Some(false),
                },
            )
            .unwrap();
        assert_eq!(doc.reports[0].pages[0].visuals[0].sort.len(), 1);
        history.undo(&mut doc).unwrap();
        assert_eq!(doc, before_sort);

        // 5. SetPageBinding
        let before_binding = doc.clone();
        history
            .execute(
                &mut doc,
                SetPageBinding {
                    page: page_id,
                    page_type: Some("Tooltip".into()),
                    page_binding: Some(serde_json::json!({"name": "Pod", "type": "Tooltip"})),
                    filters: Some(vec![Filter {
                        name: "Filter_1".into(),
                        how_created: Some("Tooltip".into()),
                        ..Filter::default()
                    }]),
                    is_hidden: Some(true),
                    width: Some(320.0),
                    height: Some(240.0),
                },
            )
            .unwrap();
        assert!(doc.reports[0].pages[0].is_hidden);
        assert_eq!(doc.reports[0].pages[0].width, 320.0);
        assert_eq!(doc.reports[0].pages[0].filters.len(), 1);
        history.undo(&mut doc).unwrap();
        let mut expected = before_binding;
        expected.ids = doc.ids.clone();
        assert_eq!(doc, expected);
    }
}
