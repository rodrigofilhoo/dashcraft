//! Report visual clipboard payload and Format Painter merge engine.
//!
//! [`ClipboardPayload`] is the structured representation stored in
//! [`Workspace::clipboard`](crate::Workspace::clipboard) and mirrored as JSON
//! (`format: "dashcraft.visuals"`, `version: 1`) in the OS clipboard by the
//! desktop front end. [`merge_formatting`] implements Power BI Desktop's Format
//! Painter rules for both same-`visualType` and cross-`visualType` targets.

use std::collections::HashSet;

use pbi_model::{Visual, VisualInteraction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Envelope `format` marker for DashCraft visual clipboard payloads.
pub const CLIPBOARD_FORMAT: &str = "dashcraft.visuals";
/// Current schema version of [`ClipboardPayload`].
pub const CLIPBOARD_VERSION: u32 = 1;

/// Schema stand-in for [`VisualInteraction`] (`pbi-model` has no `schemars`
/// dependency).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisualInteractionSchema {
    pub source: String,
    pub target: String,
    pub kind: String,
}

/// Structured clipboard payload for copied or cut report visuals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardPayload {
    /// Always [`CLIPBOARD_FORMAT`] (`"dashcraft.visuals"`).
    pub format: String,
    /// Schema version ([`CLIPBOARD_VERSION`], currently `1`).
    pub version: u32,
    /// Document id (`d1`, …) the visuals were copied from.
    pub source_doc_id: String,
    /// Report display name the visuals were copied from.
    pub source_report: String,
    /// Internal page name the visuals were copied from.
    pub source_page: String,
    /// Number of consecutive pastes performed on the same source page.
    pub paste_count: u32,
    /// Copied visuals (in page order; groups include all nested members).
    #[schemars(with = "Vec<Value>")]
    pub visuals: Vec<Visual>,
    /// Internal `visualInteractions` whose `source` and `target` are both in
    /// `visuals`.
    #[schemars(with = "Vec<VisualInteractionSchema>")]
    pub interactions: Vec<VisualInteraction>,
    /// Optional raw `LegacyVisualContainerJson` entries when copied from a
    /// PBIR-Legacy / PBIX / PBIT layout, for legacy-to-legacy fidelity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_containers: Option<Vec<Value>>,
}

/// Merges `source`'s formatting onto `target` following Power BI Desktop's
/// Format Painter rules.
///
/// Returns `(objects, container_objects)` for `target`.
#[must_use]
pub fn merge_formatting(source: &Visual, target: &Visual) -> (Value, Value) {
    let objects = merge_objects(source, target);
    let container_objects =
        merge_container_objects(&source.container_objects, &target.container_objects);
    (objects, container_objects)
}

fn merge_container_objects(source: &Value, target: &Value) -> Value {
    let mut merged = object_map(source);
    let target_map = object_map(target);

    // Whole container objects that represent semantic/content bindings rather
    // than styling are never overwritten by Format Painter.
    for key in ["visualLink", "visualTooltip"] {
        merged.remove(key);
        if let Some(val) = target_map.get(key) {
            merged.insert(key.to_owned(), val.clone());
        }
    }

    // Specific text/accessibility properties preserved from the target.
    preserve_properties(&mut merged, &target_map, "title", &["text"]);
    preserve_properties(&mut merged, &target_map, "subTitle", &["text"]);
    preserve_properties(&mut merged, &target_map, "general", &["altText"]);

    normalize_object_map(merged)
}

