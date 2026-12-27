//! Rich UI control metadata, Power BI Desktop font catalog, and page size
//! presets for the Format Pane.
//!
//! Enriches [`super::FormatPropertyDef`] without modifying the generated
//! `format_catalog_data.rs` table.

use serde::{Deserialize, Serialize};

use super::PropertyKind;

/// Option in an [`ControlKind::Enum`] dropdown control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnumOption {
    /// Internal PBIR / Power BI value.
    pub value: &'static str,
    /// Human-readable display label.
    pub label: &'static str,
}

/// UI control kind rendered in the Format Pane for a formatting property.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ControlKind {
    /// Theme-aware color picker with luminosity variations and custom hex/HSV.
    Color,
    /// Dropdown / segmented selector over known options.
    Enum { options: &'static [EnumOption] },
    /// Font family picker backed by [`POWER_BI_FONT_CATALOG`].
    Font,
    /// Synchronized slider + numeric input with bounded range.
    Slider { min: f64, max: f64, step: f64 },
    /// Image picker / upload backed by `RegisteredResources`.
    Image,
    /// Boolean on/off switch.
    Toggle,
    /// Plain numeric input.
    Number,
    /// Plain text input.
    Text,
    /// Conditional formatting (`fx`) color expression control.
    FxColor,
    /// Conditional formatting (`fx`) dynamic text expression control.
    FxText,
    /// Conditional formatting (`fx`) icon rules control.
    FxIcon,
    /// Conditional formatting (`fx`) web URL expression control.
    FxUrl,
}

/// Complete UI control metadata for a formatting property.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlMeta {
    pub control_kind: ControlKind,
    pub supports_fx: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_hint: Option<&'static str>,
}

impl ControlMeta {
    /// Creates a [`ControlMeta`] with no unit or default hint.
    pub const fn new(control_kind: ControlKind, supports_fx: bool) -> Self {
        Self {
            control_kind,
            supports_fx,
            unit: None,
            default_hint: None,
        }
    }

    /// Attaches a display unit (e.g. `"%"`, `"px"`, `"pt"`).
    pub const fn with_unit(mut self, unit: &'static str) -> Self {
        self.unit = Some(unit);
        self
    }

    /// Attaches a default value hint for UI display.
    pub const fn with_default_hint(mut self, hint: &'static str) -> Self {
        self.default_hint = Some(hint);
        self
    }
}

// ---------------------------------------------------------------------------
// Curated enum option sets
// ---------------------------------------------------------------------------

pub static ALIGNMENT_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "left",
        label: "Left",
    },
    EnumOption {
        value: "center",
        label: "Center",
    },
    EnumOption {
        value: "right",
        label: "Right",
    },
];

pub static VERTICAL_ALIGNMENT_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "Top",
        label: "Top",
    },
    EnumOption {
        value: "Middle",
        label: "Middle",
    },
];

pub static HEADING_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "Heading 2",
        label: "Heading 2",
    },
    EnumOption {
        value: "Heading 3",
        label: "Heading 3",
    },
    EnumOption {
        value: "Heading 4",
        label: "Heading 4",
    },
    EnumOption {
        value: "Normal",
        label: "Normal",
    },
];

pub static LINE_STYLE_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "solid",
        label: "Solid",
    },
    EnumOption {
        value: "dashed",
        label: "Dashed",
    },
    EnumOption {
        value: "dotted",
        label: "Dotted",
    },
];

pub static SHADOW_POSITION_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "Outside",
        label: "Outside",
    },
    EnumOption {
        value: "Inside",
        label: "Inside",
    },
];

pub static SHADOW_PRESET_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "BottomRight",
        label: "Bottom right",
    },
    EnumOption {
        value: "Bottom",
        label: "Bottom",
    },
    EnumOption {
        value: "BottomLeft",
        label: "Bottom left",
    },
    EnumOption {
        value: "Right",
        label: "Right",
    },
    EnumOption {
        value: "Center",
        label: "Center",
    },
    EnumOption {
        value: "Left",
        label: "Left",
    },
    EnumOption {
        value: "TopRight",
        label: "Top right",
    },
    EnumOption {
        value: "Top",
        label: "Top",
    },
    EnumOption {
        value: "TopLeft",
        label: "Top left",
    },
    EnumOption {
        value: "Custom",
        label: "Custom",
    },
];

