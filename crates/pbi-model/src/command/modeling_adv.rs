//! Wave 5 reversible commands: calculation groups, security roles,
//! linguistic schema (Q&A) metadata, and atomic model replacement (`tmdl.apply`).

use std::mem;

use super::{Applied, ChangeEvent, Command, CommandError, DeleteTable, expect_kind, model_mut};
use crate::document::{Document, ObjectKind};
use crate::ids::ObjectId;
use crate::names::{NameKind, names_equivalent, validate_name_text};
use crate::props::{Annotation, PropertyBag};
use crate::semantic::{CalculationGroup, Culture, Model, Role, Table, TableKind, TablePermission};

fn validate_role_name(name: &str) -> Result<(), CommandError> {
    validate_name_text(NameKind::Other, name)
        .map_err(|_| CommandError::InvalidName(name.to_owned()))
}

fn check_role_name_unique(
    roles: &[Role],
    name: &str,
    ignore_id: Option<ObjectId>,
) -> Result<(), CommandError> {
    if let Some(existing) = roles
        .iter()
        .find(|r| Some(r.id) != ignore_id && names_equivalent(&r.name, name))
    {
        return Err(CommandError::NameConflict {
            name: name.to_owned(),
            existing: format!("role '{}'", existing.name),
        });
    }
    Ok(())
}

/// Creates a calculation-group table.
#[derive(Debug, Clone)]
pub struct CreateCalculationGroup {
    pub table: Table,
    pub index: Option<usize>,
}

impl CreateCalculationGroup {
    pub fn created_id(doc: &Document) -> ObjectId {
        doc.ids.peek()
    }
}

impl Command for CreateCalculationGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let mut table = self.table.clone();
        if table.calculation_group.is_none() || table.kind() != TableKind::CalculationGroup {
            return Err(CommandError::Rejected(
                "calculation group table must contain a calculationGroup definition".to_owned(),
            ));
        }
        validate_name_text(NameKind::Table, &table.name)
            .map_err(|_| CommandError::InvalidName(table.name.clone()))?;

        {
            let model = doc.model.as_ref().ok_or(CommandError::NoModel)?;
            if let Some(existing) = model
                .tables
                .iter()
                .find(|t| names_equivalent(&t.name, &table.name))
            {
                return Err(CommandError::NameConflict {
                    name: table.name.clone(),
                    existing: format!("table '{}'", existing.name),
                });
            }
            if let Some(existing) = model
                .expressions
                .iter()
                .find(|e| names_equivalent(&e.name, &table.name))
            {
                return Err(CommandError::NameConflict {
                    name: table.name.clone(),
                    existing: format!("expression '{}'", existing.name),
                });
            }
        }

        let table_id = doc.ids.next_id();
        table.id = table_id;
        let mut events = vec![ChangeEvent::ObjectAdded { id: table_id }];
        for col in &mut table.columns {
            col.id = doc.ids.next_id();
            events.push(ChangeEvent::ObjectAdded { id: col.id });
        }
        for part in &mut table.partitions {
            part.id = doc.ids.next_id();
        }

        let model = model_mut(doc)?;
        let idx = self
            .index
            .unwrap_or(model.tables.len())
            .min(model.tables.len());
        model.tables.insert(idx, table);
        Ok(Applied::new(DeleteTable { table: table_id }, events))
    }

    fn label(&self) -> String {
        format!("Create calculation group '{}'", self.table.name)
    }
}

/// Replaces the `CalculationGroup` definition (precedence, items, selection
/// expressions) of an existing calculation-group table.
#[derive(Debug, Clone)]
pub struct SetCalculationGroup {
    pub table_id: ObjectId,
    pub calculation_group: CalculationGroup,
}

