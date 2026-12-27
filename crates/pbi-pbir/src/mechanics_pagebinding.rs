//! Independently written pageBinding serializer (REIMPLEMENTED) applying the recorded omission rules.
//!
//! Incorporates `Open BI/spec 1/app/src/mechanics/pagebinding.rs` verbatim along with lossless
//! PBIR `pageBinding` and `visualTooltip` helpers for DashCraft authoring.

use indexmap::IndexMap;
use pbi_model::FieldExpr;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageType {
    Default,
    Drillthrough,
    Tooltip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub page_type: PageType,
    pub cross_report: bool,
    pub keep_all_filters: bool,
    pub fields: Vec<(String, String)>, // (parameter name, bound filter)
}

#[must_use]
pub fn serialize(b: &Binding) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), json!("Pod"));
    m.insert("type".into(), json!(format!("{:?}", b.page_type)));
    if !b.fields.is_empty() {
        let p: Vec<_> = b
            .fields
            .iter()
            .map(|(n, f)| json!({"name": n, "boundFilter": f}))
            .collect();
        m.insert("parameters".into(), json!(p));
    }
    if b.cross_report {
        m.insert("referenceScope".into(), json!("CrossReport"));
    }
    if !b.keep_all_filters {
        m.insert("acceptsFilterContext".into(), json!("None"));
    }
    Value::Object(m)
}

/// Tooltip pages accept all filters when linked; regular pages do not.
#[must_use]
pub fn accepts_all_filters_when_linked(t: PageType) -> bool {
    t == PageType::Tooltip
}

// ---------------------------------------------------------------------------
// Extended PBIR pageBinding & visualTooltip helpers for DashCraft
// ---------------------------------------------------------------------------

/// Default tooltip page dimensions in Power BI Desktop.
pub const TOOLTIP_DEFAULT_WIDTH: f64 = 320.0;
pub const TOOLTIP_DEFAULT_HEIGHT: f64 = 240.0;

/// One bound parameter inside `pageBinding.parameters[]`.
#[derive(Clone, Debug, PartialEq)]
pub struct BindingParameter {
    pub name: String,
    pub bound_filter: String,
    pub field: Option<FieldExpr>,
    pub as_aggregation: Option<bool>,
}

/// Builds a PBIR `pageBinding` JSON object following Power BI's exact omission rules
/// (via [`serialize`]), enriching `parameters[]` with `fieldExpr` and `asAggregation`
/// when supplied.
#[must_use]
pub fn serialize_page_binding(
    page_type: PageType,
    cross_report: bool,
    keep_all_filters: bool,
    params: &[BindingParameter],
    existing_name: Option<&str>,
) -> Value {
    let binding = Binding {
        page_type,
        cross_report,
        keep_all_filters,
        fields: params
            .iter()
            .map(|p| (p.name.clone(), p.bound_filter.clone()))
            .collect(),
    };
    let mut val = serialize(&binding);
    if let Some(obj) = val.as_object_mut() {
        if let Some(name) = existing_name.filter(|s| !s.is_empty()) {
            obj.insert("name".into(), json!(name));
        }
        if !params.is_empty() {
            let enriched: Vec<Value> = params
                .iter()
                .map(|p| {
                    let mut pm = Map::new();
                    pm.insert("name".into(), json!(p.name));
                    pm.insert("boundFilter".into(), json!(p.bound_filter));
                    if let Some(as_agg) = p.as_aggregation {
                        pm.insert("asAggregation".into(), json!(as_agg));
                    }
                    if let Some(field) = &p.field
                        && let Ok(fe) =
                            serde_json::to_value(crate::convert::field_expr_to_json(field))
                    {
                        pm.insert("fieldExpr".into(), fe);
                    }
                    Value::Object(pm)
                })
                .collect();
            obj.insert("parameters".into(), Value::Array(enriched));
        }
    }
    val
}

/// Visual tooltip mode (`visualContainerObjects.visualTooltip`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualTooltipMode {
    Default,
    ReportPage,
    Off,
}

/// Typed `visualTooltip` config preserving unknown style properties.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisualTooltipConfig {
    pub mode: Option<VisualTooltipMode>,
    pub tooltip_page: Option<String>,
    pub extra: IndexMap<String, Value>,
}

fn lit_str(s: &str) -> Value {
    json!({"expr": {"Literal": {"Value": format!("'{}'", s.replace('\'', "''"))}}})
}

fn lit_bool(b: bool) -> Value {
    json!({"expr": {"Literal": {"Value": if b { "true" } else { "false" }}}})
}