pub static PAGE_SIZE_TYPE_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "SixteenByNine",
        label: "16:9",
    },
    EnumOption {
        value: "FourByThree",
        label: "4:3",
    },
    EnumOption {
        value: "Letter",
        label: "Letter",
    },
    EnumOption {
        value: "Tooltip",
        label: "Tooltip",
    },
    EnumOption {
        value: "Custom",
        label: "Custom",
    },
];

pub static TOOLTIP_TYPE_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "Default",
        label: "Default",
    },
    EnumOption {
        value: "ReportPage",
        label: "Report page",
    },
];

pub static LEGEND_POSITION_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "Top",
        label: "Top left",
    },
    EnumOption {
        value: "TopCenter",
        label: "Top center",
    },
    EnumOption {
        value: "Bottom",
        label: "Bottom left",
    },
    EnumOption {
        value: "BottomCenter",
        label: "Bottom center",
    },
    EnumOption {
        value: "Left",
        label: "Top left (vertical)",
    },
    EnumOption {
        value: "LeftCenter",
        label: "Center left",
    },
    EnumOption {
        value: "Right",
        label: "Top right",
    },
    EnumOption {
        value: "RightCenter",
        label: "Center right",
    },
];

pub static IMAGE_FIT_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "Normal",
        label: "Normal",
    },
    EnumOption {
        value: "Fit",
        label: "Fit",
    },
    EnumOption {
        value: "Fill",
        label: "Fill",
    },
];

pub static DISPLAY_UNITS_AUTO_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "0",
        label: "Auto",
    },
    EnumOption {
        value: "1",
        label: "None",
    },
    EnumOption {
        value: "1000",
        label: "Thousands",
    },
    EnumOption {
        value: "1000000",
        label: "Millions",
    },
    EnumOption {
        value: "1000000000",
        label: "Billions",
    },
    EnumOption {
        value: "1000000000000",
        label: "Trillions",
    },
];

pub static DISPLAY_UNITS_OPTIONS: &[EnumOption] = &[
    EnumOption {
        value: "1",
        label: "None",
    },
    EnumOption {
        value: "1000",
        label: "Thousands",
    },
    EnumOption {
        value: "1000000",
        label: "Millions",
    },
    EnumOption {
        value: "1000000000",
        label: "Billions",
    },
    EnumOption {
        value: "1000000000000",
        label: "Trillions",
    },
];

