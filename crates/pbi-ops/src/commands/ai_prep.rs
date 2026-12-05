//! AI preparation & verified answers commands persisted in model annotations.
//!
//! - `ai.prep.get`, `ai.prep.set`
//! - `ai.verifiedAnswers.list`, `ai.verifiedAnswers.upsert`, `ai.verifiedAnswers.remove`

use std::sync::Arc;

use pbi_model::Model;
use pbi_model::command::SetModelAnnotation;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::BASE;
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::workspace::{DocEntry, Workspace};

const AI_PREP_ANNOTATION: &str = "DashCraft_AiPrep";
const VERIFIED_ANSWERS_ANNOTATION: &str = "DashCraft_VerifiedAnswers";

fn open_model_entry(ws: &Workspace, doc_id: &str) -> Result<Arc<DocEntry>, OpError> {
    let entry = ws.get(doc_id)?;
    if entry.session().document().model.is_none() {
        return Err(OpError::invalid_params(format!(
            "document '{doc_id}' has no semantic model"
        )));
    }
    Ok(entry)
}

fn read_annotation<'a>(model: &'a Model, name: &str) -> Option<&'a str> {
    model
        .annotations
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}

// ---------------------------------------------------------------------------
// ai.prep.get / ai.prep.set

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiPrepSpec {
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub allowed_tables: Vec<String>,
    #[serde(default)]
    pub excluded_tables: Vec<String>,
}

fn load_ai_prep(model: &Model) -> AiPrepSpec {
    read_annotation(model, AI_PREP_ANNOTATION)
        .and_then(|raw| serde_json::from_str::<AiPrepSpec>(raw).ok())
        .unwrap_or_default()
}

