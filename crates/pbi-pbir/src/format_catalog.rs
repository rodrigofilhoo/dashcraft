//! Typed formatting catalog for all Power BI visuals (300 cards,
//! 2,967 properties across 32+ property kinds), plus standard General and
//! Page formatting cards and `suppressFormatPainterCopy` metadata.

use serde::Serialize;

#[path = "format_catalog_data.rs"]
mod data;
#[path = "format_controls.rs"]
pub mod format_controls;

pub use data::VISUAL_FORMAT_CATALOG;
pub use format_controls::{
    ControlKind, ControlMeta, EnumOption, FontCatalogEntry, PAGE_SIZE_PRESETS,
    POWER_BI_FONT_CATALOG, PageSizePreset, PageSizeType, control_meta_for, find_font_entry,
    page_size_preset, page_size_presets_for_type,
};

/// Property editor kind in the Format visual pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PropertyKind {
    Bool,
    Numeric,
    Integer,
    Text,
    Color,
    FillRule,
    Enumeration,
    FlagsEnumeration,
    FontSize,
    FontFamily,
    FormatString,
    LabelDisplayUnits,
    DisplayUnitsWithoutAuto,
    Alignment,
    AltText,
    DataBars,
    Icon,
    Image,
    DateTime,
    Expression,
    Filter,
    ErrorRange,
    QueryTransform,
    Operations,
    Variant,
    VariantDeleteEmpty,
    GeoJson,
    ItemLocation,
    Reference,
    Ref,
    Misc,
    None,
}

impl PropertyKind {
    /// Returns `true` when this property kind supports conditional formatting (`fx`).
    pub fn supports_fx(self) -> bool {
        matches!(
            self,
            Self::Color
                | Self::FillRule
                | Self::DataBars
                | Self::Icon
                | Self::Text
                | Self::Numeric
                | Self::Integer
                | Self::FormatString
                | Self::AltText
        )
    }
}

/// Definition of a single formatting property inside a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatPropertyDef {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: PropertyKind,
    pub raw_kind: &'static str,
    pub suppress_format_painter: bool,
}

impl FormatPropertyDef {
    /// Returns the UI control metadata for this property within `card_name`.
    pub fn control_meta(&self, card_name: &str) -> ControlMeta {
        control_meta_for(card_name, self.name, self.kind)
    }
}

/// Definition of a formatting card (e.g. `legend`, `dataPoint`, `title`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatCardDef {
    pub name: &'static str,
    pub label: &'static str,
    pub properties: &'static [FormatPropertyDef],
}

/// Visual-specific formatting cards for one visual type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualFormatCatalogDef {
    pub visual_type: &'static str,
    pub cards: &'static [FormatCardDef],
}

const fn prop(
    name: &'static str,
    label: &'static str,
    kind: PropertyKind,
    raw_kind: &'static str,
    suppress_format_painter: bool,
) -> FormatPropertyDef {
    FormatPropertyDef {
        name,
        label,
        kind,
        raw_kind,
        suppress_format_painter,
    }
}