/// Resolves the UI [`ControlMeta`] for `(card_name, prop_name, kind)`.
pub fn control_meta_for(card_name: &str, prop_name: &str, kind: PropertyKind) -> ControlMeta {
    let supports_fx = kind.supports_fx();

    // Property-specific overrides where `PropertyKind` alone is too coarse.
    if prop_name == "webURL" || prop_name == "mapUrl" {
        return ControlMeta::new(ControlKind::FxUrl, true);
    }

    if matches!(
        (card_name, prop_name),
        ("title", "text") | ("subTitle", "text")
    ) {
        return ControlMeta::new(ControlKind::FxText, true);
    }

    if matches!(
        kind,
        PropertyKind::Numeric | PropertyKind::Integer | PropertyKind::FontSize
    ) {
        if prop_name == "transparency" || prop_name.ends_with("Transparency") {
            return ControlMeta::new(
                ControlKind::Slider {
                    min: 0.0,
                    max: 100.0,
                    step: 1.0,
                },
                supports_fx,
            )
            .with_unit("%");
        }
        if prop_name == "radius" || prop_name == "cornerRadius" {
            return ControlMeta::new(
                ControlKind::Slider {
                    min: 0.0,
                    max: 30.0,
                    step: 1.0,
                },
                supports_fx,
            )
            .with_unit("px");
        }
        if card_name == "padding" && matches!(prop_name, "top" | "bottom" | "left" | "right")
            || prop_name == "innerPadding"
            || prop_name == "spaceBelowTitle"
            || prop_name == "spaceBelowSubTitle"
            || prop_name == "gridSpacing"
        {
            return ControlMeta::new(
                ControlKind::Slider {
                    min: 0.0,
                    max: 50.0,
                    step: 1.0,
                },
                supports_fx,
            )
            .with_unit("px");
        }
        if (matches!(card_name, "divider" | "border") && prop_name == "width")
            || prop_name == "strokeWidth"
            || prop_name == "lineWidth"
        {
            return ControlMeta::new(
                ControlKind::Slider {
                    min: 0.0,
                    max: 20.0,
                    step: 1.0,
                },
                supports_fx,
            )
            .with_unit("px");
        }
        if kind == PropertyKind::FontSize {
            return ControlMeta::new(ControlKind::Number, supports_fx).with_unit("pt");
        }
        return ControlMeta::new(ControlKind::Number, supports_fx);
    }

    match kind {
        PropertyKind::Bool => ControlMeta::new(ControlKind::Toggle, false),
        PropertyKind::Color => ControlMeta::new(ControlKind::Color, true),
        PropertyKind::FillRule | PropertyKind::DataBars => {
            ControlMeta::new(ControlKind::FxColor, true)
        }
        PropertyKind::Icon => ControlMeta::new(ControlKind::FxIcon, true),
        PropertyKind::Image => ControlMeta::new(ControlKind::Image, false),
        PropertyKind::FontFamily => ControlMeta::new(ControlKind::Font, false),
        PropertyKind::AltText | PropertyKind::Expression => {
            ControlMeta::new(ControlKind::FxText, true)
        }
        PropertyKind::Text | PropertyKind::FormatString => {
            ControlMeta::new(ControlKind::Text, supports_fx)
        }
        PropertyKind::Alignment => ControlMeta::new(
            ControlKind::Enum {
                options: ALIGNMENT_OPTIONS,
            },
            false,
        ),
        PropertyKind::LabelDisplayUnits => ControlMeta::new(
            ControlKind::Enum {
                options: DISPLAY_UNITS_AUTO_OPTIONS,
            },
            false,
        ),
        PropertyKind::DisplayUnitsWithoutAuto => ControlMeta::new(
            ControlKind::Enum {
                options: DISPLAY_UNITS_OPTIONS,
            },
            false,
        ),
        PropertyKind::Enumeration | PropertyKind::FlagsEnumeration => {
            let options = enum_options_for(card_name, prop_name);
            ControlMeta::new(ControlKind::Enum { options }, false)
        }
        PropertyKind::Numeric | PropertyKind::Integer | PropertyKind::FontSize => {
            ControlMeta::new(ControlKind::Number, supports_fx)
        }
        PropertyKind::DateTime
        | PropertyKind::Filter
        | PropertyKind::ErrorRange
        | PropertyKind::QueryTransform
        | PropertyKind::Operations
        | PropertyKind::Variant
        | PropertyKind::VariantDeleteEmpty
        | PropertyKind::GeoJson
        | PropertyKind::ItemLocation
        | PropertyKind::Reference
        | PropertyKind::Ref
        | PropertyKind::Misc
        | PropertyKind::None => ControlMeta::new(ControlKind::Text, false),
    }
}

fn enum_options_for(card_name: &str, prop_name: &str) -> &'static [EnumOption] {
    match (card_name, prop_name) {
        ("title", "heading") => HEADING_OPTIONS,
        ("divider", "style") => LINE_STYLE_OPTIONS,
        ("dropShadow", "position") => SHADOW_POSITION_OPTIONS,
        ("dropShadow", "preset") => SHADOW_PRESET_OPTIONS,
        ("pageSize", "type") => PAGE_SIZE_TYPE_OPTIONS,
        ("pageSize", "verticalAlignment") => VERTICAL_ALIGNMENT_OPTIONS,
        ("visualTooltip", "type") => TOOLTIP_TYPE_OPTIONS,
        ("legend", "position") => LEGEND_POSITION_OPTIONS,
        (_, "fit") => IMAGE_FIT_OPTIONS,
        (_, "alignment") => ALIGNMENT_OPTIONS,
        _ => &[],
    }
}

