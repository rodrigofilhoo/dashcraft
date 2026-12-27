//! Reversible commands for Power Query groups, table refresh flags, and
//! enabling/disabling query load (`Table` <-> `NamedExpression`).

use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::names::{NameKind, names_eq, validate_name_text};
use crate::semantic::{
    Column, ExpressionKind, NamedExpression, Partition, PartitionMode, PartitionSource, QueryGroup,
    Relationship, Table, TablePermission,
};

use super::{Applied, ChangeEvent, Command, CommandError, expect_kind, model, model_mut};

/// Creates a Power Query [`QueryGroup`].
#[derive(Debug, Clone, PartialEq)]
pub struct CreateQueryGroup {
    pub group: QueryGroup,
    pub index: Option<usize>,
}

impl Command for CreateQueryGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let mut group = self.group.clone();
        validate_name_text(NameKind::Other, &group.folder)
            .map_err(|e| CommandError::InvalidName(e.to_string()))?;

        let m = model(doc)?;
        if let Some(existing) = m
            .query_groups
            .iter()
            .find(|g| names_eq(&g.folder, &group.folder))
        {
            return Err(CommandError::NameConflict {
                name: group.folder,
                existing: format!("query group '{}'", existing.folder),
            });
        }

        if !group.id.is_assigned() {
            group.id = doc.ids.next_id();
        } else {
            if doc.locate(group.id).is_some() {
                return Err(CommandError::Rejected(format!(
                    "cannot create query group '{}': ID {} is in use",
                    group.folder, group.id
                )));
            }
            doc.ids.reserve_through(group.id);
        }
        let id = group.id;

        let m = model_mut(doc)?;
        let idx = self
            .index
            .map(|i| i.min(m.query_groups.len()))
            .unwrap_or(m.query_groups.len());
        m.query_groups.insert(idx, group);

        Ok(Applied::new(
            DeleteQueryGroup { group: id },
            vec![ChangeEvent::ObjectAdded { id }],
        ))
    }

    fn label(&self) -> String {
        format!("Create query group '{}'", self.group.folder)
    }
}

/// Renames a [`QueryGroup`] and updates `query_group` references on all
/// partitions and [`NamedExpression`]s that point to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameQueryGroup {
    pub group: ObjectId,
    pub new_folder: String,
}