impl Command for SetCalculationGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        expect_kind(doc, self.table_id, ObjectKind::Table)?;
        let model = model_mut(doc)?;
        let table = model
            .tables
            .iter_mut()
            .find(|t| t.id == self.table_id)
            .ok_or(CommandError::NotFound(self.table_id))?;
        let Some(prev) = table.calculation_group.take() else {
            return Err(CommandError::Rejected(format!(
                "table '{}' is not a calculation group",
                table.name
            )));
        };
        table.calculation_group = Some(Box::new(self.calculation_group.clone()));
        Ok(Applied::new(
            SetCalculationGroup {
                table_id: self.table_id,
                calculation_group: *prev,
            },
            vec![ChangeEvent::ObjectChanged { id: self.table_id }],
        ))
    }

    fn label(&self) -> String {
        "Update calculation group".to_owned()
    }
}

/// Creates a security role (`Role`).
#[derive(Debug, Clone)]
pub struct CreateRole {
    pub role: Role,
    pub index: Option<usize>,
}

impl CreateRole {
    pub fn created_id(doc: &Document) -> ObjectId {
        doc.ids.peek()
    }
}

impl Command for CreateRole {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        validate_role_name(&self.role.name)?;
        {
            let model = doc.model.as_ref().ok_or(CommandError::NoModel)?;
            check_role_name_unique(&model.roles, &self.role.name, None)?;
        }
        let mut role = self.role.clone();
        role.id = doc.ids.next_id();
        for tp in &mut role.table_permissions {
            tp.id = doc.ids.next_id();
        }
        let id = role.id;
        let model = model_mut(doc)?;
        let idx = self
            .index
            .unwrap_or(model.roles.len())
            .min(model.roles.len());
        model.roles.insert(idx, role);
        Ok(Applied::new(
            DeleteRole { id },
            vec![ChangeEvent::ObjectAdded { id }],
        ))
    }

    fn label(&self) -> String {
        format!("Create role '{}'", self.role.name)
    }
}

/// Restores a deleted role at its original position (used as undo for `DeleteRole`).
#[derive(Debug, Clone)]
struct RestoreRole {
    role: Role,
    index: usize,
}

impl Command for RestoreRole {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let id = self.role.id;
        let model = model_mut(doc)?;
        let idx = self.index.min(model.roles.len());
        model.roles.insert(idx, self.role.clone());
        Ok(Applied::new(
            DeleteRole { id },
            vec![ChangeEvent::ObjectAdded { id }],
        ))
    }

    fn label(&self) -> String {
        format!("Restore role '{}'", self.role.name)
    }
}

/// Updates an existing security role.
#[derive(Debug, Clone)]
pub struct UpdateRole {
    pub id: ObjectId,
    pub name: String,
    pub description: Option<String>,
    pub model_permission: Option<String>,
    pub table_permissions: Vec<TablePermission>,
    pub extra: PropertyBag,
}

impl Command for UpdateRole {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        expect_kind(doc, self.id, ObjectKind::Role)?;
        validate_role_name(&self.name)?;
        {
            let model = doc.model.as_ref().ok_or(CommandError::NoModel)?;
            check_role_name_unique(&model.roles, &self.name, Some(self.id))?;
        }
        let mut next_perms = self.table_permissions.clone();
        for tp in &mut next_perms {
            if tp.id == ObjectId(0) {
                tp.id = doc.ids.next_id();
            }
        }
        let model = model_mut(doc)?;
        let role = model
            .roles
            .iter_mut()
            .find(|r| r.id == self.id)
            .ok_or(CommandError::NotFound(self.id))?;
        let prev = UpdateRole {
            id: self.id,
            name: role.name.clone(),
            description: role.description.clone(),
            model_permission: role.model_permission.clone(),
            table_permissions: role.table_permissions.clone(),
            extra: role.extra.clone(),
        };
        role.name = self.name.clone();
        role.description = self.description.clone();
        role.model_permission = self.model_permission.clone();
        role.table_permissions = next_perms;
        role.extra = self.extra.clone();
        Ok(Applied::new(
            prev,
            vec![ChangeEvent::ObjectChanged { id: self.id }],
        ))
    }

    fn label(&self) -> String {
        format!("Update role '{}'", self.name)
    }
}

