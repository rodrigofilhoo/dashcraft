//! Independently written action dispatcher (REIMPLEMENTED) following the recorded rules for visualLink.
//!
//! Incorporates `Open BI/spec 1/app/src/mechanics/actions.rs` verbatim along with lossless
//! PBIR `visualContainerObjects.visualLink` helpers for DashCraft authoring.

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionType {
    Back,
    Bookmark,
    Drillthrough,
    PageNavigation,
    Qna,
    WebUrl,
    ApplyAllSlicers,
    ClearAllSlicers,
}

pub const ALL: [ActionType; 8] = [
    ActionType::PageNavigation,
    ActionType::Bookmark,
    ActionType::Back,
    ActionType::Drillthrough,
    ActionType::WebUrl,
    ActionType::ApplyAllSlicers,
    ActionType::ClearAllSlicers,
    ActionType::Qna,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    View,
    Edit,
}

#[derive(Clone, Copy, Debug)]
pub struct Page<'a> {
    pub name: &'a str,
    pub display: &'a str,
    pub drillthrough_fields: usize,
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub kind: Option<ActionType>,
    pub target: String,
}

/// Whether a click runs the action: always in view mode, only with Ctrl in edit mode.
#[must_use]
pub fn click_runs_action(mode: Mode, ctrl: bool) -> bool {
    mode == Mode::View || ctrl
}

fn find<'a>(pages: &'a [Page<'a>], key: &str) -> Option<&'a Page<'a>> {
    pages
        .iter()
        .find(|p| p.name == key)
        .or_else(|| pages.iter().find(|p| p.display == key))
}

/// Returns a plain-words description of what the click does.
#[must_use]
pub fn dispatch(link: &Link, pages: &[Page<'_>]) -> String {
    let t = link.target.trim();
    match link.kind {
        None => "No action set".into(),
        Some(ActionType::Back) => "Go back to the previous page".into(),
        Some(ActionType::Bookmark) if t.is_empty() => "Nothing (no bookmark chosen)".into(),
        Some(ActionType::Bookmark) => format!("Apply bookmark '{t}'"),
        Some(ActionType::Qna) => "Open Q&A with this visual's filters".into(),
        Some(ActionType::WebUrl) if t.starts_with("http://") || t.starts_with("https://") => {
            format!("Open {t} in a new window")
        }
        Some(ActionType::WebUrl) => "Nothing (address not valid)".into(),
        Some(ActionType::PageNavigation) if t.is_empty() => "Nothing (no page chosen)".into(),
        Some(ActionType::PageNavigation) => match find(pages, t) {
            Some(p) => format!("Go to page '{}'", p.display),
            None => "Show 'page not found' message".into(),
        },
        Some(ActionType::Drillthrough) if t.is_empty() => "Nothing (no page chosen)".into(),
        Some(ActionType::Drillthrough) => match find(pages, t) {
            Some(p) if p.drillthrough_fields > 0 => format!("Drill through to '{}'", p.display),
            _ => format!("Show 'cannot drill through to {t}' message"),
        },
        Some(ActionType::ApplyAllSlicers) => "Apply all pending slicer changes".into(),
        Some(ActionType::ClearAllSlicers) => "Clear all slicers".into(),
    }
}

#[must_use]
pub fn to_visual_link_json(link: &Link) -> Value {
    let lit =
        |s: &str| json!({"expr": {"Literal": {"Value": format!("'{}'", s.replace('\'', "''"))}}});
    let mut props = Map::new();
    props.insert(
        "show".into(),
        json!({"expr": {"Literal": {"Value": "true"}}}),
    );
    if let Some(k) = link.kind {
        props.insert("type".into(), lit(&format!("{k:?}")));
        let key = match k {
            ActionType::Bookmark => Some("bookmark"),
            ActionType::PageNavigation => Some("navigationSection"),
            ActionType::Drillthrough => Some("drillthroughSection"),
            ActionType::WebUrl => Some("webUrl"),
            _ => None,
        };
        if let (Some(key), false) = (key, link.target.is_empty()) {
            props.insert(key.into(), lit(&link.target));
        }
    }
    json!({"visualLink": [{"properties": props}]})
}

// ---------------------------------------------------------------------------
// Lossless PBIR visualLink authoring helpers for DashCraft
// ---------------------------------------------------------------------------

/// Typed representation of a PBIR `visualContainerObjects.visualLink[0].properties` entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisualLinkConfig {
    pub enabled: bool,
    pub action_type: Option<ActionType>,
    pub target_page: Option<String>,
    pub bookmark_id: Option<String>,
    pub web_url: Option<String>,
    pub tooltip: Option<String>,
    /// Unknown properties preserved across edits (`enabledTooltip`, `disabledTooltip`, fx, ...).
    pub extra: IndexMap<String, Value>,
}

impl ActionType {
    /// Parses a PBIR or camelCase/PascalCase action type string.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let norm: String = s
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        Some(match norm.as_str() {
            "back" => Self::Back,
            "bookmark" => Self::Bookmark,
            "drillthrough" => Self::Drillthrough,
            "pagenavigation" | "page" => Self::PageNavigation,
            "qna" | "qanda" => Self::Qna,
            "weburl" | "url" => Self::WebUrl,
            "applyallslicers" => Self::ApplyAllSlicers,
            "clearallslicers" => Self::ClearAllSlicers,
            _ => return None,
        })
    }

    /// Power BI PBIR PascalCase literal string.
    #[must_use]
    pub fn as_pbir_str(self) -> &'static str {
        match self {
            Self::Back => "Back",
            Self::Bookmark => "Bookmark",
            Self::Drillthrough => "Drillthrough",
            Self::PageNavigation => "PageNavigation",
            Self::Qna => "Qna",
            Self::WebUrl => "WebUrl",
            Self::ApplyAllSlicers => "ApplyAllSlicers",
            Self::ClearAllSlicers => "ClearAllSlicers",
        }
    }
}