/// Standard "General" formatting cards shared across visuals (`containerObjects`).
pub static GENERAL_FORMAT_CARDS: &[FormatCardDef] = &[
    FormatCardDef {
        name: "title",
        label: "Title",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop("text", "Text", PropertyKind::Text, "text", true),
            prop(
                "heading",
                "Heading",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
            prop(
                "fontColor",
                "Text color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "background",
                "Background color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "alignment",
                "Horizontal alignment",
                PropertyKind::Alignment,
                "formatting.alignment",
                false,
            ),
            prop(
                "fontFamily",
                "Font",
                PropertyKind::FontFamily,
                "formatting.fontFamily",
                false,
            ),
            prop(
                "fontSize",
                "Font size",
                PropertyKind::FontSize,
                "formatting.fontSize",
                false,
            ),
            prop("bold", "Bold", PropertyKind::Bool, "bool", false),
            prop("italic", "Italic", PropertyKind::Bool, "bool", false),
            prop("underline", "Underline", PropertyKind::Bool, "bool", false),
            prop("titleWrap", "Text wrap", PropertyKind::Bool, "bool", false),
        ],
    },
    FormatCardDef {
        name: "subTitle",
        label: "Subtitle",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop("text", "Text", PropertyKind::Text, "text", true),
            prop(
                "fontColor",
                "Text color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "background",
                "Background color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "fontFamily",
                "Font",
                PropertyKind::FontFamily,
                "formatting.fontFamily",
                false,
            ),
            prop(
                "fontSize",
                "Font size",
                PropertyKind::FontSize,
                "formatting.fontSize",
                false,
            ),
            prop("bold", "Bold", PropertyKind::Bool, "bool", false),
            prop("italic", "Italic", PropertyKind::Bool, "bool", false),
        ],
    },
    FormatCardDef {
        name: "divider",
        label: "Divider",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop(
                "color",
                "Color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "style",
                "Style",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
            prop("width", "Width", PropertyKind::Numeric, "numeric", false),
        ],
    },
    FormatCardDef {
        name: "spacing",
        label: "Spacing",
        properties: &[
            prop(
                "spaceBelowTitle",
                "Space below title",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
            prop(
                "spaceBelowSubTitle",
                "Space below subtitle",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "background",
        label: "Background",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop(
                "color",
                "Color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "transparency",
                "Transparency",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "border",
        label: "Visual border",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop(
                "color",
                "Color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "radius",
                "Rounded corners",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
            prop("width", "Width", PropertyKind::Numeric, "numeric", false),
        ],
    },
    FormatCardDef {
        name: "dropShadow",
        label: "Shadow",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop(
                "color",
                "Color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "position",
                "Position",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
            prop(
                "preset",
                "Preset",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "padding",
        label: "Padding",
        properties: &[
            prop("top", "Top", PropertyKind::Numeric, "numeric", false),
            prop("bottom", "Bottom", PropertyKind::Numeric, "numeric", false),
            prop("left", "Left", PropertyKind::Numeric, "numeric", false),
            prop("right", "Right", PropertyKind::Numeric, "numeric", false),
        ],
    },
    FormatCardDef {
        name: "visualHeader",
        label: "Header icons",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop(
                "background",
                "Background",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "border",
                "Border",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "foreground",
                "Icon",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "transparency",
                "Transparency",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "visualTooltip",
        label: "Tooltips",
        properties: &[
            prop("show", "Show", PropertyKind::Bool, "bool", false),
            prop(
                "type",
                "Type",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
            prop(
                "titleFontColor",
                "Label color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "valueFontColor",
                "Value color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "background",
                "Background",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "transparency",
                "Transparency",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "general",
        label: "Advanced options",
        properties: &[
            prop(
                "altText",
                "Alt text",
                PropertyKind::AltText,
                "formatting.altText",
                true,
            ),
            prop("responsive", "Responsive", PropertyKind::Bool, "bool", true),
            prop(
                "keepLayerOrder",
                "Maintain layer order",
                PropertyKind::Bool,
                "bool",
                true,
            ),
        ],
    },
];

/// Standard page formatting cards (`Page.objects`).
pub static PAGE_FORMAT_CARDS: &[FormatCardDef] = &[
    FormatCardDef {
        name: "pageInformation",
        label: "Page information",
        properties: &[
            prop(
                "altText",
                "Alt text",
                PropertyKind::AltText,
                "formatting.altText",
                true,
            ),
            prop(
                "allowUseAsTooltip",
                "Allow use as tooltip",
                PropertyKind::Bool,
                "bool",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "pageSize",
        label: "Canvas settings",
        properties: &[
            prop(
                "type",
                "Type",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
            prop("width", "Width", PropertyKind::Numeric, "numeric", false),
            prop("height", "Height", PropertyKind::Numeric, "numeric", false),
            prop(
                "verticalAlignment",
                "Vertical alignment",
                PropertyKind::Enumeration,
                "enumeration",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "background",
        label: "Canvas background",
        properties: &[
            prop(
                "color",
                "Color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "transparency",
                "Transparency",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
        ],
    },
    FormatCardDef {
        name: "outspace",
        label: "Wallpaper",
        properties: &[
            prop(
                "color",
                "Color",
                PropertyKind::Color,
                "fill.solid.color",
                false,
            ),
            prop(
                "transparency",
                "Transparency",
                PropertyKind::Numeric,
                "numeric",
                false,
            ),
        ],
    },
];

/// Returns the visual-specific formatting cards for `visual_type`.
pub fn visual_format_cards(visual_type: &str) -> &'static [FormatCardDef] {
    VISUAL_FORMAT_CATALOG
        .iter()
        .find(|entry| entry.visual_type == visual_type)
        .map_or(&[], |entry| entry.cards)
}

/// Returns the standard General formatting cards (`containerObjects`).
pub fn general_format_cards() -> &'static [FormatCardDef] {
    GENERAL_FORMAT_CARDS
}

/// Returns the standard Page formatting cards (`Page.objects`).
pub fn page_format_cards() -> &'static [FormatCardDef] {
    PAGE_FORMAT_CARDS
}

/// Returns `true` if Format Painter must skip `(card, prop)` for `visual_type`.
pub fn is_format_painter_suppressed(visual_type: &str, card: &str, prop_name: &str) -> bool {
    if let Some(p) = GENERAL_FORMAT_CARDS
        .iter()
        .find(|c| c.name == card)
        .and_then(|c| c.properties.iter().find(|p| p.name == prop_name))
    {
        return p.suppress_format_painter;
    }
    if let Some(p) = visual_format_cards(visual_type)
        .iter()
        .find(|c| c.name == card)
        .and_then(|c| c.properties.iter().find(|p| p.name == prop_name))
    {
        return p.suppress_format_painter;
    }
    matches!(
        (card, prop_name),
        ("general", "altText" | "keepLayerOrder" | "responsive")
            | ("lockAspect", "show")
            | ("title", "text")
            | ("subTitle", "text")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_300_cards_and_2967_properties() {
        let cards: usize = VISUAL_FORMAT_CATALOG.iter().map(|v| v.cards.len()).sum();
        let props: usize = VISUAL_FORMAT_CATALOG
            .iter()
            .flat_map(|v| v.cards.iter())
            .map(|c| c.properties.len())
            .sum();
        assert_eq!(cards, 300);
        assert_eq!(props, 2967);
    }

    #[test]
    fn suppressed_format_painter_properties_match() {
        assert!(is_format_painter_suppressed(
            "barChart", "general", "altText"
        ));
        assert!(is_format_painter_suppressed("barChart", "title", "text"));
        assert!(!is_format_painter_suppressed(
            "barChart",
            "title",
            "fontColor"
        ));
    }

    #[test]
    fn property_def_exposes_control_meta() {
        let title_card = GENERAL_FORMAT_CARDS
            .iter()
            .find(|c| c.name == "title")
            .expect("title card");
        let text_prop = title_card
            .properties
            .iter()
            .find(|p| p.name == "text")
            .expect("text prop");
        assert_eq!(
            text_prop.control_meta("title").control_kind,
            ControlKind::FxText
        );

        let bg_card = PAGE_FORMAT_CARDS
            .iter()
            .find(|c| c.name == "background")
            .expect("background card");
        let transp_prop = bg_card
            .properties
            .iter()
            .find(|p| p.name == "transparency")
            .expect("transparency prop");
        assert_eq!(
            transp_prop.control_meta("background").control_kind,
            ControlKind::Slider {
                min: 0.0,
                max: 100.0,
                step: 1.0,
            }
        );
    }
}