impl Command for RenameQueryGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::QueryGroup { group: idx } =
            expect_kind(doc, self.group, ObjectKind::QueryGroup)?
        else {
            return Err(CommandError::NotFound(self.group));
        };
        validate_name_text(NameKind::Other, &self.new_folder)
            .map_err(|e| CommandError::InvalidName(e.to_string()))?;

        let m = model(doc)?;
        let current = m
            .query_groups
            .get(idx)
            .ok_or(CommandError::NotFound(self.group))?;
        let old_folder = current.folder.clone();
        if old_folder == self.new_folder {
            return Ok(Applied::new(
                RenameQueryGroup {
                    group: self.group,
                    new_folder: old_folder,
                },
                Vec::new(),
            ));
        }

        if let Some(conflict) = m
            .query_groups
            .iter()
            .find(|g| g.id != self.group && names_eq(&g.folder, &self.new_folder))
        {
            return Err(CommandError::NameConflict {
                name: self.new_folder.clone(),
                existing: format!("query group '{}'", conflict.folder),
            });
        }

        let m = model_mut(doc)?;
        m.query_groups[idx].folder = self.new_folder.clone();

        let mut events = vec![ChangeEvent::ObjectRenamed {
            id: self.group,
            old: old_folder.clone(),
            new: self.new_folder.clone(),
        }];
        let mut prev_partitions = Vec::new();
        for t in &mut m.tables {
            let mut table_changed = false;
            for (p_idx, p) in t.partitions.iter_mut().enumerate() {
                if p.query_group
                    .as_deref()
                    .is_some_and(|qg| names_eq(qg, &old_folder))
                {
                    prev_partitions.push((t.id, p_idx, p.query_group.clone()));
                    p.query_group = Some(self.new_folder.clone());
                    table_changed = true;
                }
            }
            if table_changed {
                events.push(ChangeEvent::ObjectChanged { id: t.id });
            }
        }

        let mut prev_expressions = Vec::new();
        for e in &mut m.expressions {
            if e.query_group
                .as_deref()
                .is_some_and(|qg| names_eq(qg, &old_folder))
            {
                prev_expressions.push((e.id, e.query_group.clone()));
                e.query_group = Some(self.new_folder.clone());
                events.push(ChangeEvent::ObjectChanged { id: e.id });
            }
        }

        Ok(Applied::new(
            RestoreRenameQueryGroup {
                group: self.group,
                old_folder,
                new_folder: self.new_folder.clone(),
                prev_partitions,
                prev_expressions,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        format!("Rename query group to '{}'", self.new_folder)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RestoreRenameQueryGroup {
    group: ObjectId,
    old_folder: String,
    new_folder: String,
    prev_partitions: Vec<(ObjectId, usize, Option<String>)>,
    prev_expressions: Vec<(ObjectId, Option<String>)>,
}

impl Command for RestoreRenameQueryGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::QueryGroup { group: idx } =
            expect_kind(doc, self.group, ObjectKind::QueryGroup)?
        else {
            return Err(CommandError::NotFound(self.group));
        };
        let m = model_mut(doc)?;
        m.query_groups[idx].folder = self.old_folder.clone();

        let mut events = vec![ChangeEvent::ObjectRenamed {
            id: self.group,
            old: self.new_folder.clone(),
            new: self.old_folder.clone(),
        }];
        for (table_id, p_idx, prev) in &self.prev_partitions {
            if let Some(t) = m.tables.iter_mut().find(|t| t.id == *table_id)
                && let Some(p) = t.partitions.get_mut(*p_idx)
            {
                p.query_group = prev.clone();
                if !events.contains(&ChangeEvent::ObjectChanged { id: *table_id }) {
                    events.push(ChangeEvent::ObjectChanged { id: *table_id });
                }
            }
        }
        for (expr_id, prev) in &self.prev_expressions {
            if let Some(e) = m.expressions.iter_mut().find(|e| e.id == *expr_id) {
                e.query_group = prev.clone();
                events.push(ChangeEvent::ObjectChanged { id: *expr_id });
            }
        }

        Ok(Applied::new(
            RenameQueryGroup {
                group: self.group,
                new_folder: self.new_folder.clone(),
            },
            events,
        ))
    }

    fn label(&self) -> String {
        format!("Rename query group to '{}'", self.old_folder)
    }
}

/// Deletes a [`QueryGroup`] and clears `query_group` on any partitions or
/// [`NamedExpression`]s that belonged to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteQueryGroup {
    pub group: ObjectId,
}

impl Command for DeleteQueryGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::QueryGroup { group: idx } =
            expect_kind(doc, self.group, ObjectKind::QueryGroup)?
        else {
            return Err(CommandError::NotFound(self.group));
        };

        let m = model_mut(doc)?;
        let removed = m.query_groups.remove(idx);
        let folder = removed.folder.clone();

        let mut events = vec![ChangeEvent::ObjectRemoved { id: self.group }];
        let mut cleared_partitions = Vec::new();
        for t in &mut m.tables {
            let mut table_changed = false;
            for (p_idx, p) in t.partitions.iter_mut().enumerate() {
                if p.query_group
                    .as_deref()
                    .is_some_and(|qg| names_eq(qg, &folder))
                {
                    cleared_partitions.push((t.id, p_idx, p.query_group.take()));
                    table_changed = true;
                }
            }
            if table_changed {
                events.push(ChangeEvent::ObjectChanged { id: t.id });
            }
        }

        let mut cleared_expressions = Vec::new();
        for e in &mut m.expressions {
            if e.query_group
                .as_deref()
                .is_some_and(|qg| names_eq(qg, &folder))
            {
                cleared_expressions.push((e.id, e.query_group.take()));
                events.push(ChangeEvent::ObjectChanged { id: e.id });
            }
        }

        Ok(Applied::new(
            RestoreQueryGroup {
                group: removed,
                index: idx,
                cleared_partitions,
                cleared_expressions,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Delete query group".to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreQueryGroup {
    group: QueryGroup,
    index: usize,
    cleared_partitions: Vec<(ObjectId, usize, Option<String>)>,
    cleared_expressions: Vec<(ObjectId, Option<String>)>,
}

impl Command for RestoreQueryGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let id = self.group.id;
        if !id.is_assigned() || doc.locate(id).is_some() {
            return Err(CommandError::Rejected(format!(
                "cannot restore query group '{}': ID {id} is in use",
                self.group.folder
            )));
        }

        let m = model_mut(doc)?;
        let pos = self.index.min(m.query_groups.len());
        m.query_groups.insert(pos, self.group.clone());

        let mut events = vec![ChangeEvent::ObjectAdded { id }];
        for (table_id, p_idx, prev) in &self.cleared_partitions {
            if let Some(t) = m.tables.iter_mut().find(|t| t.id == *table_id)
                && let Some(p) = t.partitions.get_mut(*p_idx)
            {
                p.query_group = prev.clone();
                if !events.contains(&ChangeEvent::ObjectChanged { id: *table_id }) {
                    events.push(ChangeEvent::ObjectChanged { id: *table_id });
                }
            }
        }
        for (expr_id, prev) in &self.cleared_expressions {
            if let Some(e) = m.expressions.iter_mut().find(|e| e.id == *expr_id) {
                e.query_group = prev.clone();
                events.push(ChangeEvent::ObjectChanged { id: *expr_id });
            }
        }

        Ok(Applied::new(DeleteQueryGroup { group: id }, events))
    }

    fn label(&self) -> String {
        format!("Restore query group '{}'", self.group.folder)
    }
}

