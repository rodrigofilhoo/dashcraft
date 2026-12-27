//! Analytics pane commands (`report.visual.analytics.{list,upsert,delete}`).

use pbi_model::{AnalyticsKind, Page, SetVisualAnalytics, Visual};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::edit::DocumentEditOut;
use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::resolve;
use crate::workspace::Workspace;

/// Maximum forecast horizon (`forecastLength`, Power BI Desktop limit).
const MAX_FORECAST_LENGTH: f64 = 2_000_000_000.0;
/// Maximum `ignoreLast` periods (`ExploreUIAuthoring` forecast limit).
const MAX_IGNORE_LAST: f64 = 500.0;
/// Default forecast confidence level (`desktop.min.js`).
const DEFAULT_CONFIDENCE_LEVEL: f64 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AnalyticsKindParam {
    Constant,
    Min,
    Max,
    Average,
    Median,
    Percentile,
    Trend,
    ErrorBars,
    Forecast,
    Anomalies,
}

impl AnalyticsKindParam {
    const fn slug(self) -> &'static str {
        match self {
            Self::Constant => "constant",
            Self::Min => "min",
            Self::Max => "max",
            Self::Average => "average",
            Self::Median => "median",
            Self::Percentile => "percentile",
            Self::Trend => "trend",
            Self::ErrorBars => "errorBars",
            Self::Forecast => "forecast",
            Self::Anomalies => "anomalies",
        }
    }

    const fn is_singleton(self) -> bool {
        matches!(self, Self::ErrorBars | Self::Forecast | Self::Anomalies)
    }

    const fn all() -> &'static [Self] {
        &[
            Self::Constant,
            Self::Min,
            Self::Max,
            Self::Average,
            Self::Median,
            Self::Percentile,
            Self::Trend,
            Self::ErrorBars,
            Self::Forecast,
            Self::Anomalies,
        ]
    }
}

impl From<AnalyticsKindParam> for AnalyticsKind {
    fn from(k: AnalyticsKindParam) -> Self {
        match k {
            AnalyticsKindParam::Constant => Self::Constant,
            AnalyticsKindParam::Min => Self::Min,
            AnalyticsKindParam::Max => Self::Max,
            AnalyticsKindParam::Average => Self::Average,
            AnalyticsKindParam::Median => Self::Median,
            AnalyticsKindParam::Percentile => Self::Percentile,
            AnalyticsKindParam::Trend => Self::Trend,
            AnalyticsKindParam::ErrorBars => Self::ErrorBars,
            AnalyticsKindParam::Forecast => Self::Forecast,
            AnalyticsKindParam::Anomalies => Self::Anomalies,
        }
    }
}

/// Returns the analytics kinds supported for a given PBIR visual type.
#[must_use]
pub fn supported_analytics_kinds(visual_type: &str) -> Vec<AnalyticsKindParam> {
    match visual_type {
        "lineChart" => vec![
            AnalyticsKindParam::Constant,
            AnalyticsKindParam::Min,
            AnalyticsKindParam::Max,
            AnalyticsKindParam::Average,
            AnalyticsKindParam::Median,
            AnalyticsKindParam::Percentile,
            AnalyticsKindParam::Trend,
            AnalyticsKindParam::ErrorBars,
            AnalyticsKindParam::Forecast,
            AnalyticsKindParam::Anomalies,
        ],
        "areaChart"
        | "stackedAreaChart"
        | "lineStackedColumnComboChart"
        | "lineClusteredColumnComboChart"
        | "clusteredBarChart"
        | "stackedBarChart"
        | "hundredPercentStackedBarChart"
        | "clusteredColumnChart"
        | "stackedColumnChart"
        | "hundredPercentStackedColumnChart"
        | "barChart"
        | "columnChart"
        | "scatterChart" => vec![
            AnalyticsKindParam::Constant,
            AnalyticsKindParam::Min,
            AnalyticsKindParam::Max,
            AnalyticsKindParam::Average,
            AnalyticsKindParam::Median,
            AnalyticsKindParam::Percentile,
            AnalyticsKindParam::Trend,
            AnalyticsKindParam::ErrorBars,
        ],
        _ => Vec::new(),
    }
}

