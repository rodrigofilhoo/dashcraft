//! Lossless PBIR `objects.general[0].properties.paragraphs` helpers for rich textboxes,
//! including styled text runs, hyperlinks, lists, and dynamic DAX value runs.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Text style on a textbox run (`textStyle`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextRunStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_decoration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Unknown style keys preserved losslessly.
    #[serde(skip)]
    pub extra: IndexMap<String, Value>,
}

/// One run inside a textbox paragraph (`textRuns[]`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextRunSpec {
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_style: Option<TextRunStyle>,
    /// Optional dynamic DAX expression (for `+ Value` dynamic runs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dax_expression: Option<String>,
    /// Optional display format string for dynamic DAX value runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format_string: Option<String>,
    /// Unknown run keys (`valueDefinition`, `cases`, mention metadata, ...) preserved losslessly.
    #[serde(skip)]
    pub extra: IndexMap<String, Value>,
}

/// One paragraph inside a textbox (`paragraphs[]`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextParagraphSpec {
    pub text_runs: Vec<TextRunSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizontal_text_alignment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent_level: Option<u32>,
    /// Unknown paragraph keys preserved losslessly.
    #[serde(skip)]
    pub extra: IndexMap<String, Value>,
}

/// Serializes paragraphs to the PBIR JSON array stored at
/// `visual.objects.general[0].properties.paragraphs`.
#[must_use]
pub fn paragraphs_to_json(paragraphs: &[TextParagraphSpec]) -> Value {
    Value::Array(paragraphs.iter().map(paragraph_to_json).collect())
}

fn paragraph_to_json(p: &TextParagraphSpec) -> Value {
    let mut obj = Map::new();
    obj.insert(
        "textRuns".into(),
        Value::Array(p.text_runs.iter().map(run_to_json).collect()),
    );
    if let Some(align) = p
        .horizontal_text_alignment
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        obj.insert(
            "horizontalTextAlignment".into(),
            Value::String(align.to_owned()),
        );
    }
    if let Some(list) = p.list_type.as_deref().filter(|s| !s.is_empty()) {
        obj.insert("listType".into(), Value::String(list.to_owned()));
    }
    if let Some(indent) = p.indent_level.filter(|&n| n > 0) {
        obj.insert("indentLevel".into(), Value::Number(indent.into()));
    }
    for (k, v) in &p.extra {
        obj.entry(k.clone()).or_insert_with(|| v.clone());
    }
    Value::Object(obj)
}

fn run_to_json(r: &TextRunSpec) -> Value {
    let mut obj = Map::new();
    obj.insert("value".into(), Value::String(r.value.clone()));
    if let Some(url) = r.url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        obj.insert("url".into(), Value::String(url.to_owned()));
    }
    if let Some(dax) = r
        .dax_expression
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let mut def = Map::new();
        def.insert("daxExpression".into(), Value::String(dax.to_owned()));
        if let Some(fmt) = r
            .format_string
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            def.insert("formatString".into(), Value::String(fmt.to_owned()));
        }
        obj.insert("valueDefinition".into(), Value::Object(def));
    }
    if let Some(ts) = &r.text_style {
        let style_val = style_to_json(ts);
        if style_val.as_object().is_some_and(|m| !m.is_empty()) {
            obj.insert("textStyle".into(), style_val);
        }
    }
    for (k, v) in &r.extra {
        obj.entry(k.clone()).or_insert_with(|| v.clone());
    }
    Value::Object(obj)
}

fn style_to_json(s: &TextRunStyle) -> Value {
    let mut obj = Map::new();
    let mut put = |k: &str, v: &Option<String>| {
        if let Some(text) = v.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            obj.insert(k.to_owned(), Value::String(text.to_owned()));
        }
    };
    put("fontFamily", &s.font_family);
    put("fontSize", &s.font_size);
    put("fontWeight", &s.font_weight);
    put("fontStyle", &s.font_style);
    put("textDecoration", &s.text_decoration);
    put("color", &s.color);
    for (k, v) in &s.extra {
        obj.entry(k.clone()).or_insert_with(|| v.clone());
    }
    Value::Object(obj)
}

/// Parses `visual.objects.general[0].properties.paragraphs` into typed [`TextParagraphSpec`]s,
/// preserving unknown fields in `extra`.
#[must_use]
pub fn paragraphs_from_objects(objects: &Value) -> Vec<TextParagraphSpec> {
    let Some(list) =
        crate::objects::property(objects, "general", "paragraphs").and_then(Value::as_array)
    else {
        return Vec::new();
    };
    list.iter().filter_map(paragraph_from_json).collect()
}