/// Deletes a security role.
#[derive(Debug, Clone)]
pub struct DeleteRole {
    pub id: ObjectId,
}

impl Command for DeleteRole {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        expect_kind(doc, self.id, ObjectKind::Role)?;
        let model = model_mut(doc)?;
        let idx = model
            .roles
            .iter()
            .position(|r| r.id == self.id)
            .ok_or(CommandError::NotFound(self.id))?;
        let removed = model.roles.remove(idx);
        Ok(Applied::new(
            RestoreRole {
                role: removed,
                index: idx,
            },
            vec![ChangeEvent::ObjectRemoved { id: self.id }],
        ))
    }

    fn label(&self) -> String {
        "Delete role".to_owned()
    }
}

/// Sets or clears `linguistic_metadata` on a culture (creating the culture if absent).
#[derive(Debug, Clone)]
pub struct SetLinguisticMetadata {
    pub culture: String,
    pub linguistic_metadata: Option<String>,
}

#[derive(Debug, Clone)]
struct RestoreCultures {
    cultures: Vec<Culture>,
    model_id: ObjectId,
}

impl Command for RestoreCultures {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let model = model_mut(doc)?;
        let model_id = model.id;
        let prev = mem::replace(&mut model.cultures, self.cultures.clone());
        Ok(Applied::new(
            RestoreCultures {
                cultures: prev,
                model_id,
            },
            vec![ChangeEvent::ObjectChanged { id: self.model_id }],
        ))
    }

    fn label(&self) -> String {
        "Restore linguistic schema".to_owned()
    }
}

impl Command for SetLinguisticMetadata {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let culture_name = self.culture.trim();
        if culture_name.is_empty() {
            return Err(CommandError::InvalidName(self.culture.clone()));
        }
        let new_id = doc.ids.next_id();
        let model = model_mut(doc)?;
        let model_id = model.id;
        let prev_cultures = model.cultures.clone();
        if let Some(c) = model
            .cultures
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case(culture_name))
        {
            c.linguistic_metadata = self.linguistic_metadata.clone();
        } else if self.linguistic_metadata.is_some() {
            model.cultures.push(Culture {
                id: new_id,
                name: culture_name.to_owned(),
                linguistic_metadata: self.linguistic_metadata.clone(),
                ..Culture::default()
            });
        }
        Ok(Applied::new(
            RestoreCultures {
                cultures: prev_cultures,
                model_id,
            },
            vec![ChangeEvent::ObjectChanged { id: model_id }],
        ))
    }

    fn label(&self) -> String {
        format!("Update linguistic schema ({})", self.culture)
    }
}

/// Replaces the entire semantic model atomically (used by `tmdl.apply`).
#[derive(Debug, Clone)]
pub struct ReplaceModel {
    pub label: String,
    pub model: Box<Model>,
}

