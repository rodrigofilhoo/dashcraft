//! Governance, sensitivity labels, change detection, and composite-model conversion commands.
//!
//! - `model.sensitivity.get`, `model.sensitivity.set`
//! - `model.changeDetection.get`, `model.changeDetection.set`
//! - `model.enableLocalModeling`

use std::sync::Arc;

use pbi_model::Model;
use pbi_model::command::{EnableLocalModeling, SetModelAnnotation};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::BASE;
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::workspace::{DocEntry, Workspace};

const SENSITIVITY_ANNOTATION: &str = "dashcraft:sensitivityLabel";
const CHANGE_DETECTION_ANNOTATION: &str = "dashcraft:changeDetection";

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
// model.sensitivity.get / model.sensitivity.set
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SensitivitySpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

fn load_sensitivity(model: &Model) -> SensitivitySpec {
    read_annotation(model, SENSITIVITY_ANNOTATION)
        .and_then(|raw| serde_json::from_str::<SensitivitySpec>(raw).ok())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSensitivityGetParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelSensitivityOut {
    pub doc_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

#[derive(Debug)]
pub struct ModelSensitivityGet;

impl Command for ModelSensitivityGet {
    type Params = ModelSensitivityGetParams;
    type Output = ModelSensitivityOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.sensitivity.get",
            title: "Get sensitivity label",
            summary: "Reads the Microsoft Purview sensitivity label metadata from the model.",
            category: Category::Inspect,
            examples: &[("Read sensitivity label", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let doc = entry.session().document();
        let model = doc
            .model
            .as_ref()
            .ok_or_else(|| OpError::invalid_params("no semantic model"))?;
        let spec = load_sensitivity(model);
        Ok(ModelSensitivityOut {
            doc_id: p.doc_id,
            label_id: spec.label_id,
            label_name: spec.label_name,
            description: spec.description,
            revision: None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSensitivitySetParams {
    pub doc_id: String,
    #[serde(default)]
    pub label_id: Option<String>,
    #[serde(default)]
    pub label_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug)]
pub struct ModelSensitivitySet;

impl Command for ModelSensitivitySet {
    type Params = ModelSensitivitySetParams;
    type Output = ModelSensitivityOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.sensitivity.set",
            title: "Set sensitivity label",
            summary: "Assigns or clears the sensitivity label on the model as a reversible edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set Confidential label",
                r#"{"docId": "d1", "labelId": "confidential", "labelName": "Confidential"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let spec = SensitivitySpec {
            label_id: p.label_id.filter(|s| !s.trim().is_empty()),
            label_name: p.label_name.filter(|s| !s.trim().is_empty()),
            description: p.description.filter(|s| !s.trim().is_empty()),
        };
        let value = if spec.label_id.is_none() && spec.label_name.is_none() {
            None
        } else {
            Some(
                serde_json::to_string(&spec)
                    .map_err(|e| OpError::internal(format!("serialize sensitivity: {e}")))?,
            )
        };
        let res = entry
            .session()
            .execute_document_command(SetModelAnnotation {
                name: SENSITIVITY_ANNOTATION.to_owned(),
                value,
                label: "Set sensitivity label".to_owned(),
            })
            .await?;

        Ok(ModelSensitivityOut {
            doc_id: p.doc_id,
            label_id: spec.label_id,
            label_name: spec.label_name,
            description: spec.description,
            revision: Some(res.revision),
        })
    }
}

// ---------------------------------------------------------------------------
// model.changeDetection.get / model.changeDetection.set
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChangeDetectionSpec {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_interval_seconds: Option<u64>,
}

fn load_change_detection(model: &Model) -> ChangeDetectionSpec {
    read_annotation(model, CHANGE_DETECTION_ANNOTATION)
        .and_then(|raw| serde_json::from_str::<ChangeDetectionSpec>(raw).ok())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChangeDetectionGetParams {
    pub doc_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelChangeDetectionOut {
    pub doc_id: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_interval_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

#[derive(Debug)]
pub struct ModelChangeDetectionGet;

impl Command for ModelChangeDetectionGet {
    type Params = ModelChangeDetectionGetParams;
    type Output = ModelChangeDetectionOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.changeDetection.get",
            title: "Get change detection",
            summary: "Reads automatic page refresh change-detection settings from the model.",
            category: Category::Inspect,
            examples: &[("Read change detection", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let doc = entry.session().document();
        let model = doc
            .model
            .as_ref()
            .ok_or_else(|| OpError::invalid_params("no semantic model"))?;
        let spec = load_change_detection(model);
        Ok(ModelChangeDetectionOut {
            doc_id: p.doc_id,
            enabled: spec.enabled,
            measure: spec.measure,
            refresh_interval_seconds: spec.refresh_interval_seconds,
            revision: None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChangeDetectionSetParams {
    pub doc_id: String,
    pub enabled: bool,
    #[serde(default)]
    pub measure: Option<String>,
    #[serde(default)]
    pub refresh_interval_seconds: Option<u64>,
}

#[derive(Debug)]
pub struct ModelChangeDetectionSet;

impl Command for ModelChangeDetectionSet {
    type Params = ModelChangeDetectionSetParams;
    type Output = ModelChangeDetectionOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.changeDetection.set",
            title: "Set change detection",
            summary: "Configures automatic change detection (DirectQuery/composite) as a reversible edit.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Enable change detection",
                r#"{"docId": "d1", "enabled": true, "refreshIntervalSeconds": 60}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = open_model_entry(ws, &p.doc_id)?;
        let spec = ChangeDetectionSpec {
            enabled: p.enabled,
            measure: p.measure.filter(|s| !s.trim().is_empty()),
            refresh_interval_seconds: p.refresh_interval_seconds,
        };
        let value = if !spec.enabled && spec.measure.is_none() {
            None
        } else {
            Some(
                serde_json::to_string(&spec)
                    .map_err(|e| OpError::internal(format!("serialize changeDetection: {e}")))?,
            )
        };
        let res = entry
            .session()
            .execute_document_command(SetModelAnnotation {
                name: CHANGE_DETECTION_ANNOTATION.to_owned(),
                value,
                label: "Configure change detection".to_owned(),
            })
            .await?;

        Ok(ModelChangeDetectionOut {
            doc_id: p.doc_id,
            enabled: spec.enabled,
            measure: spec.measure,
            refresh_interval_seconds: spec.refresh_interval_seconds,
            revision: Some(res.revision),
        })
    }
}

// ---------------------------------------------------------------------------
// model.enableLocalModeling ("Make changes to this model")
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelEnableLocalModelingParams {
    pub doc_id: String,
    #[serde(default)]
    pub model_name: Option<String>,
    #[serde(default)]
    pub dataset_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelEnableLocalModelingOut {
    pub doc_id: String,
    pub has_local_model: bool,
    pub converted_reports: usize,
    pub revision: u64,
}

#[derive(Debug)]
pub struct ModelEnableLocalModeling;

impl Command for ModelEnableLocalModeling {
    type Params = ModelEnableLocalModelingParams;
    type Output = ModelEnableLocalModelingOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.enableLocalModeling",
            title: "Make changes to this model",
            summary: "Converts a live-connected (byConnection) report into a local editable composite model.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[("Enable local modeling", r#"{"docId": "d1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = ws.get(&p.doc_id)?;
        let before_by_conn = entry
            .session()
            .document()
            .reports
            .iter()
            .filter(|r| {
                matches!(
                    r.dataset_reference,
                    pbi_model::DatasetReference::ByConnection { .. }
                )
            })
            .count();

        let model_name = p
            .model_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "SemanticModel".to_owned());
        let dataset_path = p
            .dataset_path
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "SemanticModel".to_owned());

        let res = entry
            .session()
            .execute_document_command(EnableLocalModeling {
                model_name,
                dataset_path,
            })
            .await?;

        Ok(ModelEnableLocalModelingOut {
            doc_id: p.doc_id,
            has_local_model: entry.session().document().model.is_some(),
            converted_reports: before_by_conn,
            revision: res.revision,
        })
    }
}