// ---------------------------------------------------------------------------
// Power BI Desktop font catalog
// ---------------------------------------------------------------------------

/// Entry in the Power BI Desktop font catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontCatalogEntry {
    /// Canonical Power BI Desktop font family name persisted in PBIR.
    pub family: &'static str,
    /// Display label shown in the Font picker.
    pub label: &'static str,
    /// Bundled or metric-compatible fallback font for deterministic rendering.
    pub render_fallback: &'static str,
    /// Generic CSS/SVG font family (`"sans-serif"`, `"serif"`, `"monospace"`).
    pub generic_family: &'static str,
    /// Whether this font is part of the built-in Power BI Desktop list.
    pub builtin: bool,
}

/// Built-in Power BI Desktop font catalog.
pub static POWER_BI_FONT_CATALOG: &[FontCatalogEntry] = &[
    FontCatalogEntry {
        family: "Segoe UI",
        label: "Segoe UI",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Segoe UI Light",
        label: "Segoe UI Light",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Segoe UI Semibold",
        label: "Segoe UI Semibold",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Segoe UI Bold",
        label: "Segoe UI Bold",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "DIN",
        label: "DIN",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Calibri",
        label: "Calibri",
        render_fallback: "Carlito",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Cambria",
        label: "Cambria",
        render_fallback: "Liberation Serif",
        generic_family: "serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Arial",
        label: "Arial",
        render_fallback: "Liberation Sans",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Arial Black",
        label: "Arial Black",
        render_fallback: "Liberation Sans",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Consolas",
        label: "Consolas",
        render_fallback: "Liberation Mono",
        generic_family: "monospace",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Courier New",
        label: "Courier New",
        render_fallback: "Liberation Mono",
        generic_family: "monospace",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Georgia",
        label: "Georgia",
        render_fallback: "Liberation Serif",
        generic_family: "serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Helvetica",
        label: "Helvetica",
        render_fallback: "Liberation Sans",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Lucida Sans Unicode",
        label: "Lucida Sans Unicode",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Tahoma",
        label: "Tahoma",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Times New Roman",
        label: "Times New Roman",
        render_fallback: "Liberation Serif",
        generic_family: "serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Trebuchet MS",
        label: "Trebuchet MS",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Verdana",
        label: "Verdana",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Symbol",
        label: "Symbol",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
    FontCatalogEntry {
        family: "Wingdings",
        label: "Wingdings",
        render_fallback: "Selawik",
        generic_family: "sans-serif",
        builtin: true,
    },
];

/// Looks up a font entry by family name (case-insensitive).
pub fn find_font_entry(family: &str) -> Option<&'static FontCatalogEntry> {
    POWER_BI_FONT_CATALOG
        .iter()
        .find(|entry| entry.family.eq_ignore_ascii_case(family))
}

// ---------------------------------------------------------------------------
// PageSizeType & presets
// ---------------------------------------------------------------------------

/// Power BI Desktop `PageSizeType` enum and preset categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageSizeType {
    /// 16:9 widescreen (`EnumValidator` value `0`, default 1280 × 720).
    Widescreen,
    /// 4:3 standard (`EnumValidator` value `1`, default 960 × 720).
    Standard,
    /// Cortana (`EnumValidator` value `2`, deprecated).
    Cortana,
    /// Letter (`EnumValidator` value `3`, default 816 × 1056).
    Letter,
    /// Tooltip preset (320 × 240).
    Tooltip,
    /// Custom user-specified dimensions (`EnumValidator` value `4`).
    Custom,
    /// Mobile layout (`EnumValidator` value `5`).
    Mobile,
}