impl Command for ReplaceModel {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let Some(current) = doc.model.as_mut() else {
            return Err(CommandError::NoModel);
        };
        let model_id = current.id;
        let prev = Box::new(mem::replace(current, (*self.model).clone()));
        doc.assign_ids();
        Ok(Applied::new(
            ReplaceModel {
                label: self.label.clone(),
                model: prev,
            },
            vec![ChangeEvent::ObjectChanged { id: model_id }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Sets or clears a named annotation on the semantic model.
#[derive(Debug, Clone)]
pub struct SetModelAnnotation {
    pub name: String,
    pub value: Option<String>,
    pub label: String,
}

#[derive(Debug, Clone)]
struct RestoreModelAnnotations {
    annotations: Vec<Annotation>,
    model_id: ObjectId,
    label: String,
}

impl Command for RestoreModelAnnotations {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let model = model_mut(doc)?;
        let prev = mem::replace(&mut model.annotations, self.annotations.clone());
        Ok(Applied::new(
            RestoreModelAnnotations {
                annotations: prev,
                model_id: self.model_id,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: self.model_id }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

impl Command for SetModelAnnotation {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let model = model_mut(doc)?;
        let model_id = model.id;
        let prev = model.annotations.clone();
        match &self.value {
            Some(v) => {
                if let Some(existing) = model.annotations.iter_mut().find(|a| a.name == self.name) {
                    existing.value = v.clone();
                } else {
                    model
                        .annotations
                        .push(Annotation::new(self.name.clone(), v.clone()));
                }
            }
            None => {
                model.annotations.retain(|a| a.name != self.name);
            }
        }
        Ok(Applied::new(
            RestoreModelAnnotations {
                annotations: prev,
                model_id,
                label: self.label.clone(),
            },
            vec![ChangeEvent::ObjectChanged { id: model_id }],
        ))
    }

    fn label(&self) -> String {
        self.label.clone()
    }
}

/// Converts a `byConnection` report into a local editable composite model (`Make changes to this model`).
#[derive(Debug, Clone)]
pub struct EnableLocalModeling {
    pub model_name: String,
    pub dataset_path: String,
}

#[derive(Debug, Clone)]
struct RestoreLocalModeling {
    prev_model: Option<crate::semantic::Model>,
    prev_refs: Vec<(usize, crate::report::DatasetReference)>,
}

impl Command for RestoreLocalModeling {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let prev_model = mem::replace(&mut doc.model, self.prev_model.clone());
        let mut prev_refs = Vec::new();
        for (idx, r) in &self.prev_refs {
            if let Some(report) = doc.reports.get_mut(*idx) {
                let old = mem::replace(&mut report.dataset_reference, r.clone());
                prev_refs.push((*idx, old));
            }
        }
        let events = doc
            .model
            .as_ref()
            .map(|m| vec![ChangeEvent::ObjectChanged { id: m.id }])
            .unwrap_or_default();
        Ok(Applied::new(
            RestoreLocalModeling {
                prev_model,
                prev_refs,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Restore connection-only report".to_owned()
    }
}

impl Command for EnableLocalModeling {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let prev_model = doc.model.clone();
        let mut prev_refs = Vec::new();
        let mut connection_summary: Option<String> = None;

        for (idx, report) in doc.reports.iter_mut().enumerate() {
            if let crate::report::DatasetReference::ByConnection {
                connection_string, ..
            } = &report.dataset_reference
            {
                if connection_summary.is_none() {
                    connection_summary = connection_string.clone();
                }
                let old = mem::replace(
                    &mut report.dataset_reference,
                    crate::report::DatasetReference::ByPath {
                        path: self.dataset_path.clone(),
                    },
                );
                prev_refs.push((idx, old));
            }
        }

        if doc.model.is_none() {
            let mut model = crate::semantic::Model {
                name: self.model_name.clone(),
                ..Default::default()
            };
            if let Some(conn) = connection_summary {
                model
                    .annotations
                    .push(Annotation::new("dashcraft:compositeSource", conn));
            }
            doc.model = Some(model);
            doc.assign_ids();
        }

        let events = doc
            .model
            .as_ref()
            .map(|m| vec![ChangeEvent::ObjectChanged { id: m.id }])
            .unwrap_or_default();

        Ok(Applied::new(
            RestoreLocalModeling {
                prev_model,
                prev_refs,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Make changes to this model".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic::{
        CalculationGroupExpression, CalculationItem, Column, ColumnKind, DataType, Partition,
        PartitionSource,
    };
    use crate::test_support::sample_document;

    #[test]
    fn role_crud_roundtrip() {
        let mut doc = sample_document();
        let orig = doc.clone();
        let mut history = crate::History::new();

        let orig_roles = doc.model.as_ref().unwrap().roles.len();
        let created_id = CreateRole::created_id(&doc);
        let role = Role {
            name: "RegionWest".to_owned(),
            description: Some("West only".to_owned()),
            model_permission: Some("read".to_owned()),
            table_permissions: vec![TablePermission {
                table: "Stores".to_owned(),
                filter_expression: Some("[Region] = \"West\"".to_owned()),
                ..TablePermission::default()
            }],
            ..Role::default()
        };
        history
            .execute(&mut doc, CreateRole { role, index: None })
            .unwrap();
        assert_eq!(doc.model.as_ref().unwrap().roles.len(), orig_roles + 1);
        assert_eq!(doc.model.as_ref().unwrap().roles[orig_roles].id, created_id);

        history
            .execute(
                &mut doc,
                UpdateRole {
                    id: created_id,
                    name: "RegionEast".to_owned(),
                    description: None,
                    model_permission: Some("read".to_owned()),
                    table_permissions: vec![],
                    extra: PropertyBag::new(),
                },
            )
            .unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().roles[orig_roles].name,
            "RegionEast"
        );

        history
            .execute(&mut doc, DeleteRole { id: created_id })
            .unwrap();
        assert_eq!(doc.model.as_ref().unwrap().roles.len(), orig_roles);

        history.undo(&mut doc).unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().roles[orig_roles].name,
            "RegionEast"
        );
        history.undo(&mut doc).unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().roles[orig_roles].name,
            "RegionWest"
        );
        history.undo(&mut doc).unwrap();
        assert_eq!(doc.model, orig.model);
    }

    #[test]
    fn calc_group_create_and_update_roundtrip() {
        let mut doc = sample_document();
        let orig = doc.clone();
        let mut history = crate::History::new();

        let table_id = CreateCalculationGroup::created_id(&doc);
        let table = Table {
            name: "Time Intelligence".to_owned(),
            columns: vec![Column {
                name: "Time Calculation".to_owned(),
                data_type: DataType::String,
                kind: ColumnKind::Data {
                    source_column: "Name".to_owned(),
                },
                ..Column::default()
            }],
            partitions: vec![Partition {
                name: "Time Intelligence".to_owned(),
                source: PartitionSource::default(),
                ..Partition::default()
            }],
            calculation_group: Some(Box::new(CalculationGroup {
                precedence: 10,
                calculation_items: vec![CalculationItem::new("Current", "SELECTEDMEASURE()")],
                ..CalculationGroup::default()
            })),
            ..Table::default()
        };

        history
            .execute(&mut doc, CreateCalculationGroup { table, index: None })
            .unwrap();
        assert!(
            doc.model
                .as_ref()
                .unwrap()
                .tables
                .iter()
                .any(|t| t.id == table_id && t.kind() == TableKind::CalculationGroup)
        );

        history
            .execute(
                &mut doc,
                SetCalculationGroup {
                    table_id,
                    calculation_group: CalculationGroup {
                        precedence: 20,
                        no_selection_expression: Some(CalculationGroupExpression::new(
                            "SELECTEDMEASURE()",
                        )),
                        calculation_items: vec![CalculationItem::new(
                            "YTD",
                            "TOTALYTD(SELECTEDMEASURE(), 'Date'[Date])",
                        )],
                        ..CalculationGroup::default()
                    },
                },
            )
            .unwrap();

        history.undo(&mut doc).unwrap();
        history.undo(&mut doc).unwrap();
        assert_eq!(doc.model, orig.model);
    }

    #[test]
    fn linguistic_metadata_roundtrip() {
        let mut doc = sample_document();
        let orig = doc.clone();
        let mut history = crate::History::new();
        history
            .execute(
                &mut doc,
                SetLinguisticMetadata {
                    culture: "en-US".to_owned(),
                    linguistic_metadata: Some("{\"Version\":\"1.0.0\"}".to_owned()),
                },
            )
            .unwrap();
        assert_eq!(doc.model.as_ref().unwrap().cultures.len(), 1);
        history.undo(&mut doc).unwrap();
        assert_eq!(doc.model, orig.model);
    }
}