/// Reads `visualTooltip` from `visual.container_objects`.
#[must_use]
pub fn read_visual_tooltip(container_objects: &Value) -> Option<VisualTooltipConfig> {
    let props = crate::objects::entries(container_objects, "visualTooltip")
        .find(|(_, sel)| crate::objects::is_default_selector(*sel))
        .and_then(|(p, _)| p.as_object())?;

    let show =
        crate::objects::bool_property(container_objects, "visualTooltip", "show").unwrap_or(true);
    let kind = crate::objects::text_property(container_objects, "visualTooltip", "type");
    let section = crate::objects::text_property(container_objects, "visualTooltip", "section");

    let mode = if !show {
        Some(VisualTooltipMode::Off)
    } else {
        match kind.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("reportpage" | "canvas") => Some(VisualTooltipMode::ReportPage),
            Some("default") | None => Some(VisualTooltipMode::Default),
            _ => Some(VisualTooltipMode::Default),
        }
    };

    let mut extra = IndexMap::new();
    for (k, v) in props {
        if !matches!(k.as_str(), "show" | "type" | "section") {
            extra.insert(k.clone(), v.clone());
        }
    }

    Some(VisualTooltipConfig {
        mode,
        tooltip_page: section,
        extra,
    })
}

/// Builds the PBIR array value for `visualContainerObjects.visualTooltip`, preserving extra
/// style properties (`fontFamily`, `background`, etc.) and non-default selector entries.
#[must_use]
pub fn build_visual_tooltip_entries(
    mode: VisualTooltipMode,
    tooltip_page: Option<&str>,
    existing: Option<&Value>,
) -> Value {
    let mut props = Map::new();
    // Preserve extra properties from existing default entry if present.
    if let Some(arr) = existing.and_then(Value::as_array)
        && let Some(entry) = arr
            .iter()
            .find(|e| crate::objects::is_default_selector(e.get("selector")))
        && let Some(existing_props) = entry.get("properties").and_then(Value::as_object)
    {
        for (k, v) in existing_props {
            if !matches!(k.as_str(), "show" | "type" | "section") {
                props.insert(k.clone(), v.clone());
            }
        }
    }

    match mode {
        VisualTooltipMode::Off => {
            props.insert("show".into(), lit_bool(false));
        }
        VisualTooltipMode::Default => {
            props.insert("show".into(), lit_bool(true));
            props.insert("type".into(), lit_str("Default"));
        }
        VisualTooltipMode::ReportPage => {
            props.insert("show".into(), lit_bool(true));
            props.insert("type".into(), lit_str("ReportPage"));
            if let Some(page) = tooltip_page.map(str::trim).filter(|s| !s.is_empty()) {
                props.insert("section".into(), lit_str(page));
            }
        }
    }

    let mut entries = vec![json!({"properties": Value::Object(props)})];
    if let Some(arr) = existing.and_then(Value::as_array) {
        for entry in arr {
            if !crate::objects::is_default_selector(entry.get("selector")) {
                entries.push(entry.clone());
            }
        }
    }
    Value::Array(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omission_rules_match_powerbi() {
        let default_dt = serialize(&Binding {
            page_type: PageType::Drillthrough,
            cross_report: false,
            keep_all_filters: true,
            fields: vec![],
        });
        assert_eq!(default_dt["name"], "Pod");
        assert_eq!(default_dt["type"], "Drillthrough");
        assert!(default_dt.get("referenceScope").is_none());
        assert!(default_dt.get("acceptsFilterContext").is_none());
        assert!(default_dt.get("parameters").is_none());

        let custom_dt = serialize(&Binding {
            page_type: PageType::Drillthrough,
            cross_report: true,
            keep_all_filters: false,
            fields: vec![("Param_Cat".into(), "Filter_Cat".into())],
        });
        assert_eq!(custom_dt["referenceScope"], "CrossReport");
        assert_eq!(custom_dt["acceptsFilterContext"], "None");
        assert_eq!(custom_dt["parameters"][0]["name"], "Param_Cat");
        assert_eq!(custom_dt["parameters"][0]["boundFilter"], "Filter_Cat");

        assert!(accepts_all_filters_when_linked(PageType::Tooltip));
        assert!(!accepts_all_filters_when_linked(PageType::Default));
        assert!(!accepts_all_filters_when_linked(PageType::Drillthrough));
    }

    #[test]
    fn visual_tooltip_roundtrip_preserves_style() {
        let existing = json!({
            "visualTooltip": [{
                "properties": {
                    "show": {"expr": {"Literal": {"Value": "true"}}},
                    "type": {"expr": {"Literal": {"Value": "'Canvas'"}}},
                    "section": {"expr": {"Literal": {"Value": "'Tooltip1'"}}},
                    "fontSize": {"expr": {"Literal": {"Value": "11D"}}}
                }
            }]
        });
        let read = read_visual_tooltip(&existing).unwrap();
        assert_eq!(read.mode, Some(VisualTooltipMode::ReportPage));
        assert_eq!(read.tooltip_page.as_deref(), Some("Tooltip1"));
        assert!(read.extra.contains_key("fontSize"));

        let built = build_visual_tooltip_entries(
            VisualTooltipMode::ReportPage,
            Some("Tooltip2"),
            existing.get("visualTooltip"),
        );
        let reread = read_visual_tooltip(&json!({"visualTooltip": built})).unwrap();
        assert_eq!(reread.tooltip_page.as_deref(), Some("Tooltip2"));
        assert!(reread.extra.contains_key("fontSize"));
    }
}