impl PageSizeType {
    /// Returns the numeric Power BI Desktop `PageSizeType` enum value (`0..=5`)
    /// when applicable.
    pub const fn pbi_enum_value(self) -> Option<u8> {
        match self {
            Self::Widescreen => Some(0),
            Self::Standard => Some(1),
            Self::Cortana => Some(2),
            Self::Letter => Some(3),
            Self::Custom => Some(4),
            Self::Mobile => Some(5),
            Self::Tooltip => None,
        }
    }

    /// Display label in the Canvas settings card.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Widescreen => "16:9",
            Self::Standard => "4:3",
            Self::Cortana => "Cortana",
            Self::Letter => "Letter",
            Self::Tooltip => "Tooltip",
            Self::Custom => "Custom",
            Self::Mobile => "Mobile",
        }
    }

    /// PBIR `pageSize.type` string value.
    pub const fn pbir_name(self) -> &'static str {
        match self {
            Self::Widescreen => "SixteenByNine",
            Self::Standard => "FourByThree",
            Self::Cortana => "Cortana",
            Self::Letter => "Letter",
            Self::Tooltip => "Tooltip",
            Self::Custom => "Custom",
            Self::Mobile => "Mobile",
        }
    }

    /// Default `(width, height)` in pixels for this page size type, if fixed.
    pub const fn default_dimensions(self) -> Option<(u32, u32)> {
        match self {
            Self::Widescreen => Some((1280, 720)),
            Self::Standard => Some((960, 720)),
            Self::Letter => Some((816, 1056)),
            Self::Tooltip => Some((320, 240)),
            Self::Cortana | Self::Custom | Self::Mobile => None,
        }
    }

    /// Parses a `PageSizeType` from a display label, PBIR name, or alias.
    pub fn from_str_loose(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("16:9")
            || trimmed.eq_ignore_ascii_case("widescreen")
            || trimmed.eq_ignore_ascii_case("sixteenbynine")
        {
            Some(Self::Widescreen)
        } else if trimmed.eq_ignore_ascii_case("4:3")
            || trimmed.eq_ignore_ascii_case("standard")
            || trimmed.eq_ignore_ascii_case("fourbythree")
        {
            Some(Self::Standard)
        } else if trimmed.eq_ignore_ascii_case("cortana") {
            Some(Self::Cortana)
        } else if trimmed.eq_ignore_ascii_case("letter") {
            Some(Self::Letter)
        } else if trimmed.eq_ignore_ascii_case("tooltip") {
            Some(Self::Tooltip)
        } else if trimmed.eq_ignore_ascii_case("custom") {
            Some(Self::Custom)
        } else if trimmed.eq_ignore_ascii_case("mobile") {
            Some(Self::Mobile)
        } else {
            None
        }
    }
}

/// Named page-size preset offered in Canvas settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSizePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub size_type: PageSizeType,
    pub width: u32,
    pub height: u32,
}

/// Built-in page size presets matching Power BI Desktop.
pub static PAGE_SIZE_PRESETS: &[PageSizePreset] = &[
    PageSizePreset {
        id: "16:9",
        label: "16:9 (1280 × 720)",
        size_type: PageSizeType::Widescreen,
        width: 1280,
        height: 720,
    },
    PageSizePreset {
        id: "16:9-fullhd",
        label: "16:9 FullHD (1920 × 1080)",
        size_type: PageSizeType::Widescreen,
        width: 1920,
        height: 1080,
    },
    PageSizePreset {
        id: "4:3",
        label: "4:3 (960 × 720)",
        size_type: PageSizeType::Standard,
        width: 960,
        height: 720,
    },
    PageSizePreset {
        id: "letter",
        label: "Letter (816 × 1056)",
        size_type: PageSizeType::Letter,
        width: 816,
        height: 1056,
    },
    PageSizePreset {
        id: "tooltip",
        label: "Tooltip (320 × 240)",
        size_type: PageSizeType::Tooltip,
        width: 320,
        height: 240,
    },
    PageSizePreset {
        id: "custom",
        label: "Custom",
        size_type: PageSizeType::Custom,
        width: 1280,
        height: 720,
    },
];