/// Sets `exclude_from_model_refresh` ("Include in report refresh" inverted)
/// on a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetTableRefreshFlag {
    pub table: ObjectId,
    pub exclude_from_model_refresh: bool,
}

impl Command for SetTableRefreshFlag {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Table { table: idx } = expect_kind(doc, self.table, ObjectKind::Table)?
        else {
            return Err(CommandError::NotFound(self.table));
        };
        let m = model_mut(doc)?;
        let t = m
            .tables
            .get_mut(idx)
            .ok_or(CommandError::NotFound(self.table))?;
        let previous = t.exclude_from_model_refresh;
        if previous == self.exclude_from_model_refresh {
            return Ok(Applied::new(
                SetTableRefreshFlag {
                    table: self.table,
                    exclude_from_model_refresh: previous,
                },
                Vec::new(),
            ));
        }
        t.exclude_from_model_refresh = self.exclude_from_model_refresh;
        Ok(Applied::new(
            SetTableRefreshFlag {
                table: self.table,
                exclude_from_model_refresh: previous,
            },
            vec![ChangeEvent::ObjectChanged { id: self.table }],
        ))
    }

    fn label(&self) -> String {
        if self.exclude_from_model_refresh {
            "Exclude table from report refresh".to_owned()
        } else {
            "Include table in report refresh".to_owned()
        }
    }
}

/// Enables or disables loading a Power Query query into the semantic model.
///
/// - When `enable` is `false`, `target` must be a [`Table`] with an M partition.
///   It is converted into a [`NamedExpression`] (preserving `query_group`,
///   `description`, `lineage_tag`, `annotations`, and `PBI_QueryOrder`), while
///   the full [`Table`] (and any relationships / role permissions on it) is kept
///   in the inverse command for lossless undo.
/// - When `enable` is `true`, `target` must be a non-parameter M
///   [`NamedExpression`]. It is promoted into a [`Table`] with an M partition
///   and the given `columns`.
#[derive(Debug, Clone, PartialEq)]
pub struct SetQueryLoadEnabled {
    pub target: ObjectId,
    pub enable: bool,
    pub columns: Vec<Column>,
}

impl Command for SetQueryLoadEnabled {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        if !self.enable {
            apply_disable_load(doc, self.target)
        } else {
            apply_enable_load(doc, self.target, &self.columns)
        }
    }

    fn label(&self) -> String {
        if self.enable {
            "Enable query load".to_owned()
        } else {
            "Disable query load".to_owned()
        }
    }
}