fn merge_objects(source: &Visual, target: &Visual) -> Value {
    let src_type = canonical_visual_type(&source.visual_type);
    let dst_type = canonical_visual_type(&target.visual_type);
    let target_query_refs: HashSet<&str> = target
        .projections
        .iter()
        .map(|p| p.query_ref.as_str())
        .collect();

    let src_map = object_map(&source.objects);
    let dst_map = object_map(&target.objects);

    if src_type == dst_type {
        let mut merged = src_map;
        filter_metadata_selectors(&mut merged, &target_query_refs, false);

        match dst_type {
            "textbox" => preserve_properties(&mut merged, &dst_map, "general", &["paragraphs"]),
            "slicer" | "advancedSlicerVisual" | "listSlicer" | "textSlicer" => {
                preserve_properties(
                    &mut merged,
                    &dst_map,
                    "general",
                    &["filter", "isInvertedSelectionMode"],
                );
            }
            "actionButton" | "shape" | "pageNavigator" | "bookmarkNavigator" => {
                preserve_properties(&mut merged, &dst_map, "text", &["text"]);
            }
            "image" => {
                preserve_properties(&mut merged, &dst_map, "image", &["sourceFile"]);
                preserve_properties(&mut merged, &dst_map, "general", &["imageUrl"]);
            }
            _ => {}
        }

        // Preserve any property flagged as suppressFormatPainterCopy in the catalog.
        let mut suppressed: Vec<(String, String)> = Vec::new();
        for (card, entries) in &merged {
            if let Some(arr) = entries.as_array() {
                for entry in arr {
                    if let Some(props) = entry.get("properties").and_then(Value::as_object) {
                        for prop in props.keys() {
                            if pbi_render::format_catalog::is_format_painter_suppressed(
                                dst_type, card, prop,
                            ) {
                                suppressed.push((card.clone(), prop.clone()));
                            }
                        }
                    }
                }
            }
        }
        for (card, prop) in suppressed {
            preserve_properties(&mut merged, &dst_map, &card, &[prop.as_str()]);
        }

        return normalize_object_map(merged);
    }

    // Cross-visualType: transfer only object families supported by both types.
    let src_families = supported_families(src_type);
    let dst_families = supported_families(dst_type);
    let mut merged = dst_map.clone();

    for family in dst_families {
        if !src_families.contains(family) {
            continue;
        }
        merged.remove(*family);
        if let Some(val) = src_map.get(*family)
            && let Some(entries) = val.as_array()
        {
            let is_data_point = *family == "dataPoint";
            let filtered: Vec<Value> = entries
                .iter()
                .filter(|entry| entry_allowed_cross_type(entry, &target_query_refs, is_data_point))
                .cloned()
                .collect();
            if !filtered.is_empty() {
                merged.insert((*family).to_owned(), Value::Array(filtered));
            }
        }
        if *family == "text" {
            preserve_properties(&mut merged, &dst_map, "text", &["text"]);
        }
    }

    normalize_object_map(merged)
}

fn canonical_visual_type(visual_type: &str) -> &str {
    match visual_type {
        "basicShape" => "shape",
        "table" => "tableEx",
        "matrix" => "pivotTable",
        other => other,
    }
}

