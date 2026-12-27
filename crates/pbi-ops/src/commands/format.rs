//! Visual and page formatting, conditional formatting (`fx`), visual
//! arrangement (z-order, align, distribute, group/ungroup/merge),
//! interactions, mobile layout, bookmarks, and slicer sync commands.

use pbi_model::mechanics_spec02::unique_group_name;
use pbi_model::{
    AlignDirection, AlignVisuals, ApplySyncMatrix, CreateBookmark, DeleteBookmark, DistributeAxis,
    DistributeVisuals, GroupBookmarks, GroupVisuals, InteractionKind, MergeVisualGroups, ObjectId,
    Page, PageCanvasLayer, PageSizeType, Position, PropValue, RenameBookmark, ReorderBookmarks,
    ReorderVisualZ, SetBookmarkOptions, SetPageCanvas, SetPageFormat, SetPageMobileLayout,
    SetVisualExtraProp, SetVisualFormat, SetVisualFormatting, SetVisualInteractions,
    SetVisualObjects, SyncPageTarget, UngroupBookmarks, UngroupVisuals, UpdateBookmark, ZOrderMode,
};
use pbi_render::format_catalog::{
    ControlKind, FormatCardDef, general_format_cards, page_format_cards, visual_format_cards,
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

fn control_kind_to_out(kind: ControlKind) -> ControlKindOut {
    match kind {
        ControlKind::Color => ControlKindOut::Color,
        ControlKind::Enum { options } => ControlKindOut::Enum {
            options: options
                .iter()
                .map(|o| EnumOptionOut {
                    value: o.value.to_owned(),
                    label: o.label.to_owned(),
                })
                .collect(),
        },
        ControlKind::Font => ControlKindOut::Font,
        ControlKind::Slider { min, max, step } => ControlKindOut::Slider { min, max, step },
        ControlKind::Image => ControlKindOut::Image,
        ControlKind::Toggle => ControlKindOut::Toggle,
        ControlKind::Number => ControlKindOut::Number,
        ControlKind::Text => ControlKindOut::Text,
        ControlKind::FxColor => ControlKindOut::FxColor,
        ControlKind::FxText => ControlKindOut::FxText,
        ControlKind::FxIcon => ControlKindOut::FxIcon,
        ControlKind::FxUrl => ControlKindOut::FxUrl,
    }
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
                .map(|p| {
                    let meta = p.control_meta(c.name);
                    FormatPropertyCatalogOut {
                        name: p.name.to_owned(),
                        label: p.label.to_owned(),
                        kind: p.raw_kind.to_owned(),
                        supports_fx: p.kind.supports_fx() || meta.supports_fx,
                        suppress_format_painter: p.suppress_format_painter,
                        control_kind: control_kind_to_out(meta.control_kind),
                        unit: meta.unit.map(str::to_owned),
                        default_hint: meta.default_hint.map(str::to_owned),
                    }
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
pub struct EnumOptionOut {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ControlKindOut {
    Color,
    Enum { options: Vec<EnumOptionOut> },
    Font,
    Slider { min: f64, max: f64, step: f64 },
    Image,
    Toggle,
    Number,
    Text,
    FxColor,
    FxText,
    FxIcon,
    FxUrl,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FormatPropertyCatalogOut {
    pub name: String,
    pub label: String,
    pub kind: String,
    pub supports_fx: bool,
    pub suppress_format_painter: bool,
    pub control_kind: ControlKindOut,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_hint: Option<String>,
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
    Icons,
    WebUrl,
    TextExpression,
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
    // Icons fields
    #[serde(default)]
    pub icon_layout: Option<String>,
    #[serde(default)]
    pub icon_alignment: Option<String>,
    #[serde(default)]
    pub icon_rules: Vec<ConditionalRuleCaseParam>,
    // WebUrl & TextExpression fields
    #[serde(default)]
    pub url_field: Option<String>,
    #[serde(default)]
    pub text_field: Option<String>,
    // Per-series / per-point selectors
    #[serde(default)]
    pub series_selector: Option<String>,
    #[serde(default)]
    pub scope_id: Option<Value>,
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

fn build_conditional_cases(
    left: &Value,
    cases: &[ConditionalRuleCaseParam],
    default_value: Option<&str>,
    fallback_literal: &str,
) -> Value {
    let built_cases: Vec<Value> = cases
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
                .unwrap_or(fallback_literal);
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
    cond_obj.insert("Cases".to_owned(), Value::Array(built_cases));
    if let Some(def) = default_value {
        cond_obj.insert(
            "DefaultValue".to_owned(),
            json!({ "Literal": { "Value": format!("'{def}'") } }),
        );
    }
    json!({ "Conditional": Value::Object(cond_obj) })
}

fn resolve_cf_table_field<'a>(
    table: Option<&'a str>,
    field: Option<&'a str>,
    alt_field: Option<&'a str>,
    mode_name: &str,
) -> Result<(&'a str, &'a str), OpError> {
    if let (Some(t), Some(f)) = (table, field.or(alt_field)) {
        return Ok((t, f));
    }
    if let Some(combined) = alt_field.or(field) {
        if let Some((t, rest)) = combined.split_once('[')
            && let Some(f) = rest.strip_suffix(']')
            && !t.is_empty()
            && !f.is_empty()
        {
            return Ok((t, f));
        }
        if let Some((t, f)) = combined.split_once('.')
            && !t.is_empty()
            && !f.is_empty()
        {
            return Ok((t, f));
        }
    }
    Err(OpError::invalid_params(format!(
        "table and field are required for {mode_name}"
    )))
}

fn upsert_selector_property(
    root: &Value,
    card: &str,
    property: &str,
    selector: &Value,
    value: Value,
) -> Value {
    let mut out = if root.is_object() {
        root.clone()
    } else {
        Value::Object(serde_json::Map::new())
    };
    let Some(obj) = out.as_object_mut() else {
        return out;
    };
    let entries = obj
        .entry(card.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !entries.is_array() {
        *entries = Value::Array(Vec::new());
    }
    if let Some(arr) = entries.as_array_mut() {
        if let Some(existing) = arr.iter_mut().find(|e| e.get("selector") == Some(selector)) {
            if !existing.is_object() {
                *existing = json!({});
            }
            if let Some(entry_obj) = existing.as_object_mut() {
                let props = entry_obj
                    .entry("properties")
                    .or_insert_with(|| Value::Object(serde_json::Map::new()));
                if !props.is_object() {
                    *props = Value::Object(serde_json::Map::new());
                }
                if let Some(props_obj) = props.as_object_mut() {
                    props_obj.insert(property.to_owned(), value);
                }
            }
        } else {
            let mut props = serde_json::Map::new();
            props.insert(property.to_owned(), value);
            let mut entry = serde_json::Map::new();
            entry.insert("properties".to_owned(), Value::Object(props));
            entry.insert("selector".to_owned(), selector.clone());
            arr.push(Value::Object(entry));
        }
    }
    out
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
            summary: "Applies Gradient, Rules, Field Value, Data Bars, Icons, Web URL, or Text Expression conditional formatting (`fx`) to a visual property.",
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
                    let expr = build_conditional_cases(
                        &left,
                        &params.cases,
                        params.default_value.as_deref(),
                        "#000000",
                    );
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
                ConditionalModeParam::Icons => {
                    let (table, field) = resolve_cf_table_field(
                        params.table.as_deref(),
                        params.field.as_deref(),
                        None,
                        "icons",
                    )?;
                    let rules = if params.icon_rules.is_empty() {
                        &params.cases
                    } else {
                        &params.icon_rules
                    };
                    let expr = if rules.is_empty() {
                        build_field_expr(table, field, params.is_measure)
                    } else {
                        let left = build_field_expr(table, field, params.is_measure);
                        build_conditional_cases(
                            &left,
                            rules,
                            params.default_value.as_deref(),
                            "CircleMedium",
                        )
                    };
                    let mut icon_obj = serde_json::Map::new();
                    icon_obj.insert("value".to_owned(), json!({ "expr": expr }));
                    if let Some(layout) = &params.icon_layout {
                        icon_obj.insert("layout".to_owned(), json!(layout));
                    }
                    if let Some(align) = &params.icon_alignment {
                        icon_obj.insert("verticalAlignment".to_owned(), json!(align));
                    }
                    Value::Object(icon_obj)
                }
                ConditionalModeParam::WebUrl => {
                    let (table, field) = resolve_cf_table_field(
                        params.table.as_deref(),
                        params.field.as_deref(),
                        params.url_field.as_deref(),
                        "webUrl",
                    )?;
                    let expr = if params.cases.is_empty() {
                        build_field_expr(table, field, params.is_measure)
                    } else {
                        let left = build_field_expr(table, field, params.is_measure);
                        build_conditional_cases(
                            &left,
                            &params.cases,
                            params.default_value.as_deref(),
                            "",
                        )
                    };
                    json!({ "expr": expr })
                }
                ConditionalModeParam::TextExpression => {
                    let (table, field) = resolve_cf_table_field(
                        params.table.as_deref(),
                        params.field.as_deref(),
                        params.text_field.as_deref(),
                        "textExpression",
                    )?;
                    let expr = if params.cases.is_empty() {
                        build_field_expr(table, field, params.is_measure)
                    } else {
                        let left = build_field_expr(table, field, params.is_measure);
                        build_conditional_cases(
                            &left,
                            &params.cases,
                            params.default_value.as_deref(),
                            "",
                        )
                    };
                    json!({ "expr": expr })
                }
            };

        let result = if params.series_selector.is_some() || params.scope_id.is_some() {
            let mut sel = serde_json::Map::new();
            if let Some(meta) = &params.selector_metadata {
                sel.insert("metadata".to_owned(), json!(meta));
            }
            if let Some(id) = &params.series_selector {
                sel.insert("id".to_owned(), json!(id));
            }
            if let Some(scope) = &params.scope_id {
                sel.insert("data".to_owned(), json!([{ "scopeId": scope }]));
            }
            let visual =
                page.visuals.iter().find(|v| v.id == vid).ok_or_else(|| {
                    OpError::not_found(format!("no visual with id {}", vid.get()))
                })?;
            let current = if params.container {
                &visual.container_objects
            } else {
                &visual.objects
            };
            let updated = upsert_selector_property(
                current,
                &params.card,
                &params.property,
                &Value::Object(sel),
                pbir_value,
            );
            if params.container {
                let cmd = SetVisualFormatting {
                    visual: vid,
                    objects: visual.objects.clone(),
                    container_objects: updated,
                };
                session.execute_document_command(cmd).await?
            } else {
                let cmd = SetVisualObjects {
                    visual: vid,
                    objects: updated,
                };
                session.execute_document_command(cmd).await?
            }
        } else {
            let cmd = SetVisualFormat {
                visual: vid,
                container: params.container,
                card: params.card,
                property: params.property,
                selector_metadata: params.selector_metadata,
                value: Some(pbir_value),
            };
            session.execute_document_command(cmd).await?
        };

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
// report.page.setCanvas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PageSizePresetParam {
    #[serde(rename = "16:9", alias = "sixteenByNine", alias = "SixteenByNine")]
    SixteenByNine,
    #[serde(rename = "4:3", alias = "fourByThree", alias = "FourByThree")]
    FourByThree,
    #[serde(alias = "Letter")]
    Letter,
    #[serde(alias = "Tooltip")]
    Tooltip,
    #[serde(alias = "Custom")]
    Custom,
}

impl From<PageSizePresetParam> for PageSizeType {
    fn from(p: PageSizePresetParam) -> Self {
        match p {
            PageSizePresetParam::SixteenByNine => Self::SixteenByNine,
            PageSizePresetParam::FourByThree => Self::FourByThree,
            PageSizePresetParam::Letter => Self::Letter,
            PageSizePresetParam::Tooltip => Self::Tooltip,
            PageSizePresetParam::Custom => Self::Custom,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCanvasLayerParam {
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub transparency: Option<f64>,
    #[serde(default)]
    pub extra: Option<serde_json::Map<String, Value>>,
}

impl From<PageCanvasLayerParam> for PageCanvasLayer {
    fn from(l: PageCanvasLayerParam) -> Self {
        Self {
            color: l.color,
            transparency: l.transparency,
            extra: l.extra,
        }
    }
}

#[derive(Debug)]
pub struct ReportPageSetCanvas;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetCanvasParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    #[serde(default, alias = "sizeType")]
    pub preset: Option<PageSizePresetParam>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub background: Option<PageCanvasLayerParam>,
    #[serde(default, alias = "outspace")]
    pub wallpaper: Option<PageCanvasLayerParam>,
}

impl Command for ReportPageSetCanvas {
    type Params = PageSetCanvasParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.setCanvas",
            title: "Set Page Canvas",
            summary: "Configures a page's canvas size preset/dimensions, background, and wallpaper (`outspace`).",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set page canvas to 16:9 with white background",
                r##"{"docId": "d1", "preset": "16:9", "background": {"color": "#FFFFFF", "transparency": 0}}"##,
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
        let cmd = SetPageCanvas {
            page: page.id,
            size_type: params.preset.map(Into::into),
            width: params.width,
            height: params.height,
            background: params.background.map(Into::into),
            outspace: params.wallpaper.map(Into::into),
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
pub struct ReportPageGetMobileLayout;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageGetMobileLayoutParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MobileRectDto {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub z: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_order: Option<i64>,
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MobileRectParam {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub z: Option<f64>,
    #[serde(default)]
    pub tab_order: Option<i64>,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PageMobileLayoutOut {
    pub page: String,
    pub placed: Vec<MobileRectDto>,
    pub unplaced_visual_ids: Vec<String>,
    pub canvas_width: f64,
    pub canvas_height: f64,
    pub viewport_height: f64,
    pub max_canvas_height: f64,
}

impl Command for ReportPageGetMobileLayout {
    type Params = PageGetMobileLayoutParams;
    type Output = PageMobileLayoutOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.page.getMobileLayout",
            title: "Get Page Mobile Layout",
            summary: "Returns the placed 9:16 mobile layout rectangles and unplaced visual names for a page.",
            category: Category::Inspect,
            examples: &[(
                "Get mobile layout",
                r#"{"docId": "d1", "page": "Overview"}"#,
            )],
            ..BASE
        }
    }

    async fn run(
        ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (_ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let has_model_mobile = page.visuals.iter().any(|v| v.mobile.is_some());
        let placed: Vec<MobileRectDto> = if has_model_mobile {
            let mut entries: Vec<(f64, usize, MobileRectDto)> = page
                .visuals
                .iter()
                .enumerate()
                .filter_map(|(idx, v)| {
                    v.mobile.as_ref().map(|m| {
                        (
                            m.position.z,
                            idx,
                            MobileRectDto {
                                name: v.name.clone(),
                                x: m.position.x,
                                y: m.position.y,
                                width: m.position.width,
                                height: m.position.height,
                                z: m.position.z,
                                tab_order: m.position.tab_order,
                                hidden: false,
                            },
                        )
                    })
                })
                .collect();
            entries.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            entries.into_iter().map(|(_, _, dto)| dto).collect()
        } else {
            let cfg = pbi_render::layout::parse_mobile_layout(&page);
            cfg.visuals
                .iter()
                .enumerate()
                .filter(|(_, r)| page.visuals.iter().any(|v| v.name == r.name))
                .map(|(idx, r)| MobileRectDto {
                    name: r.name.clone(),
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                    z: idx as f64 * 1000.0,
                    tab_order: None,
                    hidden: r.hidden,
                })
                .collect()
        };
        let placed_names: std::collections::HashSet<&str> =
            placed.iter().map(|r| r.name.as_str()).collect();
        let unplaced_visual_ids: Vec<String> = page
            .visuals
            .iter()
            .filter(|v| !v.is_group() && !placed_names.contains(v.name.as_str()))
            .map(|v| v.name.clone())
            .collect();
        Ok(PageMobileLayoutOut {
            page: page.name.clone(),
            placed,
            unplaced_visual_ids,
            canvas_width: pbi_render::layout::PHONE_WIDTH,
            canvas_height: pbi_render::layout::rendered_height(&page),
            viewport_height: pbi_render::layout::PHONE_VIEWPORT_HEIGHT,
            max_canvas_height: pbi_render::layout::PHONE_HEIGHT,
        })
    }
}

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
    /// Placed mobile rectangles (alternative to `layout`).
    #[serde(default)]
    pub placed: Option<Vec<MobileRectParam>>,
    /// Automatically stack visible visuals in desktop reading order.
    #[serde(default)]
    pub auto_stack: bool,
    /// Account for stylable visual header height during `autoStack` (default `true`).
    #[serde(default)]
    pub stylable_header: Option<bool>,
}

fn resolve_mobile_rect_params(
    page: &Page,
    rects: &[MobileRectParam],
) -> Result<Vec<(ObjectId, Position)>, OpError> {
    let mut out = Vec::with_capacity(rects.len());
    for (idx, r) in rects.iter().enumerate() {
        if r.hidden {
            continue;
        }
        let visual = page
            .visuals
            .iter()
            .find(|v| v.name == r.name)
            .ok_or_else(|| {
                OpError::not_found(format!(
                    "no visual named '{}' on page '{}'",
                    r.name, page.name
                ))
            })?;
        let z = r.z.unwrap_or_else(|| {
            visual
                .mobile
                .as_ref()
                .map(|m| m.position.z)
                .unwrap_or(idx as f64 * 1000.0)
        });
        let tab_order = r
            .tab_order
            .or_else(|| visual.mobile.as_ref().and_then(|m| m.position.tab_order));
        out.push((
            visual.id,
            Position {
                x: r.x,
                y: r.y,
                z,
                width: r.width,
                height: r.height,
                tab_order,
                angle: visual.mobile.as_ref().and_then(|m| m.position.angle),
            },
        ));
    }
    Ok(out)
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
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let layouts: Vec<(ObjectId, Position)> = if params.auto_stack {
            let auto_opts = pbi_render::layout::AutoOptions {
                stylable_header: params.stylable_header.unwrap_or(true),
            };
            pbi_render::layout::auto_layout(&page, &auto_opts)
                .into_iter()
                .filter_map(|(name, pos)| {
                    page.visuals
                        .iter()
                        .find(|v| v.name == name)
                        .map(|v| (v.id, pos))
                })
                .collect()
        } else if let Some(placed) = params.placed {
            resolve_mobile_rect_params(&page, &placed)?
        } else if let Some(layout_val) = params.layout.filter(|v| !v.is_null()) {
            let rects_val = layout_val
                .get("visuals")
                .or_else(|| layout_val.get("placed"))
                .cloned()
                .ok_or_else(|| {
                    OpError::invalid_params("layout must contain a `visuals` or `placed` array")
                })?;
            let rects: Vec<MobileRectParam> = serde_json::from_value(rects_val)
                .map_err(|e| OpError::invalid_params(format!("invalid mobile layout: {e}")))?;
            resolve_mobile_rect_params(&page, &rects)?
        } else {
            Vec::new()
        };

        let result = session
            .execute_document_command(SetPageMobileLayout {
                page: page.id,
                layouts,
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
pub struct ReportBookmarkCreate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkCreateParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub selected_visuals: Option<Vec<String>>,
    #[serde(default)]
    pub options: Option<Value>,
    #[serde(default)]
    pub exploration_state: Option<Value>,
}

fn next_bookmark_display_name(rep: &pbi_model::Report) -> String {
    let mut existing = std::collections::HashSet::new();
    for item in &rep.bookmarks {
        existing.insert(item.display_name.clone());
        for child in &item.children {
            existing.insert(child.display_name.clone());
        }
    }
    let mut n = 1usize;
    loop {
        let candidate = format!("Bookmark {n}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn expand_selected_visuals(page: &Page, targets: &[String]) -> Vec<String> {
    let mut set: std::collections::HashSet<String> = targets.iter().cloned().collect();
    let mut changed = true;
    while changed {
        changed = false;
        for v in &page.visuals {
            if let Some(pg) = v.parent_group_name.as_deref()
                && set.contains(pg)
                && set.insert(v.name.clone())
            {
                changed = true;
            }
        }
    }
    page.visuals
        .iter()
        .filter(|v| set.contains(&v.name))
        .map(|v| v.name.clone())
        .collect()
}

impl Command for ReportBookmarkCreate {
    type Params = BookmarkCreateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.create",
            title: "Create Bookmark",
            summary: "Adds a new bookmark to the report, capturing current canvas state if explorationState is omitted.",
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

        let display_name = params
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| next_bookmark_display_name(&rep));

        let active_page_name = if let Some(ref p_arg) = params.page {
            let pi = resolve::page_index(&rep, Some(p_arg))?;
            rep.pages.get(pi).map(|p| p.name.clone())
        } else {
            rep.pages.first().map(|p| p.name.clone())
        };

        let exploration_state = match params.exploration_state {
            Some(v) if !v.is_null() => v,
            _ => pbi_render::query::capture_bookmark(
                &rep,
                active_page_name.as_deref(),
                &|page| {
                    let pi = rep
                        .pages
                        .iter()
                        .position(|p| p.name == page.name)
                        .unwrap_or(0);
                    entry.canvas.current_interaction_state((ri, pi), page)
                },
                params.selected_visuals.as_deref(),
            ),
        };

        let options = match params.options {
            Some(v) => v,
            None => {
                if let Some(ref targets) = params.selected_visuals {
                    let expanded = active_page_name
                        .as_deref()
                        .and_then(|pn| rep.pages.iter().find(|p| p.name == pn))
                        .map(|p| expand_selected_visuals(p, targets))
                        .unwrap_or_else(|| targets.clone());
                    json!({
                        "applyOnlyToTargetVisuals": true,
                        "targetVisualNames": expanded
                    })
                } else {
                    Value::Null
                }
            }
        };

        let result = session
            .execute_document_command(CreateBookmark {
                report: rep.id,
                display_name,
                options,
                exploration_state,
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
    pub page: Option<String>,
    #[serde(default)]
    pub selected_visuals: Option<Vec<String>>,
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
            summary: "Updates an existing bookmark's options or recaptures its exploration state from the canvas.",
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

        let exploration_state = match params.exploration_state {
            Some(v) => Some(v),
            None => {
                let existing = resolve::bookmark(&rep, &params.bookmark).ok();
                let active_page_name = if let Some(ref p_arg) = params.page {
                    let pi = resolve::page_index(&rep, Some(p_arg))?;
                    rep.pages.get(pi).map(|p| p.name.clone())
                } else {
                    existing
                        .and_then(|b| {
                            b.exploration_state
                                .get("activeSection")
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                        })
                        .or_else(|| rep.pages.first().map(|p| p.name.clone()))
                };
                let target_visuals = params.selected_visuals.clone().or_else(|| {
                    existing.and_then(|b| {
                        let only_targets = b
                            .options
                            .get("applyOnlyToTargetVisuals")
                            .and_then(Value::as_bool)
                            == Some(true);
                        only_targets.then(|| {
                            b.options
                                .get("targetVisualNames")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        })
                    })
                });
                Some(pbi_render::query::capture_bookmark(
                    &rep,
                    active_page_name.as_deref(),
                    &|page| {
                        let pi = rep
                            .pages
                            .iter()
                            .position(|p| p.name == page.name)
                            .unwrap_or(0);
                        entry.canvas.current_interaction_state((ri, pi), page)
                    },
                    target_visuals.as_deref(),
                ))
            }
        };

        let result = session
            .execute_document_command(UpdateBookmark {
                report: rep.id,
                bookmark: params.bookmark,
                options: params.options,
                exploration_state,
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
pub struct ReportBookmarkSetOptions;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum BookmarkTargetVisualsParam {
    All,
    Selected(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkSetOptionsParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub bookmark: String,
    #[serde(default)]
    pub capture_data: Option<bool>,
    #[serde(default)]
    pub capture_display: Option<bool>,
    #[serde(default)]
    pub capture_current_page: Option<bool>,
    #[serde(default)]
    pub target_visuals: Option<BookmarkTargetVisualsParam>,
}

impl Command for ReportBookmarkSetOptions {
    type Params = BookmarkSetOptionsParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.setOptions",
            title: "Set Bookmark Options",
            summary: "Updates Data, Display, Current page, and All/Selected visuals flags on a bookmark.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Disable Display capture",
                r#"{"docId": "d1", "bookmark": "Bookmark 1", "captureDisplay": false}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let ri = resolve::report_index(session, params.report.as_deref())?;
        let rep = resolve::report_at(session, ri)?;
        let existing = resolve::bookmark(&rep, &params.bookmark)?;
        let flag = |key: &str| existing.options.get(key).and_then(Value::as_bool) == Some(true);

        let data = params.capture_data.unwrap_or(!flag("suppressData"));
        let display = params.capture_display.unwrap_or(!flag("suppressDisplay"));
        let current_page = params
            .capture_current_page
            .unwrap_or(!flag("suppressActiveSection"));
        let target_visuals = match params.target_visuals {
            Some(BookmarkTargetVisualsParam::All) => None,
            Some(BookmarkTargetVisualsParam::Selected(names)) => Some(names),
            None => {
                if flag("applyOnlyToTargetVisuals") {
                    Some(
                        existing
                            .options
                            .get("targetVisualNames")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect(),
                    )
                } else {
                    None
                }
            }
        };

        let result = session
            .execute_document_command(SetBookmarkOptions {
                report: rep.id,
                bookmark: existing.name.clone(),
                data,
                display,
                current_page,
                target_visuals,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkReorder;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkReorderParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub ordered_ids: Vec<String>,
    #[serde(default)]
    pub group_id: Option<String>,
}

impl Command for ReportBookmarkReorder {
    type Params = BookmarkReorderParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.reorder",
            title: "Reorder Bookmarks",
            summary: "Reorders bookmarks at the root level or inside a bookmark group.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Reorder root bookmarks",
                r#"{"docId": "d1", "orderedIds": ["b2", "b1"]}"#,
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
            .execute_document_command(ReorderBookmarks {
                report: rep.id,
                ordered_ids: params.ordered_ids,
                group_id: params.group_id,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[derive(Debug)]
pub struct ReportBookmarkUngroup;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkUngroupParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub group_id: String,
}

impl Command for ReportBookmarkUngroup {
    type Params = BookmarkUngroupParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.bookmark.ungroup",
            title: "Ungroup Bookmarks",
            summary: "Ungroups a bookmark group, promoting its children to the root list.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Ungroup bookmarks",
                r#"{"docId": "d1", "groupId": "group1"}"#,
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
            .execute_document_command(UngroupBookmarks {
                report: rep.id,
                group_id: params.group_id,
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
    pub field_changes: bool,
    #[serde(default)]
    pub filter_changes: Option<bool>,
    /// Legacy alias for `filterChanges`.
    #[serde(default = "default_true")]
    pub sync_filter: bool,
    /// Legacy parameter (ignored in PBIR 2.7.0 `syncGroup` contract).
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
                r#"{"docId": "d1", "visual": "slicer1", "groupName": "RegionSync", "fieldChanges": true, "filterChanges": true}"#,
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
        let filter_changes = params.filter_changes.unwrap_or(params.sync_filter);
        let val = params.group_name.map(|name| {
            PropValue::Json(json!({
                "groupName": name,
                "fieldChanges": params.field_changes,
                "filterChanges": filter_changes,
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

// ---------------------------------------------------------------------------
// report.slicer.getSyncMatrix
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportSlicerGetSyncMatrix;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlicerGetSyncMatrixParams {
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
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlicerSyncRowOut {
    pub page_id: u64,
    pub page_name: String,
    pub page_display_name: String,
    pub sync: bool,
    pub visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlicerSyncMatrixOut {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
    pub suggested_group_name: String,
    pub field_changes: bool,
    pub filter_changes: bool,
    pub rows: Vec<SlicerSyncRowOut>,
}

fn slicers_compatible(a: &pbi_model::Visual, b: &pbi_model::Visual) -> bool {
    if a.visual_type != b.visual_type {
        return false;
    }
    let fa = pbi_render::query::slicer_fields(a);
    let fb = pbi_render::query::slicer_fields(b);
    fa.len() == fb.len() && fa.iter().zip(&fb).all(|(x, y)| x == y)
}

impl Command for ReportSlicerGetSyncMatrix {
    type Params = SlicerGetSyncMatrixParams;
    type Output = SlicerSyncMatrixOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.slicer.getSyncMatrix",
            title: "Get Slicer Sync Matrix",
            summary: "Returns the multi-page Sync Slicers matrix and group options for a slicer.",
            category: Category::Inspect,
            examples: &[(
                "Get sync matrix for a slicer",
                r#"{"docId": "d1", "page": "1", "visual": "slicer1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(
        ws: &Workspace,
        params: Self::Params,
        _ctx: &Ctx,
    ) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
        )?;
        let vid = resolve_visual_id(&page, params.visual.as_deref(), params.visual_id)?;
        let source = page
            .visuals
            .iter()
            .find(|v| v.id == vid)
            .ok_or_else(|| OpError::not_found("slicer visual not found"))?;
        let rep = resolve::report_at(session, ri)?;

        let existing_groups: Vec<String> = rep
            .pages
            .iter()
            .flat_map(|p| p.visuals.iter())
            .filter_map(|v| v.sync_group().map(|g| g.group_name))
            .collect();
        let used_refs: Vec<&str> = existing_groups.iter().map(String::as_str).collect();
        let src_fields = pbi_render::query::slicer_fields(source);
        let base_field = src_fields
            .first()
            .and_then(|f| f.property())
            .unwrap_or("Group");
        let suggested_group_name = unique_group_name(base_field, &used_refs);

        let src_group = source.sync_group();
        let active_group = src_group.as_ref().map(|g| g.group_name.clone());
        let field_changes = src_group.as_ref().is_none_or(|g| g.field_changes);
        let filter_changes = src_group.as_ref().is_none_or(|g| g.filter_changes);

        let mut rows = Vec::with_capacity(rep.pages.len());
        for p in &rep.pages {
            let group_matches: Vec<&pbi_model::Visual> = if let Some(ref gname) = active_group {
                p.visuals
                    .iter()
                    .filter(|v| v.sync_group().is_some_and(|g| g.group_name == *gname))
                    .collect()
            } else {
                Vec::new()
            };
            let disabled_reason = if group_matches.len() > 1 {
                Some("multipleVisualsOnSamePageInGroup".to_owned())
            } else {
                None
            };
            let matched = group_matches.into_iter().next().or_else(|| {
                if p.id == page.id {
                    Some(source)
                } else {
                    p.visuals.iter().find(|v| slicers_compatible(source, v))
                }
            });

            let sync = active_group.as_ref().is_some_and(|gname| {
                matched.is_some_and(|v| v.sync_group().is_some_and(|g| g.group_name == *gname))
            });
            let visible = matched.is_none_or(|v| !v.is_hidden);
            rows.push(SlicerSyncRowOut {
                page_id: p.id.get(),
                page_name: p.name.clone(),
                page_display_name: p.display_name.clone(),
                sync,
                visible,
                visual_name: matched.map(|v| v.name.clone()),
                disabled_reason,
            });
        }

        Ok(SlicerSyncMatrixOut {
            group_name: active_group,
            suggested_group_name,
            field_changes,
            filter_changes,
            rows,
        })
    }
}

// ---------------------------------------------------------------------------
// report.slicer.applySyncMatrix
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportSlicerApplySyncMatrix;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlicerSyncPageParam {
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub page_id: Option<u64>,
    pub sync: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlicerApplySyncMatrixParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    #[serde(default)]
    pub source_page: Option<String>,
    #[serde(default)]
    pub source_page_id: Option<u64>,
    #[serde(default)]
    pub source_visual: Option<String>,
    #[serde(default)]
    pub source_visual_id: Option<u64>,
    pub group_name: String,
    #[serde(default = "default_true")]
    pub field_changes: bool,
    #[serde(default = "default_true")]
    pub filter_changes: bool,
    pub pages: Vec<SlicerSyncPageParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlicerApplySyncMatrixOut {
    #[serde(flatten)]
    pub edit: DocumentEditOut,
    pub created_visuals: Vec<String>,
    pub updated_visuals: Vec<String>,
}

impl Command for ReportSlicerApplySyncMatrix {
    type Params = SlicerApplySyncMatrixParams;
    type Output = SlicerApplySyncMatrixOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.slicer.applySyncMatrix",
            title: "Apply Slicer Sync Matrix",
            summary: "Applies multi-page Sync Slicers matrix changes, cloning missing slicers and propagating selections.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Apply sync matrix",
                r#"{"docId": "d1", "sourcePage": "1", "sourceVisual": "slicer1", "groupName": "RegionSync", "pages": [{"page": "2", "sync": true, "visible": true}]}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, src_page) = resolve_page_target(
            session,
            params.report.as_deref(),
            params.source_page.as_deref(),
            params.source_page_id,
        )?;
        let src_vid = resolve_visual_id(
            &src_page,
            params.source_visual.as_deref(),
            params.source_visual_id,
        )?;
        let src_visual_name = src_page
            .visuals
            .iter()
            .find(|v| v.id == src_vid)
            .map(|v| v.name.clone())
            .ok_or_else(|| OpError::not_found("source slicer not found"))?;
        let rep = resolve::report_at(session, ri)?;
        let src_pi = rep
            .pages
            .iter()
            .position(|p| p.id == src_page.id)
            .unwrap_or(0);

        let mut targets = Vec::with_capacity(params.pages.len());
        for p in &params.pages {
            let pid = if let Some(id) = p.page_id {
                rep.pages
                    .iter()
                    .find(|pg| pg.id.get() == id)
                    .map(|pg| pg.id)
                    .ok_or_else(|| OpError::not_found(format!("no page with id {id}")))?
            } else {
                let idx = resolve::page_index(&rep, p.page.as_deref())?;
                rep.pages[idx].id
            };
            targets.push(SyncPageTarget {
                page: pid,
                sync: p.sync,
                visible: p.visible,
            });
        }

        let result = session
            .execute_document_command(ApplySyncMatrix {
                report: rep.id,
                source_page: src_page.id,
                source_visual: src_vid,
                group_name: params.group_name,
                field_changes: params.field_changes,
                filter_changes: params.filter_changes,
                pages: targets,
            })
            .await?;

        let rev_after = session.revision_snapshot();
        let rep_after = resolve::report_in(&rev_after.document, ri)?;
        let mut created_visuals = Vec::new();
        let mut updated_visuals = Vec::new();
        for ev in &result.events {
            let eid = ev.id();
            for p in &rep_after.pages {
                if let Some(v) = p.visuals.iter().find(|v| v.id == eid) {
                    match ev {
                        pbi_model::ChangeEvent::ObjectAdded { .. } => {
                            created_visuals.push(v.name.clone());
                        }
                        _ => updated_visuals.push(v.name.clone()),
                    }
                }
            }
        }

        entry.canvas.clear_active_bookmark(ri);
        if params.filter_changes {
            entry
                .canvas
                .propagate_slicer_sync(&rev_after, ri, src_pi, &src_visual_name);
        }
        entry.canvas.invalidate_report_render(ri);

        Ok(SlicerApplySyncMatrixOut {
            edit: DocumentEditOut::committed(ctx, &entry, &result),
            created_visuals,
            updated_visuals,
        })
    }
}
