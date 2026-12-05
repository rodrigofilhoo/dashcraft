//! Built-in Power BI report themes: base theme `CY26SU08` (41 colors +
//! `textClasses` + `visualStyleTargets`) and the 23 built-in report themes.

use serde::Serialize;
use serde_json::{Map, Value, json};

#[path = "themes_builtin_data.rs"]
mod data;

pub use data::{BASE_THEME_CY26SU08, BUILT_IN_THEMES};

/// One `textClasses` entry in the base theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextClassDef {
    pub name: &'static str,
    pub font_size: u16,
    pub font_face: &'static str,
    pub color: &'static str,
}

/// The `CY26SU08` base theme definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseThemeDef {
    pub name: &'static str,
    pub data_colors: &'static [&'static str],
    pub foreground: &'static str,
    pub foreground_neutral_secondary: &'static str,
    pub foreground_neutral_tertiary: &'static str,
    pub background: &'static str,
    pub background_light: &'static str,
    pub background_neutral: &'static str,
    pub table_accent: &'static str,
    pub good: &'static str,
    pub neutral: &'static str,
    pub bad: &'static str,
    pub maximum: &'static str,
    pub center: &'static str,
    pub minimum: &'static str,
    pub null_color: &'static str,
    pub hyperlink: &'static str,
    pub text_classes: &'static [TextClassDef],
    pub visual_style_targets: &'static [&'static str],
}

impl BaseThemeDef {
    /// Converts the base theme to a Power BI `ThemeJson` JSON value.
    pub fn to_theme_json(&self) -> Value {
        let mut text_classes = Map::new();
        for tc in self.text_classes {
            text_classes.insert(
                tc.name.to_owned(),
                json!({
                    "fontSize": tc.font_size,
                    "fontFace": tc.font_face,
                    "color": tc.color,
                }),
            );
        }
        json!({
            "name": self.name,
            "dataColors": self.data_colors,
            "foreground": self.foreground,
            "foregroundNeutralSecondary": self.foreground_neutral_secondary,
            "foregroundNeutralTertiary": self.foreground_neutral_tertiary,
            "background": self.background,
            "backgroundLight": self.background_light,
            "backgroundNeutral": self.background_neutral,
            "tableAccent": self.table_accent,
            "good": self.good,
            "neutral": self.neutral,
            "bad": self.bad,
            "maximum": self.maximum,
            "center": self.center,
            "minimum": self.minimum,
            "null": self.null_color,
            "hyperlink": self.hyperlink,
            "textClasses": Value::Object(text_classes),
        })
    }
}

/// One of the 23 built-in Power BI report themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltInThemeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub raw_name: &'static str,
    pub file: &'static str,
    pub data_colors: &'static [&'static str],
    pub background: Option<&'static str>,
    pub foreground: Option<&'static str>,
    pub table_accent: Option<&'static str>,
}

impl BuiltInThemeDef {
    /// Converts this built-in theme to a Power BI `ThemeJson` JSON value.
    pub fn to_theme_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("name".to_owned(), json!(self.raw_name));
        obj.insert("dataColors".to_owned(), json!(self.data_colors));
        if let Some(bg) = self.background {
            obj.insert("background".to_owned(), json!(bg));
        }
        if let Some(fg) = self.foreground {
            obj.insert("foreground".to_owned(), json!(fg));
        }
        if let Some(ta) = self.table_accent {
            obj.insert("tableAccent".to_owned(), json!(ta));
        }
        Value::Object(obj)
    }
}

/// Looks up a built-in theme by `id`, `name`, `raw_name`, or `file`.
pub fn find_builtin_theme(id_or_name: &str) -> Option<&'static BuiltInThemeDef> {
    BUILT_IN_THEMES.iter().find(|t| {
        t.id.eq_ignore_ascii_case(id_or_name)
            || t.name.eq_ignore_ascii_case(id_or_name)
            || t.raw_name.eq_ignore_ascii_case(id_or_name)
            || t.file.eq_ignore_ascii_case(id_or_name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_theme_has_41_colors_and_23_builtins() {
        assert_eq!(BASE_THEME_CY26SU08.name, "CY26SU08");
        assert_eq!(BASE_THEME_CY26SU08.data_colors.len(), 41);
        assert_eq!(BUILT_IN_THEMES.len(), 23);
        assert_eq!(BUILT_IN_THEMES[0].name, "Bloom");
        assert!(find_builtin_theme("NewExecutive").is_some());
        assert!(find_builtin_theme("Executive").is_some());
    }
}