fn resolve_page_and_visual(
    session: &pbi_session::Session,
    report: Option<&str>,
    page: Option<&str>,
    page_id: Option<u64>,
    visual: Option<&str>,
    visual_id: Option<u64>,
) -> Result<(usize, Page, Visual), OpError> {
    let ri = resolve::report_index(session, report)?;
    let rep = resolve::report_at(session, ri)?;
    let found_page = if let Some(pid) = page_id {
        rep.pages
            .iter()
            .find(|p| p.id.get() == pid)
            .cloned()
            .ok_or_else(|| OpError::not_found(format!("no page with id {pid}")))?
    } else {
        let pi = resolve::page_index(&rep, page)?;
        rep.pages
            .get(pi)
            .cloned()
            .ok_or_else(|| OpError::not_found("no such page"))?
    };

    let found_visual = if let Some(vid) = visual_id {
        found_page
            .visuals
            .iter()
            .find(|v| v.id.get() == vid)
            .cloned()
            .ok_or_else(|| OpError::not_found(format!("no visual with id {vid}")))?
    } else {
        let name =
            visual.ok_or_else(|| OpError::invalid_params("visual or visualId must be provided"))?;
        resolve::visual(&found_page, name)?.clone()
    };

    Ok((ri, found_page, found_visual))
}

fn is_color_key(key: &str) -> bool {
    key == "color" || key.ends_with("Color")
}

fn encode_pbir_scalar(val: &Value, is_color: bool) -> Value {
    if val.is_null() {
        return Value::Null;
    }
    if val.get("expr").is_some() || val.get("solid").is_some() {
        return val.clone();
    }
    if is_color && let Some(s) = val.as_str() {
        return json!({
            "solid": {
                "color": {
                    "expr": { "Literal": { "Value": format!("'{s}'") } }
                }
            }
        });
    }
    if let Some(b) = val.as_bool() {
        return json!({
            "expr": { "Literal": { "Value": if b { "true" } else { "false" } } }
        });
    }
    if let Some(n) = val.as_f64() {
        return json!({
            "expr": { "Literal": { "Value": format!("{n}D") } }
        });
    }
    if let Some(s) = val.as_str() {
        return json!({
            "expr": { "Literal": { "Value": format!("'{s}'") } }
        });
    }
    val.clone()
}

fn decode_pbir_literal(val: &Value) -> Value {
    if let Some(color_expr) = val.get("solid").and_then(|s| s.get("color")) {
        return decode_pbir_literal(color_expr);
    }
    let Some(lit) = val
        .get("expr")
        .and_then(|e| e.get("Literal"))
        .and_then(|l| l.get("Value"))
        .and_then(Value::as_str)
    else {
        return val.clone();
    };
    if lit == "true" {
        return Value::Bool(true);
    }
    if lit == "false" {
        return Value::Bool(false);
    }
    if lit.len() >= 2 && lit.starts_with('\'') && lit.ends_with('\'') {
        return Value::String(lit[1..lit.len() - 1].to_owned());
    }
    let trimmed = lit.trim_end_matches(['D', 'L']);
    if let Ok(n) = trimmed.parse::<f64>()
        && n.is_finite()
    {
        return json!(n);
    }
    val.clone()
}

fn extract_number(val: &Value) -> Option<f64> {
    let decoded = decode_pbir_literal(val);
    decoded.as_f64()
}

fn decode_entry_config(kind: AnalyticsKindParam, entry: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(props) = entry.get("properties").and_then(Value::as_object) else {
        return out;
    };
    for (k, v) in props {
        let mut decoded = decode_pbir_literal(v);
        if kind == AnalyticsKindParam::Anomalies
            && k == "sensitivity"
            && let Some(n) = decoded.as_f64()
            && n.is_finite()
        {
            decoded = json!(n * 100.0);
        }
        out.insert(k.clone(), decoded);
    }
    out
}