fn supported_families(visual_type: &str) -> &'static [&'static str] {
    match visual_type {
        "clusteredBarChart"
        | "barChart"
        | "stackedBarChart"
        | "hundredPercentStackedBarChart"
        | "clusteredColumnChart"
        | "columnChart"
        | "stackedColumnChart"
        | "hundredPercentStackedColumnChart" => &[
            "legend",
            "categoryAxis",
            "valueAxis",
            "labels",
            "dataPoint",
            "plotArea",
            "zoom",
        ],
        "lineChart" | "areaChart" | "stackedAreaChart" => &[
            "legend",
            "categoryAxis",
            "valueAxis",
            "labels",
            "dataPoint",
            "plotArea",
            "lineStyles",
            "zoom",
        ],
        "lineClusteredColumnComboChart" | "lineStackedColumnComboChart" => &[
            "legend",
            "categoryAxis",
            "valueAxis",
            "y2Axis",
            "labels",
            "dataPoint",
            "plotArea",
            "lineStyles",
            "zoom",
        ],
        "scatterChart" => &[
            "legend",
            "categoryAxis",
            "valueAxis",
            "labels",
            "dataPoint",
            "plotArea",
            "lineStyles",
            "bubbles",
            "categoryLabels",
            "zoom",
        ],
        "waterfallChart" => &[
            "legend",
            "categoryAxis",
            "valueAxis",
            "labels",
            "dataPoint",
            "plotArea",
            "sentimentColors",
            "breakdown",
            "zoom",
        ],
        "pieChart" | "donutChart" => &["legend", "labels", "dataPoint", "slices"],
        "treemap" => &["legend", "labels", "dataPoint"],
        "funnel" => &[
            "labels",
            "dataPoint",
            "categoryLabels",
            "fillPoint",
            "percentBarLabel",
        ],
        "gauge" => &["labels", "dataPoint", "axis", "calloutValue", "targetLabel"],
        "tableEx" => &[
            "grid",
            "columnHeaders",
            "values",
            "total",
            "columnFormatting",
            "stylePreset",
        ],
        "pivotTable" => &[
            "grid",
            "columnHeaders",
            "rowHeaders",
            "values",
            "total",
            "subTotals",
            "columnFormatting",
            "stylePreset",
        ],
        "cardVisual" => &["layout", "value", "label", "outline", "accentBar"],
        "card" | "multiRowCard" | "kpi" => &["labels", "categoryLabels"],
        "slicer" | "advancedSlicerVisual" | "listSlicer" | "textSlicer" => &[
            "header",
            "items",
            "selection",
            "slider",
            "data",
            "layout",
            "fill",
            "outline",
        ],
        "shape" | "actionButton" | "pageNavigator" | "bookmarkNavigator" => {
            &["shape", "fill", "outline", "text", "icon", "rotation"]
        }
        _ => &[],
    }
}