fn paragraph_from_json(val: &Value) -> Option<TextParagraphSpec> {
    let obj = val.as_object()?;
    let text_runs = obj
        .get("textRuns")
        .and_then(Value::as_array)
        .map(|runs| runs.iter().filter_map(run_from_json).collect())
        .unwrap_or_default();
    let horizontal_text_alignment = obj
        .get("horizontalTextAlignment")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let list_type = obj
        .get("listType")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let indent_level = obj
        .get("indentLevel")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());

    let mut extra = IndexMap::new();
    for (k, v) in obj {
        if !matches!(
            k.as_str(),
            "textRuns" | "horizontalTextAlignment" | "listType" | "indentLevel"
        ) {
            extra.insert(k.clone(), v.clone());
        }
    }

    Some(TextParagraphSpec {
        text_runs,
        horizontal_text_alignment,
        list_type,
        indent_level,
        extra,
    })
}

fn run_from_json(val: &Value) -> Option<TextRunSpec> {
    let obj = val.as_object()?;
    let value = match obj.get("value") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        None if obj.get("valueDefinition").is_some() => String::new(),
        _ => return None,
    };
    let url = obj.get("url").and_then(Value::as_str).map(str::to_owned);
    let text_style = obj.get("textStyle").and_then(style_from_json);
    let dax_expression = obj
        .get("valueDefinition")
        .and_then(|d| d.get("daxExpression"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let format_string = obj
        .get("valueDefinition")
        .and_then(|d| d.get("formatString"))
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut extra = IndexMap::new();
    for (k, v) in obj {
        if matches!(k.as_str(), "value" | "url" | "textStyle") {
            continue;
        }
        if k == "valueDefinition" && dax_expression.is_some() {
            continue;
        }
        extra.insert(k.clone(), v.clone());
    }

    Some(TextRunSpec {
        value,
        url,
        text_style,
        dax_expression,
        format_string,
        extra,
    })
}

fn style_from_json(val: &Value) -> Option<TextRunStyle> {
    let obj = val.as_object()?;
    let get = |k: &str| obj.get(k).and_then(Value::as_str).map(str::to_owned);
    let mut extra = IndexMap::new();
    for (k, v) in obj {
        if !matches!(
            k.as_str(),
            "fontFamily" | "fontSize" | "fontWeight" | "fontStyle" | "textDecoration" | "color"
        ) {
            extra.insert(k.clone(), v.clone());
        }
    }
    Some(TextRunStyle {
        font_family: get("fontFamily"),
        font_size: get("fontSize"),
        font_weight: get("fontWeight"),
        font_style: get("fontStyle"),
        text_decoration: get("textDecoration"),
        color: get("color"),
        extra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paragraphs_roundtrip_preserves_dynamic_and_extra() {
        let objects = json!({
            "general": [{
                "properties": {
                    "paragraphs": [{
                        "textRuns": [
                            {
                                "value": "Total: ",
                                "textStyle": {
                                    "fontWeight": "bold",
                                    "fontSize": "14pt",
                                    "customProp": 1
                                }
                            },
                            {
                                "value": "",
                                "valueDefinition": {
                                    "daxExpression": "[Total Sales]",
                                    "formatString": "$#,##0"
                                }
                            }
                        ],
                        "horizontalTextAlignment": "center",
                        "listType": "bullet",
                        "unknownParaKey": true
                    }]
                }
            }]
        });
        let parsed = paragraphs_from_objects(&objects);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].text_runs.len(), 2);
        assert_eq!(
            parsed[0].text_runs[1].dax_expression.as_deref(),
            Some("[Total Sales]")
        );
        assert_eq!(
            parsed[0].text_runs[1].format_string.as_deref(),
            Some("$#,##0")
        );
        assert!(parsed[0].extra.contains_key("unknownParaKey"));

        let out = paragraphs_to_json(&parsed);
        assert_eq!(out[0]["horizontalTextAlignment"], "center");
        assert_eq!(out[0]["unknownParaKey"], true);
        assert_eq!(out[0]["textRuns"][0]["textStyle"]["customProp"], 1);
        assert_eq!(
            out[0]["textRuns"][1]["valueDefinition"]["daxExpression"],
            "[Total Sales]"
        );
    }
}
