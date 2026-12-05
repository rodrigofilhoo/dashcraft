//! Reversible commands for model-level [`NamedExpression`]s (M queries & parameters).

use super::{Applied, ChangeEvent, Command, CommandError, expect_kind};
use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::names::{NameKind, table_name_taken, validate_name_text};
use crate::semantic::{ExpressionKind, NamedExpression};

/// Creates a model-level [`NamedExpression`] (shared M query or parameter).
#[derive(Debug, Clone)]
pub struct CreateExpression {
    pub expression: NamedExpression,
    pub index: Option<usize>,
}

impl Command for CreateExpression {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let mut expr = self.expression.clone();
        validate_name_text(NameKind::Table, &expr.name)
            .map_err(|e| CommandError::InvalidName(e.to_string()))?;

        let model = doc.model.as_ref().ok_or(CommandError::NoModel)?;
        if table_name_taken(model, &expr.name, None) {
            return Err(CommandError::NameConflict {
                name: expr.name,
                existing: "an existing query or table".to_owned(),
            });
        }

        if !expr.id.is_assigned() {
            expr.id = doc.ids.next_id();
        } else {
            doc.ids.reserve_through(expr.id);
        }
        let id = expr.id;

        let model = doc.model.as_mut().ok_or(CommandError::NoModel)?;
        let idx = self
            .index
            .map(|i| i.min(model.expressions.len()))
            .unwrap_or(model.expressions.len());
        model.expressions.insert(idx, expr);

        Ok(Applied::new(
            DeleteExpression { expression: id },
            vec![ChangeEvent::ObjectAdded { id }],
        ))
    }

    fn label(&self) -> String {
        format!("Create query {}", self.expression.name)
    }
}

/// Deletes a model-level [`NamedExpression`].
#[derive(Debug, Clone)]
pub struct DeleteExpression {
    pub expression: ObjectId,
}

impl Command for DeleteExpression {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Expression { expression: idx } =
            expect_kind(doc, self.expression, ObjectKind::Expression)?
        else {
            return Err(CommandError::NotFound(self.expression));
        };
        let model = doc.model.as_mut().ok_or(CommandError::NoModel)?;
        let removed = model.expressions.remove(idx);
        let id = removed.id;
        Ok(Applied::new(
            CreateExpression {
                expression: removed,
                index: Some(idx),
            },
            vec![ChangeEvent::ObjectRemoved { id }],
        ))
    }

    fn label(&self) -> String {
        "Delete query".to_owned()
    }
}

/// Updates a [`NamedExpression`]'s text, metadata record, kind, description, or query group.
#[derive(Debug, Clone)]
pub struct SetExpression {
    pub expression: ObjectId,
    pub text: String,
    pub meta: Option<Option<String>>,
    pub kind: Option<ExpressionKind>,
    pub description: Option<Option<String>>,
    pub query_group: Option<Option<String>>,
}

impl Command for SetExpression {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Expression { expression: idx } =
            expect_kind(doc, self.expression, ObjectKind::Expression)?
        else {
            return Err(CommandError::NotFound(self.expression));
        };
        let model = doc.model.as_mut().ok_or(CommandError::NoModel)?;
        let target = model
            .expressions
            .get_mut(idx)
            .ok_or(CommandError::NotFound(self.expression))?;

        let inverse = SetExpression {
            expression: self.expression,
            text: target.expression.clone(),
            meta: self.meta.as_ref().map(|_| target.meta.clone()),
            kind: self.kind.as_ref().map(|_| target.kind.clone()),
            description: self
                .description
                .as_ref()
                .map(|_| target.description.clone()),
            query_group: self
                .query_group
                .as_ref()
                .map(|_| target.query_group.clone()),
        };

        target.expression = self.text.clone();
        if let Some(m) = &self.meta {
            target.meta = m.clone();
        }
        if let Some(k) = &self.kind {
            target.kind = k.clone();
        }
        if let Some(d) = &self.description {
            target.description = d.clone();
        }
        if let Some(g) = &self.query_group {
            target.query_group = g.clone();
        }

        Ok(Applied::new(
            inverse,
            vec![ChangeEvent::ObjectChanged {
                id: self.expression,
            }],
        ))
    }

    fn label(&self) -> String {
        "Update query".to_owned()
    }
}