/// Looks up a [`PageSizePreset`] by `id`, `label`, or [`PageSizeType`] alias.
pub fn page_size_preset(id_or_label: &str) -> Option<&'static PageSizePreset> {
    if let Some(exact) = PAGE_SIZE_PRESETS.iter().find(|p| {
        p.id.eq_ignore_ascii_case(id_or_label) || p.label.eq_ignore_ascii_case(id_or_label)
    }) {
        return Some(exact);
    }
    let ty = PageSizeType::from_str_loose(id_or_label)?;
    PAGE_SIZE_PRESETS.iter().find(|p| p.size_type == ty)
}

/// Returns all presets belonging to `size_type`.
pub fn page_size_presets_for_type(size_type: PageSizeType) -> Vec<&'static PageSizePreset> {
    PAGE_SIZE_PRESETS
        .iter()
        .filter(|p| p.size_type == size_type)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_meta_covers_all_required_kinds() {
        assert_eq!(
            control_meta_for("background", "color", PropertyKind::Color).control_kind,
            ControlKind::Color
        );
        assert!(matches!(
            control_meta_for("title", "heading", PropertyKind::Enumeration).control_kind,
            ControlKind::Enum { options } if !options.is_empty()
        ));
        assert_eq!(
            control_meta_for("title", "fontFamily", PropertyKind::FontFamily).control_kind,
            ControlKind::Font
        );
        assert_eq!(
            control_meta_for("background", "transparency", PropertyKind::Numeric).control_kind,
            ControlKind::Slider {
                min: 0.0,
                max: 100.0,
                step: 1.0,
            }
        );
        assert_eq!(
            control_meta_for("background", "image", PropertyKind::Image).control_kind,
            ControlKind::Image
        );
        assert_eq!(
            control_meta_for("title", "show", PropertyKind::Bool).control_kind,
            ControlKind::Toggle
        );
        assert_eq!(
            control_meta_for("pageSize", "width", PropertyKind::Numeric).control_kind,
            ControlKind::Number
        );
        assert_eq!(
            control_meta_for("dataLabels", "customText", PropertyKind::Text).control_kind,
            ControlKind::Text
        );
        assert_eq!(
            control_meta_for("dataPoint", "fillRule", PropertyKind::FillRule).control_kind,
            ControlKind::FxColor
        );
        assert_eq!(
            control_meta_for("title", "text", PropertyKind::Text).control_kind,
            ControlKind::FxText
        );
        assert_eq!(
            control_meta_for("values", "icon", PropertyKind::Icon).control_kind,
            ControlKind::FxIcon
        );
        assert_eq!(
            control_meta_for("values", "webURL", PropertyKind::Misc).control_kind,
            ControlKind::FxUrl
        );
    }

    #[test]
    fn font_catalog_includes_desktop_core_fonts() {
        for family in ["Segoe UI", "DIN", "Calibri", "Arial", "Consolas", "Georgia"] {
            assert!(
                find_font_entry(family).is_some(),
                "missing font catalog entry for {family}"
            );
        }
    }

    #[test]
    fn page_size_presets_match_findings() {
        assert_eq!(
            PageSizeType::Widescreen.default_dimensions(),
            Some((1280, 720))
        );
        assert_eq!(
            PageSizeType::Standard.default_dimensions(),
            Some((960, 720))
        );
        assert_eq!(PageSizeType::Letter.default_dimensions(), Some((816, 1056)));
        assert_eq!(PageSizeType::Tooltip.default_dimensions(), Some((320, 240)));
        assert_eq!(PageSizeType::Custom.default_dimensions(), None);
        assert_eq!(
            page_size_preset("16:9-fullhd").map(|p| (p.width, p.height)),
            Some((1920, 1080))
        );
        assert_eq!(
            page_size_presets_for_type(PageSizeType::Widescreen).len(),
            2
        );
    }
}
