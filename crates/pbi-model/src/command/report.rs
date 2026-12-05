//! Report, page, visual-type, projection, resource, and theme commands.

use std::collections::HashSet;
use std::mem;

use super::rename::validate_name;
use super::{Applied, ChangeEvent, Command, CommandError, expect_kind};
use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::names::names_eq;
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
        let changed = old_type != self.visual_type || old_projections != self.projections;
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