fn lit_str(s: &str) -> Value {
    json!({"expr": {"Literal": {"Value": format!("'{}'", s.replace('\'', "''"))}}})
}

fn lit_bool(b: bool) -> Value {
    json!({"expr": {"Literal": {"Value": if b { "true" } else { "false" }}}})
}

/// Reads a `VisualLinkConfig` from `visual.container_objects` (or `visual.objects`), preserving
/// any unknown properties in `extra`.
#[must_use]
pub fn read_visual_link(container_objects: &Value) -> Option<VisualLinkConfig> {
    let props = crate::objects::entries(container_objects, "visualLink")
        .find(|(_, sel)| crate::objects::is_default_selector(*sel))
        .and_then(|(p, _)| p.as_object())?;

    let enabled =
        crate::objects::bool_property(container_objects, "visualLink", "show").unwrap_or(true);
    let action_type = crate::objects::text_property(container_objects, "visualLink", "type")
        .and_then(|s| ActionType::parse(&s));
    let target_page = match action_type {
        Some(ActionType::Drillthrough) => {
            crate::objects::text_property(container_objects, "visualLink", "drillthroughSection")
        }
        _ => crate::objects::text_property(container_objects, "visualLink", "navigationSection")
            .or_else(|| {
                crate::objects::text_property(
                    container_objects,
                    "visualLink",
                    "drillthroughSection",
                )
            }),
    };
    let bookmark_id = crate::objects::text_property(container_objects, "visualLink", "bookmark");
    let web_url = crate::objects::text_property(container_objects, "visualLink", "webUrl");
    let tooltip = crate::objects::text_property(container_objects, "visualLink", "tooltip");

    let mut extra = IndexMap::new();
    for (k, v) in props {
        if !matches!(
            k.as_str(),
            "show"
                | "type"
                | "navigationSection"
                | "drillthroughSection"
                | "bookmark"
                | "webUrl"
                | "tooltip"
        ) {
            extra.insert(k.clone(), v.clone());
        }
    }

    Some(VisualLinkConfig {
        enabled,
        action_type,
        target_page,
        bookmark_id,
        web_url,
        tooltip,
        extra,
    })
}

/// Builds the PBIR array value for `visualContainerObjects.visualLink`, preserving any existing
/// extra properties and selector entries.
#[must_use]
pub fn build_visual_link_entries(cfg: &VisualLinkConfig, existing: Option<&Value>) -> Value {
    let target = match cfg.action_type {
        Some(ActionType::Bookmark) => cfg.bookmark_id.clone().unwrap_or_default(),
        Some(ActionType::PageNavigation | ActionType::Drillthrough) => {
            cfg.target_page.clone().unwrap_or_default()
        }
        Some(ActionType::WebUrl) => cfg.web_url.clone().unwrap_or_default(),
        _ => String::new(),
    };
    let link = Link {
        kind: cfg.action_type,
        target,
    };
    let mut base_props = to_visual_link_json(&link)
        .get("visualLink")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|e| e.get("properties"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    base_props.insert("show".to_owned(), lit_bool(cfg.enabled));
    if let Some(tip) = cfg.tooltip.as_deref().filter(|s| !s.is_empty()) {
        base_props.insert("tooltip".to_owned(), lit_str(tip));
    }
    for (k, v) in &cfg.extra {
        base_props.entry(k.clone()).or_insert_with(|| v.clone());
    }

    let mut entries = Vec::new();
    entries.push(json!({"properties": Value::Object(base_props)}));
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
    fn edit_and_view_click_gate() {
        assert!(click_runs_action(Mode::View, false));
        assert!(click_runs_action(Mode::View, true));
        assert!(!click_runs_action(Mode::Edit, false));
        assert!(click_runs_action(Mode::Edit, true));
    }

    #[test]
    fn visual_link_roundtrip_preserves_extra() {
        let existing = json!({
            "visualLink": [{
                "properties": {
                    "show": {"expr": {"Literal": {"Value": "true"}}},
                    "type": {"expr": {"Literal": {"Value": "'PageNavigation'"}}},
                    "navigationSection": {"expr": {"Literal": {"Value": "'ReportSection2'"}}},
                    "disabledTooltip": {"expr": {"Literal": {"Value": "'Wait'"}}}
                }
            }]
        });
        let mut cfg = read_visual_link(&existing).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.action_type, Some(ActionType::PageNavigation));
        assert_eq!(cfg.target_page.as_deref(), Some("ReportSection2"));
        assert!(cfg.extra.contains_key("disabledTooltip"));

        cfg.tooltip = Some("Go to details".into());
        let entries = build_visual_link_entries(&cfg, existing.get("visualLink"));
        let wrapped = json!({"visualLink": entries});
        let reread = read_visual_link(&wrapped).unwrap();
        assert_eq!(reread.tooltip.as_deref(), Some("Go to details"));
        assert!(reread.extra.contains_key("disabledTooltip"));
    }
}