fn visible_table_names(model: &Model) -> Vec<String> {
    model.tables.iter().map(|t| t.name.clone()).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiPrepGetParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiPrepOut {
    pub doc_id: String,
    pub instructions: String,
    pub allowed_tables: Vec<String>,
    pub excluded_tables: Vec<String>,
    pub available_tables: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

/// `ai.prep.get`.
#[derive(Debug)]
pub struct AiPrepGet;

impl Command for AiPrepGet {
    type Params = AiPrepGetParams;
    type Output = AiPrepOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "ai.prep.get",
            title: "Get AI preparation settings",
            summary: "Reads AI preparation instructions and table scope from the model.",
            category: Category::Inspect,
            examples: &[("Get AI prep", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let doc = entry.session().document();
        let model = doc
            .model
            .as_ref()
            .ok_or_else(|| OpError::invalid_params("document has no semantic model"))?;
        let spec = load_ai_prep(model);
        Ok(AiPrepOut {
            doc_id: p.doc_id,
            instructions: spec.instructions,
            allowed_tables: spec.allowed_tables,
            excluded_tables: spec.excluded_tables,
            available_tables: visible_table_names(model),
            revision: None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiPrepSetParams {
    pub doc_id: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub allowed_tables: Vec<String>,
    #[serde(default)]
    pub excluded_tables: Vec<String>,
}

/// `ai.prep.set`.
#[derive(Debug)]
pub struct AiPrepSet;

impl Command for AiPrepSet {
    type Params = AiPrepSetParams;
    type Output = AiPrepOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "ai.prep.set",
            title: "Update AI preparation settings",
            summary: "Saves AI instructions and table allow/exclude filters to the model as a reversible edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set AI instructions",
                r#"{"docId": "d1", "instructions": "Focus on net revenue and store margin.", "allowedTables": ["Sales", "Stores"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let spec = AiPrepSpec {
            instructions: p.instructions.trim().to_owned(),
            allowed_tables: p.allowed_tables,
            excluded_tables: p.excluded_tables,
        };
        let is_empty = spec.instructions.is_empty()
            && spec.allowed_tables.is_empty()
            && spec.excluded_tables.is_empty();
        let value = if is_empty {
            None
        } else {
            Some(
                serde_json::to_string(&spec)
                    .map_err(|e| OpError::internal(format!("serialize ai prep: {e}")))?,
            )
        };
        let result = entry
            .session()
            .execute_document_command(SetModelAnnotation {
                name: AI_PREP_ANNOTATION.to_owned(),
                value,
                label: "Update AI model preparation".to_owned(),
            })
            .await?;
        let available_tables = entry
            .session()
            .document()
            .model
            .as_ref()
            .map(visible_table_names)
            .unwrap_or_default();
        Ok(AiPrepOut {
            doc_id: p.doc_id,
            instructions: spec.instructions,
            allowed_tables: spec.allowed_tables,
            excluded_tables: spec.excluded_tables,
            available_tables,
            revision: Some(result.revision),
        })
    }
}

// ---------------------------------------------------------------------------
// ai.verifiedAnswers.*

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedAnswer {
    pub id: String,
    pub phrases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
}

fn load_verified_answers(model: &Model) -> Vec<VerifiedAnswer> {
    read_annotation(model, VERIFIED_ANSWERS_ANNOTATION)
        .and_then(|raw| serde_json::from_str::<Vec<VerifiedAnswer>>(raw).ok())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifiedAnswersListParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedAnswersOut {
    pub doc_id: String,
    pub answers: Vec<VerifiedAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

/// `ai.verifiedAnswers.list`.
#[derive(Debug)]
pub struct AiVerifiedAnswersList;

impl Command for AiVerifiedAnswersList {
    type Params = VerifiedAnswersListParams;
    type Output = VerifiedAnswersOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "ai.verifiedAnswers.list",
            title: "List verified answers",
            summary: "Lists verified Q&A/AI answers stored on the model.",
            category: Category::Inspect,
            examples: &[("List verified answers", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let doc = entry.session().document();
        let model = doc
            .model
            .as_ref()
            .ok_or_else(|| OpError::invalid_params("document has no semantic model"))?;
        Ok(VerifiedAnswersOut {
            doc_id: p.doc_id,
            answers: load_verified_answers(model),
            revision: None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifiedAnswersUpsertParams {
    pub doc_id: String,
    pub answer: VerifiedAnswer,
}

/// `ai.verifiedAnswers.upsert`.
#[derive(Debug)]
pub struct AiVerifiedAnswersUpsert;

impl Command for AiVerifiedAnswersUpsert {
    type Params = VerifiedAnswersUpsertParams;
    type Output = VerifiedAnswersOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "ai.verifiedAnswers.upsert",
            title: "Save verified answer",
            summary: "Creates or updates a verified answer on the model as a reversible edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add a verified answer",
                r#"{"docId": "d1", "answer": {"id": "va-1", "phrases": ["total sales", "revenue"], "table": "Sales", "measure": "Total Sales"}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let id = p.answer.id.trim().to_owned();
        if id.is_empty() {
            return Err(OpError::invalid_params(
                "verified answer 'id' must not be empty",
            ));
        }
        let mut item = p.answer;
        let phrases: Vec<String> = item
            .phrases
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        if phrases.is_empty() {
            return Err(OpError::invalid_params(
                "verified answer must include at least one non-empty phrase",
            ));
        }
        item.id = id.clone();
        item.phrases = phrases;

        let mut answers = entry
            .session()
            .document()
            .model
            .as_ref()
            .map(load_verified_answers)
            .unwrap_or_default();
        if let Some(pos) = answers.iter().position(|a| a.id == id) {
            answers[pos] = item;
        } else {
            answers.push(item);
        }

        let json = serde_json::to_string(&answers)
            .map_err(|e| OpError::internal(format!("serialize verified answers: {e}")))?;
        let result = entry
            .session()
            .execute_document_command(SetModelAnnotation {
                name: VERIFIED_ANSWERS_ANNOTATION.to_owned(),
                value: Some(json),
                label: "Save verified answer".to_owned(),
            })
            .await?;

        Ok(VerifiedAnswersOut {
            doc_id: p.doc_id,
            answers,
            revision: Some(result.revision),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifiedAnswersRemoveParams {
    pub doc_id: String,
    pub id: String,
}

/// `ai.verifiedAnswers.remove`.
#[derive(Debug)]
pub struct AiVerifiedAnswersRemove;

impl Command for AiVerifiedAnswersRemove {
    type Params = VerifiedAnswersRemoveParams;
    type Output = VerifiedAnswersOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "ai.verifiedAnswers.remove",
            title: "Remove verified answer",
            summary: "Removes a verified answer from the model as a reversible edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Remove a verified answer",
                r#"{"docId": "d1", "id": "va-1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let mut answers = entry
            .session()
            .document()
            .model
            .as_ref()
            .map(load_verified_answers)
            .unwrap_or_default();
        let before = answers.len();
        answers.retain(|a| a.id != p.id);
        if answers.len() == before {
            return Err(OpError::not_found(format!(
                "verified answer '{}' not found",
                p.id
            )));
        }
        let value = if answers.is_empty() {
            None
        } else {
            Some(
                serde_json::to_string(&answers)
                    .map_err(|e| OpError::internal(format!("serialize verified answers: {e}")))?,
            )
        };
        let result = entry
            .session()
            .execute_document_command(SetModelAnnotation {
                name: VERIFIED_ANSWERS_ANNOTATION.to_owned(),
                value,
                label: "Remove verified answer".to_owned(),
            })
            .await?;

        Ok(VerifiedAnswersOut {
            doc_id: p.doc_id,
            answers,
            revision: Some(result.revision),
        })
    }
}
