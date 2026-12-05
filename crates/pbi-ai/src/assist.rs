//! Phase 7 AI Assistant command (`ai.assist`).
//!
//! Reads `DashCraft_AiPrep` and `DashCraft_VerifiedAnswers` model annotations
//! (managed by `pbi-ops` `ai.prep.*` and `ai.verifiedAnswers.*`) and produces
//! deterministic offline analysis, visual suggestions, and DAX measure drafts
//! without mutating the model or requiring network access.

use std::sync::Arc;

use pbi_model::Model;
use pbi_ops::{Category, Command, CommandMeta, Ctx, DocEntry, OpError, Workspace};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::SINCE;

const AI_PREP_ANNOTATION: &str = "DashCraft_AiPrep";
const VERIFIED_ANSWERS_ANNOTATION: &str = "DashCraft_VerifiedAnswers";

const ASSIST_BASE: CommandMeta = CommandMeta {
    id: "",
    title: "",
    summary: "",
    category: Category::Ai,
    mutates_document: false,
    long_running: false,
    agent_safe: true,
    writes_files: false,
    invokes_other_commands: false,
    since: SINCE,
    examples: &[],
};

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AiAssistMode {
    #[default]
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AiAssistParams {
    pub doc_id: String,
    pub prompt: String,
    #[serde(default)]
    pub mode: AiAssistMode,
    #[serde(default)]
    pub page_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiSuggestedField {
    pub role: String,
    pub table: String,
    pub field: String,
    pub is_measure: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiSuggestedVisual {
    pub visual_type: String,
    pub title: String,
    pub fields: Vec<AiSuggestedField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiSuggestedMeasure {
    pub table: String,
    pub name: String,
    pub expression: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiAssistOut {
    pub doc_id: String,
    pub mode: AiAssistMode,
    pub answer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_verified_answer: Option<VerifiedAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_visual: Option<AiSuggestedVisual>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_measure: Option<AiSuggestedMeasure>,
    pub used_tables: Vec<String>,
}

/// `ai.assist`.
#[derive(Debug)]
pub struct AiAssist;

impl Command for AiAssist {
    type Params = AiAssistParams;
    type Output = AiAssistOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "ai.assist",
            title: "AI assistant",
            summary: "Answers model questions and proposes visuals or DAX measures using local model metadata, AI prep scope, and verified answers (no network).",
            examples: &[(
                "Ask for a visual",
                r#"{"docId": "d1", "prompt": "Show total sales by category"}"#,
            )],
            ..ASSIST_BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let prompt = p.prompt.trim();
        if prompt.is_empty() {
            return Err(OpError::invalid_params("prompt must not be empty"));
        }
        let entry = open_model_entry(ws, &p.doc_id)?;
        let doc = entry.session().document();
        let model = doc
            .model
            .as_ref()
            .ok_or_else(|| OpError::invalid_params("document has no semantic model"))?;

        let prep = load_ai_prep(model);
        let verified = load_verified_answers(model);
        let q_lower = prompt.to_lowercase();

        let matched_verified_answer = verified.into_iter().find(|va| {
            va.phrases.iter().any(|phrase| {
                let pl = phrase.to_lowercase();
                !pl.is_empty() && (q_lower.contains(&pl) || pl.contains(&q_lower))
            })
        });

        let scoped_tables: Vec<_> = model
            .tables
            .iter()
            .filter(|t| !t.is_hidden)
            .filter(|t| {
                if !prep.allowed_tables.is_empty()
                    && !prep
                        .allowed_tables
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(&t.name))
                {
                    return false;
                }
                !prep
                    .excluded_tables
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(&t.name))
            })
            .collect();

        let used_tables: Vec<String> = scoped_tables.iter().map(|t| t.name.clone()).collect();

        let mut best_measure: Option<(&str, &str)> = None;
        let mut best_column: Option<(&str, &str)> = None;
        let mut first_measure: Option<(&str, &str)> = None;
        let mut first_dim_col: Option<(&str, &str)> = None;

        for t in &scoped_tables {
            for m in &t.measures {
                if first_measure.is_none() {
                    first_measure = Some((&t.name, &m.name));
                }
                if q_lower.contains(&m.name.to_lowercase()) {
                    best_measure = Some((&t.name, &m.name));
                }
            }
            for c in &t.columns {
                if c.is_hidden {
                    continue;
                }
                if first_dim_col.is_none() {
                    first_dim_col = Some((&t.name, &c.name));
                }
                if q_lower.contains(&c.name.to_lowercase()) {
                    best_column = Some((&t.name, &c.name));
                }
            }
        }

        let chosen_measure = best_measure.or(first_measure);
        let chosen_col = best_column.or(first_dim_col);

        let wants_summary = q_lower.contains("summar")
            || q_lower.contains("overview")
            || q_lower.contains("model")
            || q_lower.contains("describe");
        let wants_measure = q_lower.contains("measure")
            || q_lower.contains("calculate")
            || q_lower.contains("dax")
            || q_lower.contains("formula");

        let visual_type = if q_lower.contains("trend")
            || q_lower.contains("over time")
            || q_lower.contains("month")
            || q_lower.contains("year")
            || q_lower.contains("date")
        {
            "lineChart"
        } else if q_lower.contains("table")
            || q_lower.contains("list")
            || q_lower.contains("detail")
        {
            "tableEx"
        } else if q_lower.contains("kpi") || q_lower.contains("card") || chosen_col.is_none() {
            "card"
        } else if q_lower.contains("pie") || q_lower.contains("share") {
            "pieChart"
        } else {
            "clusteredBarChart"
        };

        let suggested_visual = if let Some((mt, mn)) = chosen_measure {
            let mut fields = Vec::new();
            let (cat_role, val_role) = match visual_type {
                "tableEx" | "card" => ("Values", "Values"),
                _ => ("Category", "Y"),
            };
            if visual_type != "card"
                && let Some((ct, cn)) = chosen_col
            {
                fields.push(AiSuggestedField {
                    role: cat_role.to_owned(),
                    table: ct.to_owned(),
                    field: cn.to_owned(),
                    is_measure: false,
                });
            }
            fields.push(AiSuggestedField {
                role: val_role.to_owned(),
                table: mt.to_owned(),
                field: mn.to_owned(),
                is_measure: true,
            });
            let title = if let Some((_, cn)) = chosen_col.filter(|_| visual_type != "card") {
                format!("{mn} by {cn}")
            } else {
                mn.to_owned()
            };
            Some(AiSuggestedVisual {
                visual_type: visual_type.to_owned(),
                title,
                fields,
            })
        } else {
            None
        };

        let suggested_measure = if wants_measure {
            chosen_measure.map(|(t, m)| AiSuggestedMeasure {
                table: t.to_owned(),
                name: format!("{m} YoY"),
                expression: format!("VAR _cur = [{m}]\nRETURN _cur"),
            })
        } else {
            None
        };

        let mut lines = Vec::new();
        if let Some(va) = &matched_verified_answer {
            lines.push(format!("**Verified answer matched** (`{}`):", va.id));
            if let Some(ans) = &va.answer {
                lines.push(ans.clone());
            } else if let (Some(t), Some(m)) = (&va.table, &va.measure) {
                lines.push(format!("Uses measure `{t}[{m}]`."));
            }
        } else if wants_summary {
            let measure_count: usize = scoped_tables.iter().map(|t| t.measures.len()).sum();
            lines.push(format!(
                "**Model summary** ({} scoped table(s), {} measure(s), {} relationship(s)):",
                scoped_tables.len(),
                measure_count,
                model.relationships.len()
            ));
            if !prep.instructions.is_empty() {
                lines.push(format!("- **AI instructions:** {}", prep.instructions));
            }
            for t in scoped_tables.iter().take(6) {
                lines.push(format!(
                    "- **{}**: {} column(s), {} measure(s)",
                    t.name,
                    t.columns.len(),
                    t.measures.len()
                ));
            }
        } else if let Some(vis) = &suggested_visual {
            lines.push(format!(
                "Suggested **{}** (`{}`) using {} field(s) from the model.",
                vis.title,
                vis.visual_type,
                vis.fields.len()
            ));
        } else {
            lines.push(
                "No matching measures or columns were found in the scoped tables.".to_owned(),
            );
        }

        Ok(AiAssistOut {
            doc_id: p.doc_id,
            mode: p.mode,
            answer: lines.join("\n\n"),
            matched_verified_answer,
            suggested_visual,
            suggested_measure,
            used_tables,
        })
    }
}
