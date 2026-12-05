//! Visual and page formatting, conditional formatting (`fx`), visual
//! arrangement (z-order, align, distribute, group/ungroup/merge),
//! interactions, mobile layout, bookmarks, and slicer sync commands.

use pbi_model::{
    AlignDirection, AlignVisuals, CreateBookmark, DeleteBookmark, DistributeAxis,
    DistributeVisuals, GroupBookmarks, GroupVisuals, InteractionKind, MergeVisualGroups, ObjectId,
    Page, PropValue, RenameBookmark, ReorderVisualZ, SetPageExtraProp, SetPageFormat,
    SetVisualExtraProp, SetVisualFormat, SetVisualInteractions, UngroupVisuals, UpdateBookmark,
    ZOrderMode,
};
use pbi_render::format_catalog::{
    FormatCardDef, general_format_cards, page_format_cards, visual_format_cards,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::edit::DocumentEditOut;
use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::resolve;
use crate::workspace::Workspace;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn resolve_page_target(
    session: &pbi_session::Session,
    report: Option<&str>,
    page: Option<&str>,
    page_id: Option<u64>,
) -> Result<(usize, Page), OpError> {
    let ri = resolve::report_index(session, report)?;
    let rep = resolve::report_at(session, ri)?;
    if let Some(pid) = page_id {
        let found = rep
            .pages
            .iter()
            .find(|p| p.id.get() == pid)
            .cloned()
            .ok_or_else(|| OpError::not_found(format!("no page with id {pid}")))?;
        return Ok((ri, found));
    }
    let pi = resolve::page_index(&rep, page)?;
    let found = rep
        .pages
        .get(pi)
        .cloned()
        .ok_or_else(|| OpError::not_found("no such page"))?;
    Ok((ri, found))
}

fn resolve_visual_id(
    page: &Page,
    visual_name: Option<&str>,
    visual_id: Option<u64>,
) -> Result<ObjectId, OpError> {
    if let Some(vid) = visual_id {
        return page
            .visuals
            .iter()
            .find(|v| v.id.get() == vid)
            .map(|v| v.id)
            .ok_or_else(|| OpError::not_found(format!("no visual with id {vid}")));
    }
    let name = visual_name
        .ok_or_else(|| OpError::invalid_params("visual or visualId must be provided"))?;
    resolve::visual(page, name).map(|v| v.id)
}

fn resolve_visual_ids(
    page: &Page,
    visuals: &[String],
    visual_ids: &[u64],
) -> Result<Vec<ObjectId>, OpError> {
    let mut out = Vec::new();
    for vid in visual_ids {
        let id = page
            .visuals
            .iter()
            .find(|v| v.id.get() == *vid)
            .map(|v| v.id)
            .ok_or_else(|| OpError::not_found(format!("no visual with id {vid}")))?;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    for name in visuals {
        let id = resolve::visual(page, name)?.id;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    if out.is_empty() {
        return Err(OpError::invalid_params("at least one visual is required"));
    }
    Ok(out)
}

fn encode_pbir_scalar(val: &Value, is_color: bool) -> Value {
    if val.is_null() {
        return Value::Null;
    }
    if val.get("expr").is_some() || val.get("solid").is_some() {
        return val.clone();
    }
    if is_color && let Some(s) = val.as_str() {
        return json!({ "solid": { "color": { "expr": { "Literal": { "Value": format!("'{s}'") } } } } });
    }
    if let Some(b) = val.as_bool() {
        return json!({ "expr": { "Literal": { "Value": if b { "true" } else { "false" } } } });
    }
    if let Some(n) = val.as_f64() {
        return json!({ "expr": { "Literal": { "Value": format!("{n}D") } } });
    }
    if let Some(s) = val.as_str() {
        return json!({ "expr": { "Literal": { "Value": format!("'{s}'") } } });
    }
    val.clone()
}

fn card_defs_to_out(cards: &[FormatCardDef]) -> Vec<FormatCardCatalogOut> {
    cards
        .iter()
        .map(|c| FormatCardCatalogOut {
            name: c.name.to_owned(),
            label: c.label.to_owned(),
            properties: c
                .properties
                .iter()
                .map(|p| FormatPropertyCatalogOut {
                    name: p.name.to_owned(),
                    label: p.label.to_owned(),
                    kind: p.raw_kind.to_owned(),
                    supports_fx: p.kind.supports_fx(),
                    suppress_format_painter: p.suppress_format_painter,
                })
                .collect(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// report.visual.format.catalog
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportVisualFormatCatalog;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualFormatCatalogParams {
    /// Visual type id (e.g. `"clusteredBarChart"`, `"tableEx"`).
    pub visual_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FormatPropertyCatalogOut {
    pub name: String,
    pub label: String,
    pub kind: String,
    pub supports_fx: bool,
    pub suppress_format_painter: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FormatCardCatalogOut {
    pub name: String,
    pub label: String,
    pub properties: Vec<FormatPropertyCatalogOut>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualFormatCatalogOut {
    pub visual_type: String,
    pub visual: Vec<FormatCardCatalogOut>,
    pub general: Vec<FormatCardCatalogOut>,
    pub page: Vec<FormatCardCatalogOut>,
}

impl Command for ReportVisualFormatCatalog {
    type Params = VisualFormatCatalogParams;
    type Output = VisualFormatCatalogOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.format.catalog",
            title: "Visual Format Catalog",
            summary: "Returns the typed formatting cards and properties (Visual, General, and Page) for a visual type.",
            category: Category::Inspect,
            mutates_document: false,
            examples: &[(
                "Get format catalog for clusteredBarChart",
                r#"{"visualType": "clusteredBarChart"}"#,
            )],
            ..BASE
        }
    }

    async fn run(
        _ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        Ok(VisualFormatCatalogOut {
            visual: card_defs_to_out(visual_format_cards(&params.visual_type)),
            general: card_defs_to_out(general_format_cards()),
            page: card_defs_to_out(page_format_cards()),
            visual_type: params.visual_type,
        })
    }
}

// ---------------------------------------------------------------------------
// report.visual.format.set & reset
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportVisualFormatSet;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualFormatSetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    /// True for `containerObjects` (General tab), false for `objects` (Visual tab).
    #[serde(default)]
    pub container: bool,
    pub card: String,
    pub property: String,
    #[serde(default)]
    pub selector_metadata: Option<String>,
    /// New property value (scalar, PBIR expr, or null to reset).
    #[serde(default)]
    pub value: Option<Value>,
    /// Hint that string values should be wrapped as PBIR solid colors.
    #[serde(default)]
    pub is_color: bool,
}

impl Command for ReportVisualFormatSet {
    type Params = VisualFormatSetParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.format.set",
            title: "Set Visual Format Property",
            summary: "Sets or resets a formatting property on a visual's objects or containerObjects.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set title color",
                r##"{"docId": "d1", "visual": "v1", "container": true, "card": "title", "property": "fontColor", "value": "#112233", "isColor": true}"##,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let encoded = params
            .value
            .as_ref()
            .filter(|v| !v.is_null())
            .map(|v| encode_pbir_scalar(v, params.is_color));
        let cmd = SetVisualFormat {
            visual: vid,
            container: params.container,
            card: params.card,
            property: params.property,
            selector_metadata: params.selector_metadata,
            value: encoded,
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportVisualFormatReset;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualFormatResetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    #[serde(default)]
    pub container: bool,
    pub card: String,
    pub property: String,
    #[serde(default)]
    pub selector_metadata: Option<String>,
}

impl Command for ReportVisualFormatReset {
    type Params = VisualFormatResetParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.format.reset",
            title: "Reset Visual Format Property",
            summary: "Resets a formatting property on a visual back to its theme default.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Reset title fontColor",
                r#"{"docId": "d1", "visual": "v1", "container": true, "card": "title", "property": "fontColor"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let cmd = SetVisualFormat {
            visual: vid,
            container: params.container,
            card: params.card,
            property: params.property,
            selector_metadata: params.selector_metadata,
            value: None,
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.visual.format.setConditional / clearConditional
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ConditionalModeParam {
    Gradient,
    Rules,
    FieldValue,
    DataBars,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GradientStopParam {
    pub color: String,
    #[serde(default)]
    pub value: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConditionalRuleCaseParam {
    pub operator: String,
    pub value: Value,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualFormatSetConditionalParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    #[serde(default)]
    pub container: bool,
    pub card: String,
    pub property: String,
    #[serde(default)]
    pub selector_metadata: Option<String>,
    pub mode: ConditionalModeParam,
    /// Table name for field/measure reference.
    #[serde(default)]
    pub table: Option<String>,
    /// Field or measure name.
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub is_measure: bool,
    // Gradient fields
    #[serde(default)]
    pub min: Option<GradientStopParam>,
    #[serde(default)]
    pub mid: Option<GradientStopParam>,
    #[serde(default)]
    pub max: Option<GradientStopParam>,
    #[serde(default)]
    pub null_strategy: Option<String>,
    #[serde(default)]
    pub null_color: Option<String>,
    // Rules fields
    #[serde(default)]
    pub cases: Vec<ConditionalRuleCaseParam>,
    #[serde(default)]
    pub default_value: Option<String>,
    // DataBars fields
    #[serde(default)]
    pub positive_color: Option<String>,
    #[serde(default)]
    pub negative_color: Option<String>,
    #[serde(default)]
    pub axis_color: Option<String>,
    #[serde(default)]
    pub reverse_direction: bool,
    #[serde(default)]
    pub hide_text: bool,
    #[serde(default)]
    pub min_value: Option<f64>,
    #[serde(default)]
    pub max_value: Option<f64>,
}

fn build_field_expr(table: &str, field: &str, is_measure: bool) -> Value {
    let source = json!({ "Expression": { "SourceRef": { "Entity": table } }, "Property": field });
    if is_measure {
        json!({ "Measure": source })
    } else {
        json!({ "Column": source })
    }
}

fn build_stop(stop: &GradientStopParam) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert(
        "color".to_owned(),
        json!({ "Literal": { "Value": format!("'{}'", stop.color) } }),
    );
    if let Some(v) = stop.value {
        obj.insert(
            "value".to_owned(),
            json!({ "Literal": { "Value": format!("{v}D") } }),
        );
    }
    Value::Object(obj)
}

fn op_to_kind(op: &str) -> u8 {
    match op {
        "=" | "eq" => 0,
        ">" | "gt" => 1,
        ">=" | "ge" => 2,
        "<" | "lt" => 3,
        "<=" | "le" => 4,
        _ => 0,
    }
}

#[derive(Debug)]
pub struct ReportVisualFormatSetConditional;

impl Command for ReportVisualFormatSetConditional {
    type Params = VisualFormatSetConditionalParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.format.setConditional",
            title: "Set Conditional Formatting",
            summary: "Applies Gradient, Rules, Field Value, or Data Bars conditional formatting (`fx`) to a visual property.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Apply gradient conditional formatting",
                r##"{"docId": "d1", "visual": "v1", "card": "values", "property": "backColor", "selectorMetadata": "Sum(Sales.Amount)", "mode": "gradient", "table": "Sales", "field": "Amount", "min": {"color": "#F8696B"}, "max": {"color": "#63BE7B"}}"##,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;

        let pbir_value =
            match params.mode {
                ConditionalModeParam::Gradient => {
                    let table = params
                        .table
                        .as_deref()
                        .ok_or_else(|| OpError::invalid_params("table is required for gradient"))?;
                    let field = params
                        .field
                        .as_deref()
                        .ok_or_else(|| OpError::invalid_params("field is required for gradient"))?;
                    let min_s = params.min.as_ref().ok_or_else(|| {
                        OpError::invalid_params("min stop is required for gradient")
                    })?;
                    let max_s = params.max.as_ref().ok_or_else(|| {
                        OpError::invalid_params("max stop is required for gradient")
                    })?;
                    let mut rule_body = serde_json::Map::new();
                    rule_body.insert("min".to_owned(), build_stop(min_s));
                    if let Some(mid_s) = &params.mid {
                        rule_body.insert("mid".to_owned(), build_stop(mid_s));
                    }
                    rule_body.insert("max".to_owned(), build_stop(max_s));
                    if let Some(ns) = &params.null_strategy {
                        let mut ncs = serde_json::Map::new();
                        ncs.insert("strategy".to_owned(), json!(ns));
                        if let Some(nc) = &params.null_color {
                            ncs.insert("color".to_owned(), json!(nc));
                        }
                        rule_body.insert("nullColoringStrategy".to_owned(), Value::Object(ncs));
                    }
                    let grad_key = if params.mid.is_some() {
                        "linearGradient3"
                    } else {
                        "linearGradient2"
                    };
                    let fill_rule = json!({
                        "FillRule": {
                            "Input": build_field_expr(table, field, params.is_measure),
                            "FillRule": {
                                grad_key: Value::Object(rule_body)
                            }
                        }
                    });
                    json!({ "solid": { "color": { "expr": fill_rule } } })
                }
                ConditionalModeParam::Rules => {
                    let table = params
                        .table
                        .as_deref()
                        .ok_or_else(|| OpError::invalid_params("table is required for rules"))?;
                    let field = params
                        .field
                        .as_deref()
                        .ok_or_else(|| OpError::invalid_params("field is required for rules"))?;
                    let left = build_field_expr(table, field, params.is_measure);
                    let cases: Vec<Value> = params
                        .cases
                        .iter()
                        .map(|c| {
                            let right = if let Some(n) = c.value.as_f64() {
                                json!({ "Literal": { "Value": format!("{n}D") } })
                            } else if let Some(s) = c.value.as_str() {
                                json!({ "Literal": { "Value": format!("'{s}'") } })
                            } else {
                                json!({ "Literal": { "Value": "null" } })
                            };
                            let val_str = c
                                .color
                                .as_deref()
                                .or(c.icon.as_deref())
                                .unwrap_or("#000000");
                            json!({
                                "Condition": {
                                    "Comparison": {
                                        "ComparisonKind": op_to_kind(&c.operator),
                                        "Left": left,
                                        "Right": right
                                    }
                                },
                                "Value": { "Literal": { "Value": format!("'{val_str}'") } }
                            })
                        })
                        .collect();
                    let mut cond_obj = serde_json::Map::new();
                    cond_obj.insert("Cases".to_owned(), Value::Array(cases));
                    if let Some(def) = &params.default_value {
                        cond_obj.insert(
                            "DefaultValue".to_owned(),
                            json!({ "Literal": { "Value": format!("'{def}'") } }),
                        );
                    }
                    let expr = json!({ "Conditional": Value::Object(cond_obj) });
                    if params.property == "icon" {
                        json!({ "value": { "expr": expr } })
                    } else {
                        json!({ "solid": { "color": { "expr": expr } } })
                    }
                }
                ConditionalModeParam::FieldValue => {
                    let table = params.table.as_deref().ok_or_else(|| {
                        OpError::invalid_params("table is required for fieldValue")
                    })?;
                    let field = params.field.as_deref().ok_or_else(|| {
                        OpError::invalid_params("field is required for fieldValue")
                    })?;
                    let expr = build_field_expr(table, field, params.is_measure);
                    if params.property == "icon" {
                        json!({ "value": { "expr": expr } })
                    } else {
                        json!({ "solid": { "color": { "expr": expr } } })
                    }
                }
                ConditionalModeParam::DataBars => {
                    let mut bars = serde_json::Map::new();
                    bars.insert(
                        "positiveColor".to_owned(),
                        encode_pbir_scalar(
                            &json!(params.positive_color.as_deref().unwrap_or("#63BE7B")),
                            true,
                        ),
                    );
                    bars.insert(
                        "negativeColor".to_owned(),
                        encode_pbir_scalar(
                            &json!(params.negative_color.as_deref().unwrap_or("#F8696B")),
                            true,
                        ),
                    );
                    bars.insert(
                        "axisColor".to_owned(),
                        encode_pbir_scalar(
                            &json!(params.axis_color.as_deref().unwrap_or("#605E5C")),
                            true,
                        ),
                    );
                    bars.insert(
                        "reverseDirection".to_owned(),
                        json!(params.reverse_direction),
                    );
                    bars.insert("hideText".to_owned(), json!(params.hide_text));
                    if let Some(min_v) = params.min_value {
                        bars.insert("minValue".to_owned(), json!(min_v));
                    }
                    if let Some(max_v) = params.max_value {
                        bars.insert("maxValue".to_owned(), json!(max_v));
                    }
                    Value::Object(bars)
                }
            };

        let cmd = SetVisualFormat {
            visual: vid,
            container: params.container,
            card: params.card,
            property: params.property,
            selector_metadata: params.selector_metadata,
            value: Some(pbir_value),
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportVisualFormatClearConditional;

impl Command for ReportVisualFormatClearConditional {
    type Params = VisualFormatResetParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.format.clearConditional",
            title: "Clear Conditional Formatting",
            summary: "Removes conditional formatting (`fx`) from a visual property.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Clear conditional formatting",
                r#"{"docId": "d1", "visual": "v1", "card": "values", "property": "backColor"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        ReportVisualFormatReset::run(ws, params, ctx).await
    }
}

// ---------------------------------------------------------------------------
// report.page.format.set
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportPageFormatSet;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFormatSetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    pub card: String,
    pub property: String,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub is_color: bool,
}

impl Command for ReportPageFormatSet {
    type Params = PageFormatSetParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.format.set",
            title: "Set Page Format Property",
            summary: "Sets or resets a page formatting property (canvas size, background, wallpaper).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set page background color",
                r##"{"docId": "d1", "card": "background", "property": "color", "value": "#FFFFFF", "isColor": true}"##,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let encoded = params
            .value
            .as_ref()
            .filter(|v| !v.is_null())
            .map(|v| encode_pbir_scalar(v, params.is_color));
        let cmd = SetPageFormat {
            page: page.id,
            card: params.card,
            property: params.property,
            value: encoded,
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// report.interactions.set & report.visual.setDrillFilterOtherVisuals
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum InteractionModeParam {
    Filter,
    Highlight,
    None,
    Default,
}

#[derive(Debug)]
pub struct ReportInteractionsSet;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InteractionsSetParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    pub source_visual: String,
    pub target_visual: String,
    pub mode: InteractionModeParam,
}

impl Command for ReportInteractionsSet {
    type Params = InteractionsSetParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.interactions.set",
            title: "Set Visual Interaction",
            summary: "Sets or clears the cross-filter interaction mode (filter, highlight, none, default) between two visuals.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Disable interaction from slicer to chart",
                r#"{"docId": "d1", "sourceVisual": "s1", "targetVisual": "c1", "mode": "none"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let kind = match params.mode {
            InteractionModeParam::Filter => Some(InteractionKind::DataFilter),
            InteractionModeParam::Highlight => Some(InteractionKind::HighlightFilter),
            InteractionModeParam::None => Some(InteractionKind::NoFilter),
            InteractionModeParam::Default => None,
        };
        let cmd = SetVisualInteractions {
            page: page.id,
            source_visual: params.source_visual,
            target_visual: params.target_visual,
            kind,
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportVisualSetDrillFilterOtherVisuals;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualSetDrillFilterParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    pub enabled: bool,
}

impl Command for ReportVisualSetDrillFilterOtherVisuals {
    type Params = VisualSetDrillFilterParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.setDrillFilterOtherVisuals",
            title: "Set Drill Filters Other Visuals",
            summary: "Toggles whether drilling in a visual filters other visuals on the page.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Enable drill filtering other visuals",
                r#"{"docId": "d1", "visual": "c1", "enabled": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let cmd = SetVisualExtraProp {
            visual: vid,
            key: "drillFilterOtherVisuals".to_owned(),
            value: Some(PropValue::Bool(params.enabled)),
            label_text: "Toggle drill filters other visuals".to_owned(),
        };
        let result = session.execute_document_command(cmd).await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// Z-order, Align, Distribute, Group, Ungroup, Merge
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ZOrderModeParam {
    Forward,
    Front,
    Backward,
    Back,
}

#[derive(Debug)]
pub struct ReportVisualReorderZ;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualReorderZParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visuals: Vec<String>,
    #[serde(default)]
    pub visual_ids: Vec<u64>,
    pub mode: ZOrderModeParam,
}

impl Command for ReportVisualReorderZ {
    type Params = VisualReorderZParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.reorderZ",
            title: "Reorder Visual Layer (Z-Order)",
            summary: "Brings forward, brings to front, sends backward, or sends to back selected visuals.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Bring visual to front",
                r#"{"docId": "d1", "visuals": ["v1"], "mode": "front"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vids = resolve_visual_ids(&page, &params.visuals, &params.visual_ids)?;
        let mode = match params.mode {
            ZOrderModeParam::Forward => ZOrderMode::Forward,
            ZOrderModeParam::Front => ZOrderMode::Front,
            ZOrderModeParam::Backward => ZOrderMode::Backward,
            ZOrderModeParam::Back => ZOrderMode::Back,
        };
        let result = session
            .execute_document_command(ReorderVisualZ {
                page: page.id,
                visuals: vids,
                mode,
            })
            .await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AlignDirectionParam {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

#[derive(Debug)]
pub struct ReportVisualAlign;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualAlignParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visuals: Vec<String>,
    #[serde(default)]
    pub visual_ids: Vec<u64>,
    pub direction: AlignDirectionParam,
}

impl Command for ReportVisualAlign {
    type Params = VisualAlignParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.align",
            title: "Align Visuals",
            summary: "Aligns selected visuals to the page (when 1 visual) or selection bounds (when 2+ visuals).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Align visuals left",
                r#"{"docId": "d1", "visuals": ["v1", "v2"], "direction": "left"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vids = resolve_visual_ids(&page, &params.visuals, &params.visual_ids)?;
        let direction = match params.direction {
            AlignDirectionParam::Left => AlignDirection::Left,
            AlignDirectionParam::Center => AlignDirection::Center,
            AlignDirectionParam::Right => AlignDirection::Right,
            AlignDirectionParam::Top => AlignDirection::Top,
            AlignDirectionParam::Middle => AlignDirection::Middle,
            AlignDirectionParam::Bottom => AlignDirection::Bottom,
        };
        let result = session
            .execute_document_command(AlignVisuals {
                page: page.id,
                visuals: vids,
                direction,
            })
            .await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DistributeAxisParam {
    Horizontal,
    Vertical,
}

#[derive(Debug)]
pub struct ReportVisualDistribute;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualDistributeParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visuals: Vec<String>,
    #[serde(default)]
    pub visual_ids: Vec<u64>,
    pub axis: DistributeAxisParam,
}

impl Command for ReportVisualDistribute {
    type Params = VisualDistributeParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.distribute",
            title: "Distribute Visuals",
            summary: "Evenly distributes 3 or more selected visuals horizontally or vertically.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Distribute horizontally",
                r#"{"docId": "d1", "visuals": ["v1", "v2", "v3"], "axis": "horizontal"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vids = resolve_visual_ids(&page, &params.visuals, &params.visual_ids)?;
        let axis = match params.axis {
            DistributeAxisParam::Horizontal => DistributeAxis::Horizontal,
            DistributeAxisParam::Vertical => DistributeAxis::Vertical,
        };
        let result = session
            .execute_document_command(DistributeVisuals {
                page: page.id,
                visuals: vids,
                axis,
            })
            .await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportVisualGroup;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualGroupParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visuals: Vec<String>,
    #[serde(default)]
    pub visual_ids: Vec<u64>,
    #[serde(default)]
    pub group_name: Option<String>,
}

impl Command for ReportVisualGroup {
    type Params = VisualGroupParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.group",
            title: "Group Visuals",
            summary: "Groups 2 or more visuals into a visual group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Group two visuals",
                r#"{"docId": "d1", "visuals": ["v1", "v2"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vids = resolve_visual_ids(&page, &params.visuals, &params.visual_ids)?;
        let result = session
            .execute_document_command(GroupVisuals {
                page: page.id,
                visuals: vids,
                group_name: params.group_name,
            })
            .await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportVisualUngroup;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualUngroupParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub group_id: Option<u64>,
}

impl Command for ReportVisualUngroup {
    type Params = VisualUngroupParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.ungroup",
            title: "Ungroup Visuals",
            summary: "Dissolves a visual group, returning its direct children to the page.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[("Ungroup a group", r#"{"docId": "d1", "group": "group_1"}"#)],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let gid = resolve_visual_id(&page, params.group.as_deref(), params.group_id)?;
        let result = session
            .execute_document_command(UngroupVisuals {
                page: page.id,
                group: gid,
            })
            .await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportVisualMergeGroups;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualMergeGroupsParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub group_ids: Vec<u64>,
}

impl Command for ReportVisualMergeGroups {
    type Params = VisualMergeGroupsParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.mergeGroups",
            title: "Merge Visual Groups",
            summary: "Merges 2 or more visual groups into the first group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Merge two groups",
                r#"{"docId": "d1", "groups": ["group_1", "group_2"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let gids = resolve_visual_ids(&page, &params.groups, &params.group_ids)?;
        let result = session
            .execute_document_command(MergeVisualGroups {
                page: page.id,
                groups: gids,
            })
            .await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// Mobile layout, Bookmarks, Sync slicers
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportPageSetMobileLayout;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetMobileLayoutParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    /// Mobile layout JSON (`{ visuals: [{ name, x, y, width, height, hidden }] }`), or null to clear.
    #[serde(default)]
    pub layout: Option<Value>,
}

impl Command for ReportPageSetMobileLayout {
    type Params = PageSetMobileLayoutParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.setMobileLayout",
            title: "Set Page Mobile Layout",
            summary: "Saves or clears the 9:16 mobile layout configuration for a report page.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set mobile layout",
                r#"{"docId": "d1", "layout": {"visuals": [{"name": "v1", "x": 0, "y": 0, "width": 324, "height": 200}]}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let val = params.layout.filter(|v| !v.is_null()).map(PropValue::Json);
        let result = session
            .execute_document_command(SetPageExtraProp {
                page: page.id,
                key: "mobileLayout".to_owned(),
                value: val,
                label_text: "Update mobile layout".to_owned(),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkCreate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkCreateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub display_name: String,
    #[serde(default)]
    pub options: Option<Value>,
    #[serde(default)]
    pub exploration_state: Option<Value>,
}

impl Command for ReportBookmarkCreate {
    type Params = BookmarkCreateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.create",
            title: "Create Bookmark",
            summary: "Adds a new bookmark to the report.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create a bookmark",
                r#"{"docId": "d1", "displayName": "Q1 Overview"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let result = session
            .execute_document_command(CreateBookmark {
                report: rep.id,
                display_name: params.display_name,
                options: params.options.unwrap_or(Value::Null),
                exploration_state: params.exploration_state.unwrap_or(Value::Null),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkUpdate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkUpdateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub bookmark: String,
    #[serde(default)]
    pub options: Option<Value>,
    #[serde(default)]
    pub exploration_state: Option<Value>,
}

impl Command for ReportBookmarkUpdate {
    type Params = BookmarkUpdateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.update",
            title: "Update Bookmark",
            summary: "Updates an existing bookmark's options or captured exploration state.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Update bookmark",
                r#"{"docId": "d1", "bookmark": "Q1 Overview", "options": {"suppressData": false}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let result = session
            .execute_document_command(UpdateBookmark {
                report: rep.id,
                bookmark: params.bookmark,
                options: params.options,
                exploration_state: params.exploration_state,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkRename;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkRenameParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub bookmark: String,
    pub new_name: String,
}

impl Command for ReportBookmarkRename {
    type Params = BookmarkRenameParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.rename",
            title: "Rename Bookmark",
            summary: "Renames a bookmark or bookmark group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Rename bookmark",
                r#"{"docId": "d1", "bookmark": "Bookmark 1", "newName": "Executive Summary"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let result = session
            .execute_document_command(RenameBookmark {
                report: rep.id,
                bookmark: params.bookmark,
                new_name: params.new_name,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkDelete;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkDeleteParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub bookmark: String,
}

impl Command for ReportBookmarkDelete {
    type Params = BookmarkDeleteParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.delete",
            title: "Delete Bookmark",
            summary: "Deletes a bookmark or bookmark group from the report.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Delete bookmark",
                r#"{"docId": "d1", "bookmark": "Bookmark 1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let result = session
            .execute_document_command(DeleteBookmark {
                report: rep.id,
                bookmark: params.bookmark,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkGroup;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkGroupParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub group_name: String,
    pub bookmarks: Vec<String>,
}

impl Command for ReportBookmarkGroup {
    type Params = BookmarkGroupParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.group",
            title: "Group Bookmarks",
            summary: "Groups one or more bookmarks into a bookmark group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Group bookmarks",
                r#"{"docId": "d1", "groupName": "Views", "bookmarks": ["Overview", "Details"]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let result = session
            .execute_document_command(GroupBookmarks {
                report: rep.id,
                group_name: params.group_name,
                bookmarks: params.bookmarks,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportSlicerSetSyncGroup;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlicerSetSyncGroupParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default)]
    pub visual: Option<String>,
    #[serde(default)]
    pub visual_id: Option<u64>,
    /// Sync group name, or null to unsync.
    #[serde(default)]
    pub group_name: Option<String>,
    #[serde(default = "default_true")]
    pub sync_filter: bool,
    #[serde(default)]
    pub sync_visible: bool,
}

fn default_true() -> bool {
    true
}

impl Command for ReportSlicerSetSyncGroup {
    type Params = SlicerSetSyncGroupParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.slicer.setSyncGroup",
            title: "Set Slicer Sync Group",
            summary: "Assigns or clears a slicer's sync group across pages.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Sync slicer",
                r#"{"docId": "d1", "visual": "slicer1", "groupName": "RegionSync", "syncFilter": true, "syncVisible": false}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let val = params.group_name.map(|name| {
            PropValue::Json(json!({
                "groupName": name,
                "syncFilter": params.sync_filter,
                "syncVisible": params.sync_visible,
            }))
        });
        let result = session
            .execute_document_command(SetVisualExtraProp {
                visual: vid,
                key: "syncGroup".to_owned(),
                value: val,
                label_text: "Update slicer sync group".to_owned(),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}