fn object_map(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn normalize_object_map(mut map: Map<String, Value>) -> Value {
    map.retain(|_, v| {
        if let Some(arr) = v.as_array_mut() {
            arr.retain(|entry| {
                entry
                    .get("properties")
                    .and_then(Value::as_object)
                    .is_some_and(|props| !props.is_empty())
            });
            !arr.is_empty()
        } else {
            !v.is_null()
        }
    });
    if map.is_empty() {
        Value::Null
    } else {
        Value::Object(map)
    }
}

fn same_selector(a: Option<&Value>, b: Option<&Value>) -> bool {
    (is_default_selector(a) && is_default_selector(b)) || a == b
}

fn is_default_selector(selector: Option<&Value>) -> bool {
    match selector {
        None => true,
        Some(Value::Object(map)) => {
            map.is_empty() || map.get("id").and_then(Value::as_str) == Some("default")
        }
        _ => false,
    }
}

fn is_wildcard_selector(selector: Option<&Value>) -> bool {
    let Some(data) = selector
        .and_then(|s| s.get("data"))
        .and_then(Value::as_array)
    else {
        return false;
    };
    !data.is_empty()
        && data
            .iter()
            .all(|item| item.get("dataViewWildcard").is_some())
}

fn has_scope_id_selector(selector: Option<&Value>) -> bool {
    selector
        .and_then(|s| s.get("data"))
        .and_then(Value::as_array)
        .is_some_and(|data| data.iter().any(|item| item.get("scopeId").is_some()))
}

fn selector_metadata(selector: Option<&Value>) -> Option<&str> {
    selector
        .and_then(|s| s.get("metadata"))
        .and_then(Value::as_str)
}

fn filter_metadata_selectors(
    map: &mut Map<String, Value>,
    target_query_refs: &HashSet<&str>,
    drop_scope_ids: bool,
) {
    for val in map.values_mut() {
        if let Some(arr) = val.as_array_mut() {
            arr.retain(|entry| {
                let selector = entry.get("selector");
                if drop_scope_ids && has_scope_id_selector(selector) {
                    return false;
                }
                selector_metadata(selector).is_none_or(|meta| target_query_refs.contains(meta))
            });
        }
    }
}

fn entry_allowed_cross_type(
    entry: &Value,
    target_query_refs: &HashSet<&str>,
    is_data_point: bool,
) -> bool {
    let selector = entry.get("selector");
    if let Some(meta) = selector_metadata(selector)
        && !target_query_refs.contains(meta)
    {
        return false;
    }
    if has_scope_id_selector(selector) {
        return false;
    }
    if is_data_point {
        return is_default_selector(selector)
            || is_wildcard_selector(selector)
            || (selector_metadata(selector).is_some()
                && selector.and_then(|s| s.get("data")).is_none());
    }
    true
}

/// Strips `props` from `merged[key]` and restores any matching `props` from
/// `target_map[key]` (per selector).
fn preserve_properties(
    merged: &mut Map<String, Value>,
    target_map: &Map<String, Value>,
    key: &str,
    props: &[&str],
) {
    if let Some(Value::Array(entries)) = merged.get_mut(key) {
        for entry in entries.iter_mut() {
            if let Some(prop_map) = entry.get_mut("properties").and_then(Value::as_object_mut) {
                for prop in props {
                    prop_map.remove(*prop);
                }
            }
        }
        entries.retain(|e| {
            e.get("properties")
                .and_then(Value::as_object)
                .is_some_and(|p| !p.is_empty())
        });
        if entries.is_empty() {
            merged.remove(key);
        }
    }

    let Some(Value::Array(target_entries)) = target_map.get(key) else {
        return;
    };
    for target_entry in target_entries {
        let Some(target_props) = target_entry.get("properties").and_then(Value::as_object) else {
            continue;
        };
        let preserved: Vec<(&String, &Value)> = target_props
            .iter()
            .filter(|(k, _)| props.contains(&k.as_str()))
            .collect();
        if preserved.is_empty() {
            continue;
        }
        let target_selector = target_entry.get("selector");
        let arr = merged
            .entry(key.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        let Some(entries) = arr.as_array_mut() else {
            continue;
        };
        if let Some(existing) = entries
            .iter_mut()
            .find(|e| same_selector(e.get("selector"), target_selector))
        {
            if let Some(prop_map) = existing
                .as_object_mut()
                .and_then(|obj| obj.get_mut("properties"))
                .and_then(Value::as_object_mut)
            {
                for (k, v) in preserved {
                    prop_map.insert(k.clone(), v.clone());
                }
            }
        } else {
            let mut prop_map = Map::new();
            for (k, v) in preserved {
                prop_map.insert(k.clone(), v.clone());
            }
            let mut new_entry = Map::new();
            new_entry.insert("properties".to_owned(), Value::Object(prop_map));
            if let Some(sel) = target_selector {
                new_entry.insert("selector".to_owned(), sel.clone());
            }
            entries.push(Value::Object(new_entry));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbi_model::{FieldExpr, Projection};
    use serde_json::json;

    fn visual(visual_type: &str, objects: Value, container_objects: Value) -> Visual {
        Visual {
            name: "v".into(),
            visual_type: visual_type.into(),
            objects,
            container_objects,
            ..Visual::default()
        }
    }

    fn proj(query_ref: &str) -> Projection {
        Projection {
            role: "Y".into(),
            field: FieldExpr::measure("Orders", query_ref),
            query_ref: query_ref.into(),
            ..Projection::default()
        }
    }

    #[test]
    fn container_objects_preserve_title_subtitle_link_tooltip_and_alt_text() {
        let src = visual(
            "cardVisual",
            Value::Null,
            json!({
                "title": [{"properties": {
                    "show": {"expr": {"Literal": {"Value": "true"}}},
                    "text": {"expr": {"Literal": {"Value": "'Source Title'"}}},
                    "fontColor": {"solid": {"color": {"expr": {"Literal": {"Value": "'#111111'"}}}}}
                }}],
                "subTitle": [{"properties": {
                    "show": {"expr": {"Literal": {"Value": "true"}}},
                    "text": {"expr": {"Literal": {"Value": "'Source Sub'"}}}
                }}],
                "background": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}],
                "visualLink": [{"properties": {"type": {"expr": {"Literal": {"Value": "'PageNavigation'"}}}}}],
                "visualTooltip": [{"properties": {"section": {"expr": {"Literal": {"Value": "'Tip'"}}}}}],
                "general": [{"properties": {
                    "altText": {"expr": {"Literal": {"Value": "'Source alt'"}}},
                    "keepLayerOrder": {"expr": {"Literal": {"Value": "true"}}}
                }}]
            }),
        );
        let dst = visual(
            "clusteredBarChart",
            Value::Null,
            json!({
                "title": [{"properties": {
                    "text": {"expr": {"Literal": {"Value": "'Target Title'"}}}
                }}],
                "subTitle": [{"properties": {
                    "text": {"expr": {"Literal": {"Value": "'Target Sub'"}}}
                }}],
                "border": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}],
                "visualLink": [{"properties": {"type": {"expr": {"Literal": {"Value": "'Back'"}}}}}],
                "visualTooltip": [{"properties": {"section": {"expr": {"Literal": {"Value": "'TargetTip'"}}}}}],
                "general": [{"properties": {
                    "altText": {"expr": {"Literal": {"Value": "'Target alt'"}}}
                }}]
            }),
        );

        let (_, co) = merge_formatting(&src, &dst);
        assert_eq!(
            co["title"][0]["properties"]["text"],
            json!({"expr": {"Literal": {"Value": "'Target Title'"}}})
        );
        assert_eq!(
            co["title"][0]["properties"]["fontColor"],
            json!({"solid": {"color": {"expr": {"Literal": {"Value": "'#111111'"}}}}})
        );
        assert_eq!(
            co["subTitle"][0]["properties"]["text"],
            json!({"expr": {"Literal": {"Value": "'Target Sub'"}}})
        );
        assert_eq!(
            co["visualLink"][0]["properties"]["type"],
            json!({"expr": {"Literal": {"Value": "'Back'"}}})
        );
        assert_eq!(
            co["visualTooltip"][0]["properties"]["section"],
            json!({"expr": {"Literal": {"Value": "'TargetTip'"}}})
        );
        assert_eq!(
            co["general"][0]["properties"]["altText"],
            json!({"expr": {"Literal": {"Value": "'Target alt'"}}})
        );
        assert_eq!(
            co["general"][0]["properties"]["keepLayerOrder"],
            json!({"expr": {"Literal": {"Value": "true"}}})
        );
        assert!(co.get("background").is_some());
        assert!(co.get("border").is_none());
    }

    #[test]
    fn same_type_preserves_textbox_slicer_button_and_filters_missing_metadata() {
        let src_tb = visual(
            "textbox",
            json!({"general": [{"properties": {"paragraphs": [{"textRuns": [{"value": "Src"}]}], "keep": true}}]}),
            Value::Null,
        );
        let dst_tb = visual(
            "textbox",
            json!({"general": [{"properties": {"paragraphs": [{"textRuns": [{"value": "Dst"}]}]}}]}),
            Value::Null,
        );
        let (tb_obj, _) = merge_formatting(&src_tb, &dst_tb);
        assert_eq!(
            tb_obj["general"][0]["properties"]["paragraphs"][0]["textRuns"][0]["value"],
            "Dst"
        );
        assert_eq!(tb_obj["general"][0]["properties"]["keep"], true);

        let src_sl = visual(
            "slicer",
            json!({
                "general": [{"properties": {
                    "filter": {"filter": {"Where": []}},
                    "isInvertedSelectionMode": {"expr": {"Literal": {"Value": "true"}}},
                    "orientation": {"expr": {"Literal": {"Value": "0D"}}}
                }}],
                "items": [{"properties": {"fontSize": {"expr": {"Literal": {"Value": "12D"}}}}}]
            }),
            Value::Null,
        );
        let dst_sl = visual(
            "slicer",
            json!({"general": [{"properties": {"filter": {"filter": {"Where": ["dst"]}}}}]}),
            Value::Null,
        );
        let (sl_obj, _) = merge_formatting(&src_sl, &dst_sl);
        assert_eq!(
            sl_obj["general"][0]["properties"]["filter"],
            json!({"filter": {"Where": ["dst"]}})
        );
        assert!(
            sl_obj["general"][0]["properties"]
                .get("isInvertedSelectionMode")
                .is_none()
        );
        assert_eq!(
            sl_obj["general"][0]["properties"]["orientation"],
            json!({"expr": {"Literal": {"Value": "0D"}}})
        );
        assert!(sl_obj.get("items").is_some());

        let src_btn = visual(
            "actionButton",
            json!({"text": [{"properties": {
                "text": {"expr": {"Literal": {"Value": "'Src Btn'"}}},
                "fontSize": {"expr": {"Literal": {"Value": "14D"}}}
            }}]}),
            Value::Null,
        );
        let dst_btn = visual(
            "actionButton",
            json!({"text": [{"properties": {
                "text": {"expr": {"Literal": {"Value": "'Dst Btn'"}}}
            }}]}),
            Value::Null,
        );
        let (btn_obj, _) = merge_formatting(&src_btn, &dst_btn);
        assert_eq!(
            btn_obj["text"][0]["properties"]["text"],
            json!({"expr": {"Literal": {"Value": "'Dst Btn'"}}})
        );
        assert_eq!(
            btn_obj["text"][0]["properties"]["fontSize"],
            json!({"expr": {"Literal": {"Value": "14D"}}})
        );

        let src_chart = visual(
            "clusteredBarChart",
            json!({
                "dataPoint": [
                    {"properties": {"defaultColor": {"solid": {"color": "#111"}}}},
                    {"properties": {"fill": {"solid": {"color": "#222"}}}, "selector": {"metadata": "Orders.Sales"}},
                    {"properties": {"fill": {"solid": {"color": "#333"}}}, "selector": {"metadata": "Orders.Missing"}}
                ]
            }),
            Value::Null,
        );
        let mut dst_chart = visual("clusteredBarChart", Value::Null, Value::Null);
        dst_chart.projections = vec![proj("Orders.Sales")];
        let (chart_obj, _) = merge_formatting(&src_chart, &dst_chart);
        let dp = chart_obj["dataPoint"].as_array().unwrap();
        assert_eq!(dp.len(), 2);
        assert_eq!(dp[1]["selector"]["metadata"], "Orders.Sales");
    }

    #[test]
    fn cross_visual_type_transfers_compatible_families_and_drops_scope_ids() {
        let src = visual(
            "clusteredBarChart",
            json!({
                "legend": [{"properties": {"show": {"expr": {"Literal": {"Value": "false"}}}}}],
                "categoryAxis": [{"properties": {"show": {"expr": {"Literal": {"Value": "false"}}}}}],
                "labels": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}],
                "dataPoint": [
                    {"properties": {"defaultColor": {"solid": {"color": "#ABCDEF"}}}},
                    {"properties": {"fill": {"solid": {"color": "#FF0000"}}}, "selector": {"data": [{"scopeId": {"Comparison": {}}}]}}
                ],
                "plotArea": [{"properties": {"transparency": {"expr": {"Literal": {"Value": "20L"}}}}}]
            }),
            Value::Null,
        );
        let dst = visual(
            "pieChart",
            json!({
                "slices": [{"properties": {"innerRadiusRatio": {"expr": {"Literal": {"Value": "50L"}}}}}]
            }),
            Value::Null,
        );
        let (obj, _) = merge_formatting(&src, &dst);
        // Compatible with pieChart: legend, labels, default dataPoint.
        assert!(obj.get("legend").is_some());
        assert!(obj.get("labels").is_some());
        let dp = obj["dataPoint"].as_array().unwrap();
        assert_eq!(dp.len(), 1);
        assert_eq!(
            dp[0]["properties"]["defaultColor"]["solid"]["color"],
            "#ABCDEF"
        );
        // Incompatible with pieChart: categoryAxis, plotArea are not copied; slices is kept.
        assert!(obj.get("categoryAxis").is_none());
        assert!(obj.get("plotArea").is_none());
        assert!(obj.get("slices").is_some());
    }
}