fn validate_and_encode_config(
    kind: AnalyticsKindParam,
    config: &Map<String, Value>,
    is_new_entry: bool,
) -> Result<Map<String, Value>, OpError> {
    let mut working = config.clone();

    match kind {
        AnalyticsKindParam::Forecast => {
            if let Some(v) = working.get("forecastLength") {
                let n = extract_number(v).ok_or_else(|| {
                    OpError::invalid_params("forecastLength must be a finite number")
                })?;
                if !n.is_finite() || n < 1.0 || n > MAX_FORECAST_LENGTH {
                    return Err(OpError::invalid_params(format!(
                        "forecastLength must be between 1 and {MAX_FORECAST_LENGTH}"
                    )));
                }
            }
            if let Some(v) = working.get("ignoreLast") {
                let n = extract_number(v)
                    .ok_or_else(|| OpError::invalid_params("ignoreLast must be a finite number"))?;
                if !n.is_finite() || !(0.0..=MAX_IGNORE_LAST).contains(&n) {
                    return Err(OpError::invalid_params(format!(
                        "ignoreLast must be between 0 and {MAX_IGNORE_LAST}"
                    )));
                }
            }
            if let Some(v) = working.get("confidenceLevel") {
                let n = extract_number(v).ok_or_else(|| {
                    OpError::invalid_params("confidenceLevel must be a finite number")
                })?;
                if !n.is_finite() || n <= 0.0 || n >= 1.0 {
                    return Err(OpError::invalid_params(
                        "confidenceLevel must be strictly between 0 and 1 (e.g. 0.95)",
                    ));
                }
            } else if is_new_entry {
                working.insert(
                    "confidenceLevel".to_owned(),
                    json!(DEFAULT_CONFIDENCE_LEVEL),
                );
            }
        }
        AnalyticsKindParam::Anomalies => {
            if let Some(v) = working.get("sensitivity").cloned() {
                let n = extract_number(&v).ok_or_else(|| {
                    OpError::invalid_params("sensitivity must be a finite number")
                })?;
                if !n.is_finite() || !(0.0..=100.0).contains(&n) {
                    return Err(OpError::invalid_params(
                        "sensitivity must be between 0 and 100",
                    ));
                }
                // Desktop stores anomaly sensitivity as slider / 100.
                working.insert("sensitivity".to_owned(), json!(n / 100.0));
            }
        }
        AnalyticsKindParam::Percentile => {
            if let Some(v) = working.get("percentile") {
                let n = extract_number(v)
                    .ok_or_else(|| OpError::invalid_params("percentile must be a finite number"))?;
                if !n.is_finite() || !(0.0..=100.0).contains(&n) {
                    return Err(OpError::invalid_params(
                        "percentile must be between 0 and 100",
                    ));
                }
            }
        }
        _ => {}
    }

    let mut encoded = Map::new();
    for (k, v) in &working {
        encoded.insert(k.clone(), encode_pbir_scalar(v, is_color_key(k)));
    }
    Ok(encoded)
}