fn apply_disable_load(doc: &mut Document, target: ObjectId) -> Result<Applied, CommandError> {
    let ObjectPath::Table { table: table_idx } = expect_kind(doc, target, ObjectKind::Table)?
    else {
        return Err(CommandError::NotFound(target));
    };

    let m = model(doc)?;
    let table = m
        .tables
        .get(table_idx)
        .ok_or(CommandError::NotFound(target))?;

    let m_partition = table
        .partitions
        .iter()
        .find_map(|p| match &p.source {
            PartitionSource::M { expression } => Some((p, expression.clone())),
            _ => None,
        })
        .ok_or_else(|| {
            CommandError::Rejected(format!("table '{}' has no M partition", table.name))
        })?;

    if let Some(existing) = m
        .expressions
        .iter()
        .find(|e| names_eq(&e.name, &table.name))
    {
        return Err(CommandError::NameConflict {
            name: table.name.clone(),
            existing: format!("query '{}'", existing.name),
        });
    }

    let (partition_ref, m_text) = m_partition;
    let mut expr = NamedExpression::m(&table.name, &m_text);
    expr.description = table
        .description
        .clone()
        .or_else(|| partition_ref.description.clone());
    expr.query_group = partition_ref.query_group.clone();
    expr.lineage_tag = table.lineage_tag.clone();
    expr.annotations = table.annotations.clone();
    expr.id = doc.ids.next_id();
    let expr_id = expr.id;

    let m = model_mut(doc)?;
    let table_name = m.tables[table_idx].name.clone();
    let mut events = Vec::new();

    let mut relationships = Vec::new();
    let mut rel_idx = 0;
    m.relationships.retain(|r| {
        let joins = names_eq(&r.from.table, &table_name) || names_eq(&r.to.table, &table_name);
        if joins {
            relationships.push((rel_idx, r.clone()));
            events.push(ChangeEvent::ObjectRemoved { id: r.id });
        }
        rel_idx += 1;
        !joins
    });

    let mut permissions = Vec::new();
    for role in &mut m.roles {
        let mut perm_idx = 0;
        role.table_permissions.retain(|p| {
            let on_table = names_eq(&p.table, &table_name);
            if on_table {
                permissions.push((role.id, perm_idx, p.clone()));
                events.push(ChangeEvent::ObjectRemoved { id: p.id });
            }
            perm_idx += 1;
            !on_table
        });
    }

    let removed_table = m.tables.remove(table_idx);
    events.push(ChangeEvent::ObjectRemoved { id: target });
    m.expressions.push(expr);
    events.push(ChangeEvent::ObjectAdded { id: expr_id });

    Ok(Applied::new(
        RestoreQueryLoadDisabled {
            table: removed_table,
            table_index: table_idx,
            expression_id: expr_id,
            relationships,
            permissions,
        },
        events,
    ))
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreQueryLoadDisabled {
    table: Table,
    table_index: usize,
    expression_id: ObjectId,
    relationships: Vec<(usize, Relationship)>,
    permissions: Vec<(ObjectId, usize, TablePermission)>,
}

impl Command for RestoreQueryLoadDisabled {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let table_id = self.table.id;
        let ids: Vec<ObjectId> = std::iter::once(table_id)
            .chain(self.relationships.iter().map(|(_, r)| r.id))
            .chain(self.permissions.iter().map(|(_, _, p)| p.id))
            .collect();
        for &used in &ids {
            if !used.is_assigned() || doc.locate(used).is_some() {
                return Err(CommandError::Rejected(format!(
                    "cannot restore table '{}': ID {used} is in use",
                    self.table.name
                )));
            }
        }

        let ObjectPath::Expression {
            expression: expr_idx,
        } = expect_kind(doc, self.expression_id, ObjectKind::Expression)?
        else {
            return Err(CommandError::NotFound(self.expression_id));
        };

        let mut roles = Vec::new();
        for (role, _, _) in &self.permissions {
            let ObjectPath::Role { role: r } = expect_kind(doc, *role, ObjectKind::Role)? else {
                return Err(CommandError::NotFound(*role));
            };
            if !roles.iter().any(|(id, _)| id == role) {
                roles.push((*role, r));
            }
        }

        let m = model_mut(doc)?;
        let removed_expr = m.expressions.remove(expr_idx);
        let mut events = vec![ChangeEvent::ObjectRemoved {
            id: self.expression_id,
        }];

        let pos = self.table_index.min(m.tables.len());
        m.tables.insert(pos, self.table.clone());
        events.push(ChangeEvent::ObjectAdded { id: table_id });

        for (i, r) in &self.relationships {
            let at = (*i).min(m.relationships.len());
            m.relationships.insert(at, r.clone());
            events.push(ChangeEvent::ObjectAdded { id: r.id });
        }
        for (role, i, p) in &self.permissions {
            if let Some((_, r_idx)) = roles.iter().find(|(id, _)| id == role)
                && let Some(role_obj) = m.roles.get_mut(*r_idx)
            {
                let at = (*i).min(role_obj.table_permissions.len());
                role_obj.table_permissions.insert(at, p.clone());
                events.push(ChangeEvent::ObjectAdded { id: p.id });
            }
        }

        Ok(Applied::new(
            RedoQueryLoadDisabled {
                table_id,
                expression: removed_expr,
                expr_index: expr_idx,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        format!("Restore loaded table '{}'", self.table.name)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RedoQueryLoadDisabled {
    table_id: ObjectId,
    expression: NamedExpression,
    expr_index: usize,
}

impl Command for RedoQueryLoadDisabled {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let expr_id = self.expression.id;
        if !expr_id.is_assigned() || doc.locate(expr_id).is_some() {
            return Err(CommandError::Rejected(format!(
                "cannot restore expression '{}': ID {expr_id} is in use",
                self.expression.name
            )));
        }

        let ObjectPath::Table { table: table_idx } =
            expect_kind(doc, self.table_id, ObjectKind::Table)?
        else {
            return Err(CommandError::NotFound(self.table_id));
        };

        let m = model_mut(doc)?;
        let table_name = m.tables[table_idx].name.clone();
        let mut events = Vec::new();

        let mut relationships = Vec::new();
        let mut rel_idx = 0;
        m.relationships.retain(|r| {
            let joins = names_eq(&r.from.table, &table_name) || names_eq(&r.to.table, &table_name);
            if joins {
                relationships.push((rel_idx, r.clone()));
                events.push(ChangeEvent::ObjectRemoved { id: r.id });
            }
            rel_idx += 1;
            !joins
        });

        let mut permissions = Vec::new();
        for role in &mut m.roles {
            let mut perm_idx = 0;
            role.table_permissions.retain(|p| {
                let on_table = names_eq(&p.table, &table_name);
                if on_table {
                    permissions.push((role.id, perm_idx, p.clone()));
                    events.push(ChangeEvent::ObjectRemoved { id: p.id });
                }
                perm_idx += 1;
                !on_table
            });
        }

        let removed_table = m.tables.remove(table_idx);
        events.push(ChangeEvent::ObjectRemoved { id: self.table_id });

        let at = self.expr_index.min(m.expressions.len());
        m.expressions.insert(at, self.expression.clone());
        events.push(ChangeEvent::ObjectAdded { id: expr_id });

        Ok(Applied::new(
            RestoreQueryLoadDisabled {
                table: removed_table,
                table_index: table_idx,
                expression_id: expr_id,
                relationships,
                permissions,
            },
            events,
        ))
    }

    fn label(&self) -> String {
        "Disable query load".to_owned()
    }
}

fn apply_enable_load(
    doc: &mut Document,
    target: ObjectId,
    raw_columns: &[Column],
) -> Result<Applied, CommandError> {
    let ObjectPath::Expression {
        expression: expr_idx,
    } = expect_kind(doc, target, ObjectKind::Expression)?
    else {
        return Err(CommandError::NotFound(target));
    };

    let m = model(doc)?;
    let expr = m
        .expressions
        .get(expr_idx)
        .ok_or(CommandError::NotFound(target))?;

    if expr.kind != ExpressionKind::M {
        return Err(CommandError::Rejected(format!(
            "expression '{}' is not an M query",
            expr.name
        )));
    }
    if expr.is_parameter() {
        return Err(CommandError::Rejected(format!(
            "parameter '{}' cannot be loaded as a table",
            expr.name
        )));
    }
    if let Some(existing) = m.tables.iter().find(|t| names_eq(&t.name, &expr.name)) {
        return Err(CommandError::NameConflict {
            name: expr.name.clone(),
            existing: format!("table '{}'", existing.name),
        });
    }

    for (i, col) in raw_columns.iter().enumerate() {
        validate_name_text(NameKind::Column, &col.name)
            .map_err(|e| CommandError::InvalidName(e.to_string()))?;
        if let Some(dup) = raw_columns
            .iter()
            .take(i)
            .find(|c| names_eq(&c.name, &col.name))
        {
            return Err(CommandError::NameConflict {
                name: col.name.clone(),
                existing: format!("column '{}'", dup.name),
            });
        }
    }

    let table_id = doc.ids.next_id();
    let partition_id = doc.ids.next_id();
    let mut columns = Vec::with_capacity(raw_columns.len());
    for col in raw_columns {
        let mut c = col.clone();
        c.id = doc.ids.next_id();
        columns.push(c);
    }

    let m = model_mut(doc)?;
    let removed_expr = m.expressions.remove(expr_idx);
    let table = Table {
        id: table_id,
        name: removed_expr.name.clone(),
        description: removed_expr.description.clone(),
        lineage_tag: removed_expr.lineage_tag.clone(),
        columns,
        partitions: vec![Partition {
            id: partition_id,
            name: removed_expr.name.clone(),
            mode: PartitionMode::Import,
            source: PartitionSource::M {
                expression: removed_expr.full_expression(),
            },
            query_group: removed_expr.query_group.clone(),
            ..Partition::default()
        }],
        annotations: removed_expr.annotations.clone(),
        ..Table::default()
    };
    m.tables.push(table);

    Ok(Applied::new(
        RestoreQueryLoadEnabled {
            table_id,
            expression: removed_expr,
            expr_index: expr_idx,
        },
        vec![
            ChangeEvent::ObjectRemoved { id: target },
            ChangeEvent::ObjectAdded { id: table_id },
        ],
    ))
}

#[derive(Debug, Clone, PartialEq)]
struct RestoreQueryLoadEnabled {
    table_id: ObjectId,
    expression: NamedExpression,
    expr_index: usize,
}

impl Command for RestoreQueryLoadEnabled {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let expr_id = self.expression.id;
        if !expr_id.is_assigned() || doc.locate(expr_id).is_some() {
            return Err(CommandError::Rejected(format!(
                "cannot restore expression '{}': ID {expr_id} is in use",
                self.expression.name
            )));
        }

        let ObjectPath::Table { table: table_idx } =
            expect_kind(doc, self.table_id, ObjectKind::Table)?
        else {
            return Err(CommandError::NotFound(self.table_id));
        };

        let m = model_mut(doc)?;
        let removed_table = m.tables.remove(table_idx);
        let at = self.expr_index.min(m.expressions.len());
        m.expressions.insert(at, self.expression.clone());

        Ok(Applied::new(
            RedoQueryLoadEnabled {
                expression_id: expr_id,
                table: removed_table,
                table_index: table_idx,
            },
            vec![
                ChangeEvent::ObjectRemoved { id: self.table_id },
                ChangeEvent::ObjectAdded { id: expr_id },
            ],
        ))
    }

    fn label(&self) -> String {
        format!("Disable query load for '{}'", self.expression.name)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RedoQueryLoadEnabled {
    expression_id: ObjectId,
    table: Table,
    table_index: usize,
}

impl Command for RedoQueryLoadEnabled {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let table_id = self.table.id;
        if !table_id.is_assigned() || doc.locate(table_id).is_some() {
            return Err(CommandError::Rejected(format!(
                "cannot restore table '{}': ID {table_id} is in use",
                self.table.name
            )));
        }

        let ObjectPath::Expression {
            expression: expr_idx,
        } = expect_kind(doc, self.expression_id, ObjectKind::Expression)?
        else {
            return Err(CommandError::NotFound(self.expression_id));
        };

        let m = model_mut(doc)?;
        let removed_expr = m.expressions.remove(expr_idx);
        let at = self.table_index.min(m.tables.len());
        m.tables.insert(at, self.table.clone());

        Ok(Applied::new(
            RestoreQueryLoadEnabled {
                table_id,
                expression: removed_expr,
                expr_index: expr_idx,
            },
            vec![
                ChangeEvent::ObjectRemoved {
                    id: self.expression_id,
                },
                ChangeEvent::ObjectAdded { id: table_id },
            ],
        ))
    }

    fn label(&self) -> String {
        "Enable query load".to_owned()
    }
}