fn next_analytics_entry_id(visual: &Visual, kind: AnalyticsKindParam) -> String {
    let card = AnalyticsKind::from(kind).card_name();
    let existing: Vec<&str> = visual
        .objects
        .get(card)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|e| {
                    e.get("selector")
                        .and_then(|s| s.get("id"))
                        .and_then(Value::as_str)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut n = existing.len() + 1;
    loop {
        let candidate = format!("{}-{n}", kind.slug());
        if !existing.contains(&candidate.as_str()) {
            return candidate;
        }
        n += 1;
    }
}

// ---------------------------------------------------------------------------
// report.visual.analytics.list
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportVisualAnalyticsList;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualAnalyticsListParams {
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
pub struct AnalyticsLineOut {
    pub id: String,
    pub kind: AnalyticsKindParam,
    pub config: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsItemOut {
    pub id: String,
    pub config: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualAnalyticsListOut {
    pub supported_kinds: Vec<AnalyticsKindParam>,
    pub lines: Vec<AnalyticsLineOut>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_bars: Option<AnalyticsItemOut>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<AnalyticsItemOut>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anomalies: Option<AnalyticsItemOut>,
}

impl Command for ReportVisualAnalyticsList {
    type Params = VisualAnalyticsListParams;
    type Output = VisualAnalyticsListOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.analytics.list",
            title: "List Visual Analytics",
            summary: "Lists supported analytics features and configured reference lines, error bars, forecast, and anomaly detection for a visual.",
            category: Category::Inspect,
            mutates_document: false,
            examples: &[(
                "List analytics on a line chart",
                r#"{"docId": "d1", "visual": "v1"}"#,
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
        let (_ri, _page, visual) = resolve_page_and_visual(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let supported_kinds = supported_analytics_kinds(&visual.visual_type);
        let mut lines = Vec::new();
        let mut error_bars = None;
        let mut forecast = None;
        let mut anomalies = None;

        for &kind in AnalyticsKindParam::all() {
            let card = AnalyticsKind::from(kind).card_name();
            let Some(entries) = visual.objects.get(card).and_then(Value::as_array) else {
                continue;
            };
            for (idx, item) in entries.iter().enumerate() {
                let id = item
                    .get("selector")
                    .and_then(|s| s.get("id"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        if kind.is_singleton() {
                            "default".to_owned()
                        } else {
                            format!("{}-{}", kind.slug(), idx + 1)
                        }
                    });
                let config = decode_entry_config(kind, item);
                match kind {
                    AnalyticsKindParam::ErrorBars => {
                        if error_bars.is_none() {
                            error_bars = Some(AnalyticsItemOut { id, config });
                        }
                    }
                    AnalyticsKindParam::Forecast => {
                        if forecast.is_none() {
                            forecast = Some(AnalyticsItemOut { id, config });
                        }
                    }
                    AnalyticsKindParam::Anomalies => {
                        if anomalies.is_none() {
                            anomalies = Some(AnalyticsItemOut { id, config });
                        }
                    }
                    _ => {
                        lines.push(AnalyticsLineOut { id, kind, config });
                    }
                }
            }
        }

        Ok(VisualAnalyticsListOut {
            supported_kinds,
            lines,
            error_bars,
            forecast,
            anomalies,
        })
    }
}

// ---------------------------------------------------------------------------
// report.visual.analytics.upsert
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportVisualAnalyticsUpsert;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualAnalyticsUpsertParams {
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
    pub kind: AnalyticsKindParam,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub config: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualAnalyticsUpsertOut {
    pub changed: bool,
    pub revision: u64,
    pub dirty: bool,
    pub changed_object_ids: Vec<u64>,
    pub item_id: String,
}

impl Command for ReportVisualAnalyticsUpsert {
    type Params = VisualAnalyticsUpsertParams;
    type Output = VisualAnalyticsUpsertOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.analytics.upsert",
            title: "Upsert Visual Analytics",
            summary: "Creates or updates an analytics reference line, error bars, forecast, or anomaly detection configuration on a visual.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Add a forecast to a line chart",
                r#"{"docId": "d1", "visual": "v1", "kind": "forecast", "config": {"show": true, "forecastLength": 10, "confidenceLevel": 0.95}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page, visual) = resolve_page_and_visual(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let supported = supported_analytics_kinds(&visual.visual_type);
        if !supported.contains(&params.kind) {
            return Err(OpError::invalid_params(format!(
                "analytics kind {:?} is not supported for visual type '{}'",
                params.kind, visual.visual_type
            )));
        }

        let (entry_id, item_id) = match params.id {
            Some(id) => {
                if id.trim().is_empty() {
                    return Err(OpError::invalid_params("id must not be empty"));
                }
                if params.kind.is_singleton() && id == "default" {
                    (None, "default".to_owned())
                } else {
                    (Some(id.clone()), id)
                }
            }
            None if params.kind.is_singleton() => (None, "default".to_owned()),
            None => {
                let generated = next_analytics_entry_id(&visual, params.kind);
                (Some(generated.clone()), generated)
            }
        };

        let card = AnalyticsKind::from(params.kind).card_name();
        let is_new_entry = !visual
            .objects
            .get(card)
            .and_then(Value::as_array)
            .is_some_and(|arr| {
                arr.iter().any(|e| {
                    let sel_id = e
                        .get("selector")
                        .and_then(|s| s.get("id"))
                        .and_then(Value::as_str);
                    match entry_id.as_deref() {
                        Some(id) => sel_id == Some(id),
                        None => e.get("selector").is_none() || sel_id.is_none(),
                    }
                })
            });

        let encoded = validate_and_encode_config(params.kind, &params.config, is_new_entry)?;

        let cmd = SetVisualAnalytics {
            visual: visual.id,
            kind: params.kind.into(),
            entry_id,
            properties: Some(encoded),
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        let edit_out = DocumentEditOut::committed(ctx, &entry, &result);
        Ok(VisualAnalyticsUpsertOut {
            changed: edit_out.changed,
            revision: edit_out.revision,
            dirty: edit_out.dirty,
            changed_object_ids: edit_out.changed_object_ids,
            item_id,
        })
    }
}

// ---------------------------------------------------------------------------
// report.visual.analytics.delete
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ReportVisualAnalyticsDelete;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualAnalyticsDeleteParams {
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
    pub kind: AnalyticsKindParam,
    #[serde(default)]
    pub id: Option<String>,
}

impl Command for ReportVisualAnalyticsDelete {
    type Params = VisualAnalyticsDeleteParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "report.visual.analytics.delete",
            title: "Delete Visual Analytics",
            summary: "Removes an analytics reference line, error bars, forecast, or anomaly detection entry from a visual.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Delete a constant reference line",
                r#"{"docId": "d1", "visual": "v1", "kind": "constant", "id": "constant-1"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let (ri, page, visual) = resolve_page_and_visual(
            session,
            params.report.as_deref(),
            params.page.as_deref(),
            params.page_id,
            params.visual.as_deref(),
            params.visual_id,
        )?;

        let entry_id = match params.id {
            Some(id) => {
                if id.trim().is_empty() {
                    return Err(OpError::invalid_params("id must not be empty"));
                }
                if params.kind.is_singleton() && id == "default" {
                    None
                } else {
                    Some(id)
                }
            }
            None => None,
        };

        let cmd = SetVisualAnalytics {
            visual: visual.id,
            kind: params.kind.into(),
            entry_id,
            properties: None,
        };
        let result = session.execute_document_command(cmd).await?;
        let rep = resolve::report_at(session, ri)?;
        if let Some(pi) = rep.pages.iter().position(|p| p.id == page.id) {
            entry.canvas.invalidate_page_render((ri, pi));
        }
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_limits_and_confidence_default() {
        let mut cfg = Map::new();
        cfg.insert("forecastLength".to_owned(), json!(12));
        cfg.insert("ignoreLast".to_owned(), json!(2));
        let encoded = validate_and_encode_config(AnalyticsKindParam::Forecast, &cfg, true).unwrap();
        assert_eq!(
            decode_pbir_literal(encoded.get("confidenceLevel").unwrap()),
            json!(0.95)
        );
        assert_eq!(
            decode_pbir_literal(encoded.get("forecastLength").unwrap()),
            json!(12.0)
        );

        let mut bad_len = Map::new();
        bad_len.insert("forecastLength".to_owned(), json!(0));
        assert!(validate_and_encode_config(AnalyticsKindParam::Forecast, &bad_len, true).is_err());

        let mut bad_ignore = Map::new();
        bad_ignore.insert("ignoreLast".to_owned(), json!(501));
        assert!(
            validate_and_encode_config(AnalyticsKindParam::Forecast, &bad_ignore, true).is_err()
        );
    }

    #[test]
    fn anomaly_sensitivity_scales_by_100() {
        let mut cfg = Map::new();
        cfg.insert("sensitivity".to_owned(), json!(70));
        let encoded =
            validate_and_encode_config(AnalyticsKindParam::Anomalies, &cfg, true).unwrap();
        assert_eq!(
            decode_pbir_literal(encoded.get("sensitivity").unwrap()),
            json!(0.7)
        );

        let entry = json!({ "properties": encoded });
        let decoded = decode_entry_config(AnalyticsKindParam::Anomalies, &entry);
        assert_eq!(decoded.get("sensitivity"), Some(&json!(70.0)));
    }

    #[test]
    fn supported_kinds_by_visual_type() {
        let line = supported_analytics_kinds("lineChart");
        assert!(line.contains(&AnalyticsKindParam::Forecast));
        assert!(line.contains(&AnalyticsKindParam::Anomalies));
        let bar = supported_analytics_kinds("clusteredBarChart");
        assert!(bar.contains(&AnalyticsKindParam::Trend));
        assert!(!bar.contains(&AnalyticsKindParam::Forecast));
        assert!(supported_analytics_kinds("card").is_empty());
    }
}
