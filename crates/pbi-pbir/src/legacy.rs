//! Legacy report layouts: the PBIX `Report/Layout` entry (UTF-16LE) and the
//! PBIR-Legacy `report.json` (UTF-8). Both share one shape: `sections[]` of
//! `visualContainers[]`, with `config`, `filters`, `query` and
//! `dataTransforms` stored as **stringified** JSON.
//!
//! [`read_legacy_layout`] parses the outer document losslessly
//! ([`LegacyLayoutJson`]) and the embedded strings into typed parts
//! ([`LegacySectionParts`], [`LegacyVisualParts`]) aligned by index with
//! `layout.sections[i].visualContainers[j]`.
//!
//! Numeric enums are mapped with the order of the matching PBIR schema
//! enums (best effort; unknown codes are kept as their number):
//! `displayOption` 0 DeprecatedDynamic, 1 FitToPage, 2 FitToWidth,
//! 3 ActualSize, 4 ActualSizeTopLeft; interaction `type` 0 Default,
//! 1 DataFilter, 2 HighlightFilter, 3 NoFilter; `groupMode` 0 ScaleMode,
//! 1 ScrollMode; resource package `type` 0 CustomVisual,
//! 1 RegisteredResources, 2 SharedResources, 3
//! OrganizationalStoreCustomVisual; resource item `type` 100 Image,
//! 200 ShapeMap, 201 CustomTheme, 202 BaseTheme; section `visibility`
//! 1 HiddenInViewMode; `OrderBy.Direction` 1 ascending, 2 descending.

use indexmap::IndexMap;
use pbi_model::rewrite::{Rename, renamed_native_query_ref};
use pbi_model::{
    Diagnostic, DisplayOption, FieldExpr, Filter, InteractionKind, Origin, Page, Position,
    PropertyBag, Report, ResourceItem, ResourcePackage, ResourceRef, SortDirection, SortItem,
    ThemeRef, Visual, VisualInteraction, VisualKind, VisualMobileState, names_eq,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Number, Value};

use crate::convert::{
    Ctx, field_expr, field_expr_to_json_with, filter_to_json, filters, interaction_kind,
    json_number, position_to_json, put_extra, put_opt,
};
use crate::error::{PbirError, codes};
use crate::json::{JsonMap, json_object, num_f64, num_i64};
use crate::pbir::{FilterJson, PositionJson};
use crate::query::{
    EntitySourceJson, QueryDefinitionJson, QueryExpr, QuerySortClauseJson, SourceRefExpr,
};

json_object! {
    /// The outer legacy layout document.
    pub struct LegacyLayoutJson {
        "id" => id: Number,
        "reportId" => report_id: Number,
        "theme" => theme: String,
        "resourcePackages" => resource_packages: Vec<LegacyResourcePackageEntryJson>,
        "sections" => sections: Vec<LegacySectionJson>,
        /// Stringified [`LegacyReportConfigJson`].
        "config" => config: Value,
        "layoutOptimization" => layout_optimization: Number,
        /// Stringified `FilterJson[]`.
        "filters" => filters: Value,
        "publicCustomVisuals" => public_custom_visuals: Value,
        "pods" => pods: Value,
    }
}

json_object! {
    /// `resourcePackages[]` wrapper (`{"resourcePackage": {...}}`).
    pub struct LegacyResourcePackageEntryJson {
        "resourcePackage" => resource_package: LegacyResourcePackageJson,
    }
}

json_object! {
    /// A legacy resource package (numeric `type`).
    pub struct LegacyResourcePackageJson {
        "id" => id: Number,
        "name" => name: String,
        "type" => package_type: Value,
        "items" => items: Vec<LegacyResourceItemJson>,
        "disabled" => disabled: bool,
    }
}

json_object! {
    /// A legacy resource item (numeric `type`).
    pub struct LegacyResourceItemJson {
        "id" => id: Number,
        "name" => name: String,
        "path" => path: String,
        "type" => item_type: Value,
    }
}

json_object! {
    /// A page (`sections[]`).
    pub struct LegacySectionJson {
        "id" => id: Number,
        "name" => name: String,
        "displayName" => display_name: String,
        /// Stringified `FilterJson[]`.
        "filters" => filters: Value,
        "ordinal" => ordinal: Number,
        "visualContainers" => visual_containers: Vec<LegacyVisualContainerJson>,
        /// Stringified [`LegacySectionConfigJson`].
        "config" => config: Value,
        /// Numeric display option (see the module docs).
        "displayOption" => display_option: Value,
        "width" => width: Number,
        "height" => height: Number,
    }
}

json_object! {
    /// A visual container (`sections[].visualContainers[]`).
    pub struct LegacyVisualContainerJson {
        "id" => id: Number,
        "x" => x: Number,
        "y" => y: Number,
        "z" => z: Number,
        "width" => width: Number,
        "height" => height: Number,
        "tabOrder" => tab_order: Number,
        /// Stringified [`LegacyVisualConfigJson`].
        "config" => config: Value,
        /// Stringified `FilterJson[]`.
        "filters" => filters: Value,
        /// Stringified data query (kept verbatim).
        "query" => query: Value,
        /// Stringified data transforms (kept verbatim).
        "dataTransforms" => data_transforms: Value,
    }
}

json_object! {
    /// Report `config` (stringified).
    pub struct LegacyReportConfigJson {
        "version" => version: Value,
        "themeCollection" => theme_collection: LegacyThemeCollectionJson,
        "activeSectionIndex" => active_section_index: Number,
        "defaultDrillFilterOtherVisuals" => default_drill_filter_other_visuals: bool,
        "settings" => settings: Value,
        "objects" => objects: Value,
    }
}

json_object! {
    /// `themeCollection` (legacy).
    pub struct LegacyThemeCollectionJson {
        "baseTheme" => base_theme: LegacyThemeJson,
        "customTheme" => custom_theme: LegacyThemeJson,
    }
}

json_object! {
    /// A theme reference (legacy; numeric `type`).
    pub struct LegacyThemeJson {
        "name" => name: String,
        "version" => version: Value,
        "type" => package_type: Value,
    }
}

json_object! {
    /// Section `config` (stringified).
    pub struct LegacySectionConfigJson {
        /// Visual interactions.
        "relationships" => relationships: Vec<LegacyRelationshipJson>,
        /// 1 = hidden in view mode.
        "visibility" => visibility: Number,
        "objects" => objects: Value,
    }
}

json_object! {
    /// A visual interaction (legacy; numeric `type`).
    pub struct LegacyRelationshipJson {
        "source" => source: String,
        "target" => target: String,
        "type" => interaction_type: Value,
    }
}

json_object! {
    /// Visual container `config` (stringified).
    pub struct LegacyVisualConfigJson {
        "name" => name: String,
        "layouts" => layouts: Vec<LegacyVisualLayoutJson>,
        "singleVisual" => single_visual: LegacySingleVisualJson,
        "singleVisualGroup" => single_visual_group: LegacyVisualGroupJson,
        "parentGroupName" => parent_group_name: String,
    }
}

json_object! {
    /// `layouts[]` (one per layout; 0 is the desktop layout).
    pub struct LegacyVisualLayoutJson {
        "id" => id: Number,
        "position" => position: PositionJson,
    }
}

json_object! {
    /// `singleVisual`.
    pub struct LegacySingleVisualJson {
        "visualType" => visual_type: String,
        /// Role → `[{queryRef, active}]`.
        "projections" => projections: IndexMap<String, Vec<LegacyProjectionJson>>,
        "prototypeQuery" => prototype_query: QueryDefinitionJson,
        /// `queryRef` → `{displayName}` overrides.
        "columnProperties" => column_properties: IndexMap<String, LegacyColumnPropertiesJson>,
        "objects" => objects: Value,
        "vcObjects" => vc_objects: Value,
        "mobileObjects" => mobile_objects: Value,
        "mobileVcObjects" => mobile_vc_objects: Value,
        /// `{"mode": "hidden"}` for hidden visuals.
        "display" => display: Value,
        "drillFilterOtherVisuals" => drill_filter_other_visuals: bool,
        "hasDefaultSort" => has_default_sort: bool,
    }
}

json_object! {
    /// A legacy projection (resolved through `prototypeQuery.Select`).
    pub struct LegacyProjectionJson {
        "queryRef" => query_ref: String,
        "active" => active: bool,
    }
}

json_object! {
    /// `columnProperties` entry.
    pub struct LegacyColumnPropertiesJson {
        "displayName" => display_name: String,
    }
}

json_object! {
    /// `singleVisualGroup`.
    pub struct LegacyVisualGroupJson {
        "displayName" => display_name: String,
        "groupMode" => group_mode: Value,
        "isHidden" => is_hidden: bool,
        "objects" => objects: Value,
    }
}

/// Text encoding of a legacy layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    /// PBIX `Report/Layout` (usually without BOM).
    Utf16Le,
    Utf16LeBom,
    Utf16BeBom,
}

/// Parsed embedded JSON of a section.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LegacySectionParts {
    pub config: Option<LegacySectionConfigJson>,
    pub filters: Vec<FilterJson>,
    /// Aligned with `visualContainers`.
    pub visuals: Vec<LegacyVisualParts>,
}

/// Parsed embedded JSON of a visual container.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LegacyVisualParts {
    pub config: Option<LegacyVisualConfigJson>,
    pub filters: Vec<FilterJson>,
    pub query: Option<Value>,
    pub data_transforms: Option<Value>,
}

/// A legacy layout with its embedded JSON parsed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LegacyReport {
    /// Source path used in [`Origin`]s (empty by default; `pbi-core` sets
    /// e.g. `Report/Layout` or `report.json`).
    pub path: String,
    pub encoding: TextEncoding,
    /// The outer document, lossless.
    pub layout: LegacyLayoutJson,
    pub config: Option<LegacyReportConfigJson>,
    pub filters: Vec<FilterJson>,
    /// Aligned with `layout.sections`.
    pub sections: Vec<LegacySectionParts>,
    /// Problems in embedded JSON.
    pub diagnostics: Vec<Diagnostic>,
}

/// Decodes legacy layout bytes: UTF-16LE/BE with BOM, UTF-16LE without BOM
/// (detected from a zero second byte), or UTF-8 (optional BOM).
pub fn decode_text(bytes: &[u8]) -> Result<(String, TextEncoding), PbirError> {
    let utf16 = |enc: &'static encoding_rs::Encoding, body: &[u8], kind| {
        if !body.len().is_multiple_of(2) {
            return Err(PbirError::Encoding("odd UTF-16 byte count".into()));
        }
        enc.decode_without_bom_handling_and_without_replacement(body)
            .map(|text| (text.into_owned(), kind))
            .ok_or_else(|| PbirError::Encoding("malformed UTF-16".into()))
    };
    if let Some(body) = bytes.strip_prefix(b"\xFF\xFE") {
        return utf16(encoding_rs::UTF_16LE, body, TextEncoding::Utf16LeBom);
    }
    if let Some(body) = bytes.strip_prefix(b"\xFE\xFF") {
        return utf16(encoding_rs::UTF_16BE, body, TextEncoding::Utf16BeBom);
    }
    if let Some(body) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return std::str::from_utf8(body)
            .map(|s| (s.to_owned(), TextEncoding::Utf8Bom))
            .map_err(|e| PbirError::Encoding(e.to_string()));
    }
    if bytes.len() >= 2 && bytes[0] != 0 && bytes[1] == 0 {
        return utf16(encoding_rs::UTF_16LE, bytes, TextEncoding::Utf16Le);
    }
    std::str::from_utf8(bytes)
        .map(|s| (s.to_owned(), TextEncoding::Utf8))
        .map_err(|e| PbirError::Encoding(e.to_string()))
}

/// Parses a stringified (or already structured) embedded JSON value;
/// failures become diagnostics.
fn embedded<T: DeserializeOwned>(
    value: Option<&Value>,
    origin: impl FnOnce() -> Origin,
    diags: &mut Vec<Diagnostic>,
) -> Option<T> {
    let result = match value? {
        Value::Null => return None,
        Value::String(s) if s.trim().is_empty() => return None,
        Value::String(s) => serde_json::from_str(s),
        other => serde_json::from_value(other.clone()),
    };
    match result {
        Ok(v) => Some(v),
        Err(e) => {
            let origin = origin();
            diags.push(
                Diagnostic::warning(
                    codes::INVALID_EMBEDDED_JSON,
                    format!("invalid embedded JSON at {origin}: {e}"),
                )
                .with_origin(origin),
            );
            None
        }
    }
}

/// Reads a legacy layout (PBIX `Report/Layout` or PBIR-Legacy
/// `report.json`).
///
/// Fails if the bytes are not text, not JSON, or have no `sections` array;
/// invalid embedded JSON strings become diagnostics. Origins have an empty
/// path; use [`read_legacy_layout_at`] to set one.
pub fn read_legacy_layout(bytes: &[u8]) -> Result<LegacyReport, PbirError> {
    read_legacy_layout_at(bytes, "")
}

/// [`read_legacy_layout`] with the source `path` used in errors and
/// [`Origin`]s (e.g. `Report/Layout`).
pub fn read_legacy_layout_at(bytes: &[u8], path: &str) -> Result<LegacyReport, PbirError> {
    let (text, encoding) = decode_text(bytes)?;
    let layout: LegacyLayoutJson =
        serde_json::from_str(&text).map_err(|source| PbirError::Json {
            path: if path.is_empty() { "Layout" } else { path }.to_owned(),
            source,
        })?;
    if layout.sections.is_none() {
        return Err(PbirError::Legacy("no `sections` array".into()));
    }
    let mut diags = Vec::new();
    let at = |pointer: String| move || Origin::file(path).with_pointer(pointer);
    let config = embedded(layout.config.as_ref(), at("/config".into()), &mut diags);
    let filters =
        embedded(layout.filters.as_ref(), at("/filters".into()), &mut diags).unwrap_or_default();
    let mut sections = Vec::new();
    for (i, s) in layout.sections.iter().flatten().enumerate() {
        let mut parts = LegacySectionParts {
            config: embedded(
                s.config.as_ref(),
                at(format!("/sections/{i}/config")),
                &mut diags,
            ),
            filters: embedded(
                s.filters.as_ref(),
                at(format!("/sections/{i}/filters")),
                &mut diags,
            )
            .unwrap_or_default(),
            visuals: Vec::new(),
        };
        for (j, vc) in s.visual_containers.iter().flatten().enumerate() {
            let base = format!("/sections/{i}/visualContainers/{j}");
            parts.visuals.push(LegacyVisualParts {
                config: embedded(vc.config.as_ref(), at(format!("{base}/config")), &mut diags),
                filters: embedded(
                    vc.filters.as_ref(),
                    at(format!("{base}/filters")),
                    &mut diags,
                )
                .unwrap_or_default(),
                query: embedded(vc.query.as_ref(), at(format!("{base}/query")), &mut diags),
                data_transforms: embedded(
                    vc.data_transforms.as_ref(),
                    at(format!("{base}/dataTransforms")),
                    &mut diags,
                ),
            });
        }
        sections.push(parts);
    }
    Ok(LegacyReport {
        path: path.to_owned(),
        encoding,
        layout,
        config,
        filters,
        sections,
        diagnostics: diags,
    })
}

/// Maps a numeric legacy enum to its PBIR name; strings pass through.
fn enum_name(value: Option<&Value>, names: &[(i64, &str)]) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(
            num_i64(n)
                .and_then(|i| names.iter().find(|(code, _)| *code == i))
                .map_or_else(|| n.to_string(), |(_, name)| (*name).to_owned()),
        ),
        _ => None,
    }
}

const DISPLAY_OPTIONS: [(i64, &str); 5] = [
    (0, "DeprecatedDynamic"),
    (1, "FitToPage"),
    (2, "FitToWidth"),
    (3, "ActualSize"),
    (4, "ActualSizeTopLeft"),
];
const INTERACTIONS: [(i64, &str); 4] = [
    (0, "Default"),
    (1, "DataFilter"),
    (2, "HighlightFilter"),
    (3, "NoFilter"),
];
const GROUP_MODES: [(i64, &str); 2] = [(0, "ScaleMode"), (1, "ScrollMode")];
const PACKAGE_TYPES: [(i64, &str); 4] = [
    (0, "CustomVisual"),
    (1, "RegisteredResources"),
    (2, "SharedResources"),
    (3, "OrganizationalStoreCustomVisual"),
];
const ITEM_TYPES: [(i64, &str); 4] = [
    (100, "Image"),
    (200, "ShapeMap"),
    (201, "CustomTheme"),
    (202, "BaseTheme"),
];

fn legacy_theme(theme: Option<&LegacyThemeJson>) -> Option<ResourceRef> {
    let t = theme?;
    let mut extra = PropertyBag::new();
    put_opt(&mut extra, "version", t.version.as_ref());
    put_extra(&mut extra, "", &t.extra);
    Some(ResourceRef {
        name: t.name.clone().unwrap_or_default(),
        kind: enum_name(t.package_type.as_ref(), &PACKAGE_TYPES),
        extra,
    })
}

fn f64_or(n: Option<&Number>, default: f64) -> f64 {
    n.and_then(num_f64).unwrap_or(default)
}

/// Converts a legacy layout into the report AST (same shape as
/// [`crate::to_report_ast`] for equivalent content).
pub fn legacy_to_report_ast(legacy: &LegacyReport) -> (Report, Vec<Diagnostic>) {
    let mut ctx = Ctx::default();
    let path = legacy.path.as_str();
    let layout = &legacy.layout;
    let mut report = Report {
        origin: Some(Origin::file(path)),
        ..Report::default()
    };
    put_opt(&mut report.extra, "id", layout.id.as_ref());
    put_opt(&mut report.extra, "reportId", layout.report_id.as_ref());
    put_opt(&mut report.extra, "theme", layout.theme.as_ref());
    put_opt(
        &mut report.extra,
        "layoutOptimization",
        layout.layout_optimization.as_ref(),
    );
    put_opt(
        &mut report.extra,
        "publicCustomVisuals",
        layout.public_custom_visuals.as_ref(),
    );
    put_opt(&mut report.extra, "pods", layout.pods.as_ref());
    put_extra(&mut report.extra, "", &layout.extra);

    if let Some(cfg) = &legacy.config {
        let tc = cfg.theme_collection.as_ref();
        report.theme = ThemeRef {
            base_theme: legacy_theme(tc.and_then(|t| t.base_theme.as_ref())),
            custom_theme: legacy_theme(tc.and_then(|t| t.custom_theme.as_ref())),
            ..ThemeRef::default()
        };
        report.settings = cfg.settings.clone().unwrap_or(Value::Null);
        report.objects = cfg.objects.clone().unwrap_or(Value::Null);
        if let Some(Value::String(v)) = &cfg.version {
            report.schema_versions.insert("layout".into(), v.clone());
        }
        put_opt(
            &mut report.extra,
            "defaultDrillFilterOtherVisuals",
            cfg.default_drill_filter_other_visuals.as_ref(),
        );
        put_extra(&mut report.extra, "config.", &cfg.extra);
        report.bookmarks = crate::bookmarks::legacy_bookmarks(cfg.extra.get("bookmarks"));
    }
    report.filters = filters(&legacy.filters, path, "/filters", &mut ctx);
    report.resource_packages = layout
        .resource_packages
        .iter()
        .flatten()
        .filter_map(|e| e.resource_package.as_ref())
        .map(|p| {
            let mut extra = PropertyBag::new();
            put_opt(&mut extra, "id", p.id.as_ref());
            put_opt(&mut extra, "disabled", p.disabled.as_ref());
            put_extra(&mut extra, "", &p.extra);
            ResourcePackage {
                name: p.name.clone().unwrap_or_default(),
                kind: enum_name(p.package_type.as_ref(), &PACKAGE_TYPES),
                items: p
                    .items
                    .iter()
                    .flatten()
                    .map(|i| {
                        let mut extra = PropertyBag::new();
                        put_opt(&mut extra, "id", i.id.as_ref());
                        put_extra(&mut extra, "", &i.extra);
                        ResourceItem {
                            name: i.name.clone().unwrap_or_default(),
                            path: i.path.clone().unwrap_or_default(),
                            kind: enum_name(i.item_type.as_ref(), &ITEM_TYPES),
                            extra,
                        }
                    })
                    .collect(),
                extra,
            }
        })
        .collect();

    let empty = LegacySectionParts::default();
    let mut pages: Vec<(f64, Page)> = Vec::new();
    for (i, section) in layout.sections.iter().flatten().enumerate() {
        let parts = legacy.sections.get(i).unwrap_or(&empty);
        #[allow(clippy::cast_precision_loss)]
        let ordinal = f64_or(section.ordinal.as_ref(), i as f64);
        pages.push((ordinal, legacy_page(legacy, i, section, parts, &mut ctx)));
    }
    pages.sort_by(|a, b| a.0.total_cmp(&b.0));
    report.pages = pages.into_iter().map(|(_, p)| p).collect();

    if let Some(index) = legacy
        .config
        .as_ref()
        .and_then(|c| c.active_section_index.as_ref())
        .and_then(num_i64)
        .and_then(|i| usize::try_from(i).ok())
    {
        report.active_page = layout
            .sections
            .as_ref()
            .and_then(|s| s.get(index))
            .and_then(|s| s.name.clone());
    }
    (report, ctx.diags)
}

fn legacy_page(
    legacy: &LegacyReport,
    index: usize,
    section: &LegacySectionJson,
    parts: &LegacySectionParts,
    ctx: &mut Ctx,
) -> Page {
    let path = legacy.path.as_str();
    let pointer = format!("/sections/{index}");
    let config = parts.config.as_ref();
    let mut extra = PropertyBag::new();
    put_opt(&mut extra, "id", section.id.as_ref());
    put_opt(&mut extra, "ordinal", section.ordinal.as_ref());
    put_extra(&mut extra, "", &section.extra);
    if let Some(c) = config {
        put_extra(&mut extra, "config.", &c.extra);
    }
    let empty = LegacyVisualParts::default();
    let visuals = section
        .visual_containers
        .iter()
        .flatten()
        .enumerate()
        .map(|(j, vc)| {
            let vparts = parts.visuals.get(j).unwrap_or(&empty);
            legacy_visual(
                legacy,
                &format!("{pointer}/visualContainers/{j}"),
                vc,
                vparts,
                ctx,
            )
        })
        .collect();
    Page {
        name: section.name.clone().unwrap_or_default(),
        display_name: section.display_name.clone().unwrap_or_default(),
        width: f64_or(section.width.as_ref(), 1280.0),
        height: f64_or(section.height.as_ref(), 720.0),
        display_option: enum_name(section.display_option.as_ref(), &DISPLAY_OPTIONS)
            .map(|s| DisplayOption::parse(&s))
            .unwrap_or_default(),
        filters: filters(&parts.filters, path, &format!("{pointer}/filters"), ctx),
        visuals,
        visual_interactions: config
            .and_then(|c| c.relationships.as_ref())
            .into_iter()
            .flatten()
            .map(|r| VisualInteraction {
                source: r.source.clone().unwrap_or_default(),
                target: r.target.clone().unwrap_or_default(),
                kind: interaction_kind(
                    &enum_name(r.interaction_type.as_ref(), &INTERACTIONS)
                        .unwrap_or_else(|| "Default".into()),
                ),
            })
            .collect(),
        objects: config
            .and_then(|c| c.objects.clone())
            .unwrap_or(Value::Null),
        is_hidden: config.and_then(|c| c.visibility.as_ref()).and_then(num_i64) == Some(1),
        extra,
        origin: Some(Origin::file(path).with_pointer(pointer)),
        ..Page::default()
    }
}

fn legacy_visual(
    legacy: &LegacyReport,
    pointer: &str,
    vc: &LegacyVisualContainerJson,
    parts: &LegacyVisualParts,
    ctx: &mut Ctx,
) -> Visual {
    let path = legacy.path.as_str();
    let origin = Origin::file(path).with_pointer(pointer);
    let config = parts.config.as_ref();
    let layout_pos = config
        .and_then(|c| c.layouts.as_ref())
        .and_then(|l| l.first())
        .and_then(|l| l.position.as_ref());
    let mut out = Visual {
        name: config.and_then(|c| c.name.clone()).unwrap_or_default(),
        position: Position {
            x: f64_or(vc.x.as_ref(), 0.0),
            y: f64_or(vc.y.as_ref(), 0.0),
            z: f64_or(vc.z.as_ref(), 0.0),
            width: f64_or(vc.width.as_ref(), 0.0),
            height: f64_or(vc.height.as_ref(), 0.0),
            tab_order: vc
                .tab_order
                .as_ref()
                .and_then(num_i64)
                .or_else(|| layout_pos.and_then(PositionJson::tab_order_i64)),
            angle: layout_pos.and_then(PositionJson::angle_f64),
        },
        parent_group_name: config.and_then(|c| c.parent_group_name.clone()),
        filters: filters(&parts.filters, path, &format!("{pointer}/filters"), ctx),
        origin: Some(origin.clone()),
        ..Visual::default()
    };
    put_opt(&mut out.extra, "id", vc.id.as_ref());
    put_opt(&mut out.extra, "query", parts.query.as_ref());
    put_opt(
        &mut out.extra,
        "dataTransforms",
        parts.data_transforms.as_ref(),
    );
    put_extra(&mut out.extra, "", &vc.extra);
    let Some(config) = config else {
        return out;
    };
    put_extra(&mut out.extra, "config.", &config.extra);
    if let Some(mobile_layout) = config.layouts.as_ref().and_then(|ls| {
        ls.iter()
            .find(|l| l.id.as_ref().and_then(num_i64) == Some(1))
    }) {
        let mut extra = PropertyBag::new();
        let position = mobile_layout
            .position
            .as_ref()
            .map_or_else(Position::default, |pos| {
                put_extra(&mut extra, "position.", &pos.extra);
                Position {
                    x: pos.x_f64(),
                    y: pos.y_f64(),
                    z: pos.z_f64(),
                    width: pos.width_f64(),
                    height: pos.height_f64(),
                    tab_order: pos.tab_order_i64(),
                    angle: pos.angle_f64(),
                }
            });
        put_extra(&mut extra, "layout.", &mobile_layout.extra);
        let (objects, container_objects) = config
            .single_visual
            .as_ref()
            .map(|sv| {
                (
                    sv.mobile_objects.clone().unwrap_or(Value::Null),
                    sv.mobile_vc_objects.clone().unwrap_or(Value::Null),
                )
            })
            .unwrap_or((Value::Null, Value::Null));
        out.mobile = Some(Box::new(VisualMobileState {
            schema: None,
            position,
            objects,
            container_objects,
            extra,
        }));
    }
    if let Some(group) = &config.single_visual_group {
        out.kind = VisualKind::Group;
        out.display_name = group.display_name.clone();
        out.objects = group.objects.clone().unwrap_or(Value::Null);
        out.is_hidden = group.is_hidden.unwrap_or(false);
        if let Some(mode) = enum_name(group.group_mode.as_ref(), &GROUP_MODES) {
            put_opt(&mut out.extra, "groupMode", Some(&mode));
        }
        put_extra(&mut out.extra, "visualGroup.", &group.extra);
    }
    if let Some(sv) = &config.single_visual {
        out.visual_type = sv.visual_type.clone().unwrap_or_default();
        out.objects = sv.objects.clone().unwrap_or(Value::Null);
        out.container_objects = sv.vc_objects.clone().unwrap_or(Value::Null);
        out.is_hidden |= sv
            .display
            .as_ref()
            .and_then(|d| d.get("mode"))
            .and_then(Value::as_str)
            .is_some_and(|m| m.eq_ignore_ascii_case("hidden"));
        put_opt(
            &mut out.extra,
            "drillFilterOtherVisuals",
            sv.drill_filter_other_visuals.as_ref(),
        );
        put_opt(
            &mut out.extra,
            "isDefaultSort",
            sv.has_default_sort.as_ref(),
        );
        put_extra(&mut out.extra, "singleVisual.", &sv.extra);

        let query = sv.prototype_query.as_ref();
        let aliases = query.map(QueryDefinitionJson::aliases).unwrap_or_default();
        let select: &[QueryExpr] = query.and_then(|q| q.select.as_deref()).unwrap_or_default();
        for (role, list) in sv.projections.iter().flatten() {
            for p in list {
                let query_ref = p.query_ref.clone().unwrap_or_default();
                let item = select
                    .iter()
                    .find(|s| s.name.as_deref() == Some(query_ref.as_str()));
                let field = match item {
                    Some(item) => field_expr(item, &aliases, &origin, ctx),
                    None => {
                        ctx.diags.push(
                            Diagnostic::warning(
                                codes::UNRESOLVED_QUERY_REF,
                                format!(
                                    "projection `{query_ref}` has no prototypeQuery select item"
                                ),
                            )
                            .with_origin(origin.clone()),
                        );
                        FieldExpr::default()
                    }
                };
                let display_name = sv
                    .column_properties
                    .as_ref()
                    .and_then(|c| c.get(&query_ref))
                    .and_then(|c| c.display_name.clone());
                let mut extra = PropertyBag::new();
                put_extra(&mut extra, "", &p.extra);
                out.projections.push(pbi_model::Projection {
                    role: role.clone(),
                    field,
                    native_query_ref: item.and_then(|i| i.native_reference_name.clone()),
                    query_ref,
                    display_name,
                    active: p.active,
                    extra,
                });
            }
        }
        for clause in query
            .and_then(|q| q.order_by.as_ref())
            .into_iter()
            .flatten()
        {
            let Some(expr) = &clause.expression else {
                continue;
            };
            let descending = clause.direction.as_ref().and_then(num_i64) == Some(2);
            out.sort.push(SortItem {
                field: field_expr(expr, &aliases, &origin, ctx),
                direction: if descending {
                    SortDirection::Descending
                } else {
                    SortDirection::Ascending
                },
            });
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Synchronization & conversion back to legacy JSON
// ---------------------------------------------------------------------------

fn encode_json_string<T: Serialize + ?Sized>(value: &T, path: &str) -> Result<Value, PbirError> {
    serde_json::to_string(value)
        .map(Value::String)
        .map_err(|e| PbirError::Serialize {
            path: path.to_owned(),
            message: e.to_string(),
        })
}

fn interaction_code(kind: &InteractionKind) -> Value {
    let code = match kind {
        InteractionKind::DataFilter => Some(1),
        InteractionKind::HighlightFilter => Some(2),
        InteractionKind::NoFilter => Some(3),
        InteractionKind::Unknown(raw) => {
            if raw.eq_ignore_ascii_case("Default") {
                Some(0)
            } else if let Ok(n) = raw.parse::<i64>() {
                Some(n)
            } else {
                return Value::String(raw.clone());
            }
        }
    };
    Value::Number(Number::from(code.unwrap_or(0)))
}

fn collect_field_entities(expr: &FieldExpr, entities: &mut Vec<String>) {
    match expr {
        FieldExpr::Column { entity, .. }
        | FieldExpr::Measure { entity, .. }
        | FieldExpr::HierarchyLevel { entity, .. } => {
            if !entities.iter().any(|e| e == entity) {
                entities.push(entity.clone());
            }
        }
        FieldExpr::Aggregation { expr, .. } => collect_field_entities(expr, entities),
        FieldExpr::Literal(_) | FieldExpr::Unknown(_) => {}
    }
}

/// Converts a [`Visual`] into a legacy visual container and its parsed parts,
/// with all embedded JSON strings (`config`, `filters`, `query`, `dataTransforms`)
/// serialized on the container.
///
/// # Errors
/// [`PbirError::Serialize`] if a numeric coordinate is non-finite or a filter
/// cannot be serialized.
pub fn visual_to_legacy(
    visual: &Visual,
) -> Result<(LegacyVisualContainerJson, LegacyVisualParts), PbirError> {
    let path = format!("legacy visual `{}`", visual.name);
    let mut vc_id: Option<Number> = None;
    let mut pos_extra = JsonMap::new();
    let mut group_mode: Option<Value> = None;
    let mut vg_extra = JsonMap::new();
    let mut drill_filter_other_visuals: Option<bool> = None;
    let mut has_default_sort: Option<bool> = None;
    let mut sv_extra = JsonMap::new();
    let mut config_extra = JsonMap::new();
    let mut query_val: Option<Value> = None;
    let mut data_transforms_val: Option<Value> = None;
    let mut vc_extra = JsonMap::new();

    for (k, prop) in &visual.extra {
        let json = prop.to_json();
        if k == "id" {
            if let Value::Number(n) = json {
                vc_id = Some(n);
            }
        } else if k == "query" {
            if !json.is_null() {
                query_val = Some(json);
            }
        } else if k == "dataTransforms" {
            if !json.is_null() {
                data_transforms_val = Some(json);
            }
        } else if let Some(rest) = k.strip_prefix("position.") {
            pos_extra.insert(rest.to_owned(), json);
        } else if k == "groupMode" {
            group_mode = match json {
                Value::String(ref s) => GROUP_MODES
                    .iter()
                    .find(|(_, name)| name.eq_ignore_ascii_case(s))
                    .map(|(code, _)| Value::Number(Number::from(*code)))
                    .or(Some(json)),
                other => Some(other),
            };
        } else if let Some(rest) = k.strip_prefix("visualGroup.") {
            vg_extra.insert(rest.to_owned(), json);
        } else if k == "drillFilterOtherVisuals" {
            if let Value::Bool(b) = json {
                drill_filter_other_visuals = Some(b);
            } else {
                sv_extra.insert("drillFilterOtherVisuals".to_owned(), json);
            }
        } else if k == "isDefaultSort" {
            if let Value::Bool(b) = json {
                has_default_sort = Some(b);
            } else {
                sv_extra.insert("hasDefaultSort".to_owned(), json);
            }
        } else if let Some(rest) = k.strip_prefix("singleVisual.") {
            sv_extra.insert(rest.to_owned(), json);
        } else if let Some(rest) = k.strip_prefix("config.") {
            config_extra.insert(rest.to_owned(), json);
        } else if k == "howCreated"
            || k == "filterSortOrder"
            || k == "autoSelectVisualType"
            || k == "expansionStates"
            || k == "syncGroup"
            || k.starts_with("visual.")
            || k.starts_with("queryState.")
            || k.starts_with("sortDefinition.")
            || k.starts_with("query.")
        {
            // PBIR-specific extras are not emitted as legacy container keys.
        } else {
            vc_extra.insert(k.clone(), json);
        }
    }

    let layout_pos = position_to_json(&visual.position, pos_extra, &path)?;
    let (single_visual, single_visual_group) = if visual.is_group() {
        let group = LegacyVisualGroupJson {
            display_name: visual.display_name.clone(),
            group_mode,
            is_hidden: visual.is_hidden.then_some(true),
            objects: (!visual.objects.is_null()).then(|| visual.objects.clone()),
            extra: vg_extra,
            ..LegacyVisualGroupJson::default()
        };
        (None, Some(group))
    } else {
        let mut entities = Vec::new();
        for p in &visual.projections {
            collect_field_entities(&p.field, &mut entities);
        }
        for s in &visual.sort {
            collect_field_entities(&s.field, &mut entities);
        }
        let mut aliases: IndexMap<String, String> = IndexMap::new();
        let mut from = Vec::with_capacity(entities.len());
        for (idx, entity) in entities.into_iter().enumerate() {
            let alias = format!("t{idx}");
            from.push(EntitySourceJson {
                name: Some(alias.clone()),
                entity: Some(entity.clone()),
                source_type: Some(Number::from(0)),
                ..EntitySourceJson::default()
            });
            aliases.insert(entity, alias);
        }

        let mut source_ref_for = |entity: &str| {
            if let Some(alias) = aliases.get(entity) {
                QueryExpr {
                    source_ref: Some(SourceRefExpr {
                        source: Some(alias.clone()),
                        ..SourceRefExpr::default()
                    }),
                    ..QueryExpr::default()
                }
            } else {
                QueryExpr::entity_ref(entity)
            }
        };

        let mut projections: IndexMap<String, Vec<LegacyProjectionJson>> = IndexMap::new();
        let mut select: Vec<QueryExpr> = Vec::new();
        let mut column_properties: IndexMap<String, LegacyColumnPropertiesJson> = IndexMap::new();
        for p in &visual.projections {
            let mut p_extra = JsonMap::new();
            for (pk, pv) in &p.extra {
                p_extra.insert(pk.clone(), pv.to_json());
            }
            projections
                .entry(p.role.clone())
                .or_default()
                .push(LegacyProjectionJson {
                    query_ref: (!p.query_ref.is_empty()).then(|| p.query_ref.clone()),
                    active: p.active,
                    extra: p_extra,
                    ..LegacyProjectionJson::default()
                });
            let qref = p.query_ref.as_str();
            if !qref.is_empty() && !select.iter().any(|item| item.name.as_deref() == Some(qref)) {
                let mut expr = field_expr_to_json_with(&p.field, &mut source_ref_for);
                expr.name = Some(qref.to_owned());
                expr.native_reference_name = p.native_query_ref.clone();
                select.push(expr);
            }
            if let Some(display_name) = &p.display_name
                && !qref.is_empty()
            {
                column_properties.insert(
                    qref.to_owned(),
                    LegacyColumnPropertiesJson {
                        display_name: Some(display_name.clone()),
                        ..LegacyColumnPropertiesJson::default()
                    },
                );
            }
        }

        let order_by: Vec<QuerySortClauseJson> = visual
            .sort
            .iter()
            .map(|s| QuerySortClauseJson {
                direction: Some(Number::from(match s.direction {
                    SortDirection::Descending => 2,
                    SortDirection::Ascending => 1,
                })),
                expression: Some(field_expr_to_json_with(&s.field, &mut source_ref_for)),
                ..QuerySortClauseJson::default()
            })
            .collect();

        let prototype_query = if !from.is_empty() || !select.is_empty() || !order_by.is_empty() {
            Some(QueryDefinitionJson {
                version: Some(Number::from(2)),
                from: (!from.is_empty()).then_some(from),
                select: (!select.is_empty()).then_some(select),
                order_by: (!order_by.is_empty()).then_some(order_by),
                ..QueryDefinitionJson::default()
            })
        } else {
            None
        };

        let sv = LegacySingleVisualJson {
            visual_type: (!visual.visual_type.is_empty()).then(|| visual.visual_type.clone()),
            projections: (!projections.is_empty()).then_some(projections),
            prototype_query,
            column_properties: (!column_properties.is_empty()).then_some(column_properties),
            objects: (!visual.objects.is_null()).then(|| visual.objects.clone()),
            vc_objects: (!visual.container_objects.is_null())
                .then(|| visual.container_objects.clone()),
            mobile_objects: visual
                .mobile
                .as_ref()
                .filter(|m| !m.objects.is_null())
                .map(|m| m.objects.clone()),
            mobile_vc_objects: visual
                .mobile
                .as_ref()
                .filter(|m| !m.container_objects.is_null())
                .map(|m| m.container_objects.clone()),
            display: visual
                .is_hidden
                .then(|| serde_json::json!({"mode": "hidden"})),
            drill_filter_other_visuals,
            has_default_sort,
            extra: sv_extra,
            ..LegacySingleVisualJson::default()
        };
        (Some(sv), None)
    };

    let mut layouts = vec![LegacyVisualLayoutJson {
        id: Some(Number::from(0)),
        position: Some(layout_pos),
        ..LegacyVisualLayoutJson::default()
    }];
    if let Some(mobile) = &visual.mobile {
        let mut pos_extra = JsonMap::new();
        let mut layout_extra = JsonMap::new();
        for (k, v) in &mobile.extra {
            if let Some(rest) = k.strip_prefix("position.") {
                pos_extra.insert(rest.to_owned(), v.to_json());
            } else if let Some(rest) = k.strip_prefix("layout.") {
                layout_extra.insert(rest.to_owned(), v.to_json());
            }
        }
        let mpos = position_to_json(&mobile.position, pos_extra, &format!("{path}.mobile"))?;
        layouts.push(LegacyVisualLayoutJson {
            id: Some(Number::from(1)),
            position: Some(mpos),
            extra: layout_extra,
            ..LegacyVisualLayoutJson::default()
        });
    }

    let config = LegacyVisualConfigJson {
        name: (!visual.name.is_empty()).then(|| visual.name.clone()),
        layouts: Some(layouts),
        single_visual,
        single_visual_group,
        parent_group_name: visual.parent_group_name.clone(),
        extra: config_extra,
        ..LegacyVisualConfigJson::default()
    };

    let mut parsed_filters = Vec::with_capacity(visual.filters.len());
    for (i, f) in visual.filters.iter().enumerate() {
        parsed_filters.push(filter_to_json(f, true, &format!("{path} filter #{i}"))?);
    }

    let config_str = encode_json_string(&config, &format!("{path}.config"))?;
    let filters_str = encode_json_string(&parsed_filters, &format!("{path}.filters"))?;
    let query_str = query_val
        .as_ref()
        .map(|q| encode_json_string(q, &format!("{path}.query")))
        .transpose()?;
    let dt_str = data_transforms_val
        .as_ref()
        .map(|d| encode_json_string(d, &format!("{path}.dataTransforms")))
        .transpose()?;

    let vc = LegacyVisualContainerJson {
        id: vc_id,
        x: Some(json_number(visual.position.x, &format!("{path}.x"))?),
        y: Some(json_number(visual.position.y, &format!("{path}.y"))?),
        z: Some(json_number(visual.position.z, &format!("{path}.z"))?),
        width: Some(json_number(
            visual.position.width,
            &format!("{path}.width"),
        )?),
        height: Some(json_number(
            visual.position.height,
            &format!("{path}.height"),
        )?),
        tab_order: visual.position.tab_order.map(Number::from),
        config: Some(config_str),
        filters: Some(filters_str),
        query: query_str,
        data_transforms: dt_str,
        extra: vc_extra,
        ..LegacyVisualContainerJson::default()
    };
    let parts = LegacyVisualParts {
        config: Some(config),
        filters: parsed_filters,
        query: query_val,
        data_transforms: data_transforms_val,
    };
    Ok((vc, parts))
}

fn filters_to_legacy_json(filters: &[Filter], path: &str) -> Result<Vec<FilterJson>, PbirError> {
    let mut out = Vec::with_capacity(filters.len());
    for (i, f) in filters.iter().enumerate() {
        out.push(filter_to_json(f, true, &format!("{path}[{i}]"))?);
    }
    Ok(out)
}

fn rename_legacy_filter_list(
    list: &mut [FilterJson],
    renames: &[Rename],
    path: &str,
) -> Result<bool, PbirError> {
    let mut any_changed = false;
    for (i, filter) in list.iter_mut().enumerate() {
        let mut val = serde_json::to_value(&*filter).map_err(|e| PbirError::Serialize {
            path: format!("{path}[{i}]"),
            message: e.to_string(),
        })?;
        let mut changed = false;
        for rename in renames {
            changed |= rename.apply_to_json(&mut val);
        }
        if changed {
            *filter = serde_json::from_value(val).map_err(|e| PbirError::Serialize {
                path: format!("{path}[{i}]"),
                message: e.to_string(),
            })?;
            any_changed = true;
        }
    }
    Ok(any_changed)
}

fn rename_legacy_value(value: &mut Value, renames: &[Rename]) -> bool {
    let mut changed = false;
    for rename in renames {
        let mut aliases: IndexMap<String, String> = IndexMap::new();
        if !matches!(rename, Rename::Table { .. }) {
            collect_legacy_aliases(value, &mut aliases);
        }
        changed |= rewrite_legacy_select_names(value, rename, &aliases);
        changed |= rewrite_column_properties_keys(value, rename);
        changed |= rewrite_data_transforms_selects(value, rename);
        changed |= rename.apply_to_json(value);
    }
    changed
}

fn collect_legacy_aliases(value: &Value, aliases: &mut IndexMap<String, String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Array(sources)) = map.get("From") {
                for s in sources {
                    if let (Some(Value::String(name)), Some(Value::String(entity))) =
                        (s.get("Name"), s.get("Entity"))
                    {
                        aliases.insert(name.clone(), entity.clone());
                    }
                }
            }
            for child in map.values() {
                collect_legacy_aliases(child, aliases);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_legacy_aliases(child, aliases);
            }
        }
        _ => {}
    }
}

fn resolve_legacy_entity(expression: &Value, aliases: &IndexMap<String, String>) -> Option<String> {
    let source_ref = expression.get("SourceRef")?;
    if let Some(entity) = source_ref.get("Entity").and_then(Value::as_str) {
        return Some(entity.to_owned());
    }
    source_ref
        .get("Source")
        .and_then(Value::as_str)
        .and_then(|alias| aliases.get(alias).cloned())
}

fn rewrite_legacy_select_names(
    value: &mut Value,
    rename: &Rename,
    aliases: &IndexMap<String, String>,
) -> bool {
    match value {
        Value::Object(map) => {
            let mut changed = false;
            if let Some(Value::Array(items)) = map.get_mut("Select") {
                for item in items {
                    let Value::Object(obj) = item else {
                        continue;
                    };
                    if let Rename::Column { table, old, new }
                    | Rename::Measure { table, old, new } = rename
                    {
                        let kind = if matches!(rename, Rename::Column { .. }) {
                            "Column"
                        } else {
                            "Measure"
                        };
                        let matches_field = |f: &Value| {
                            let entity = f
                                .get("Expression")
                                .and_then(|e| resolve_legacy_entity(e, aliases));
                            let prop = f.get("Property").and_then(Value::as_str);
                            entity.is_some_and(|e| names_eq(&e, table))
                                && prop.is_some_and(|p| names_eq(p, old))
                        };
                        let plain = obj.get(kind).is_some_and(matches_field);
                        let aggregated = kind == "Column"
                            && obj
                                .get("Aggregation")
                                .and_then(|a| a.get("Expression"))
                                .and_then(|e| e.get("Column"))
                                .is_some_and(matches_field);
                        if (plain || aggregated)
                            && let Some(Value::String(native)) = obj.get_mut("NativeReferenceName")
                            && let Some(renamed) =
                                renamed_native_query_ref(native, old, new, aggregated)
                        {
                            *native = renamed;
                            changed = true;
                        }
                    }
                    if (obj.contains_key("Column")
                        || obj.contains_key("Measure")
                        || obj.contains_key("Aggregation")
                        || obj.contains_key("HierarchyLevel"))
                        && let Some(Value::String(name)) = obj.get_mut("Name")
                        && let Some(rewritten) = rename.apply_to_query_ref(name)
                    {
                        *name = rewritten;
                        changed = true;
                    }
                }
            }
            for child in map.values_mut() {
                changed |= rewrite_legacy_select_names(child, rename, aliases);
            }
            changed
        }
        Value::Array(items) => items.iter_mut().fold(false, |acc, v| {
            rewrite_legacy_select_names(v, rename, aliases) | acc
        }),
        _ => false,
    }
}

fn rewrite_column_properties_keys(value: &mut Value, rename: &Rename) -> bool {
    match value {
        Value::Object(map) => {
            let mut changed = false;
            if let Some(Value::Object(cols)) = map.get_mut("columnProperties") {
                let needs_change = cols.keys().any(|k| rename.apply_to_query_ref(k).is_some());
                if needs_change {
                    let old_cols = std::mem::take(cols);
                    for (k, v) in old_cols {
                        let new_k = rename.apply_to_query_ref(&k).unwrap_or(k);
                        cols.insert(new_k, v);
                    }
                    changed = true;
                }
            }
            for child in map.values_mut() {
                changed |= rewrite_column_properties_keys(child, rename);
            }
            changed
        }
        Value::Array(items) => items.iter_mut().fold(false, |acc, v| {
            rewrite_column_properties_keys(v, rename) | acc
        }),
        _ => false,
    }
}

fn rewrite_data_transforms_selects(value: &mut Value, rename: &Rename) -> bool {
    let mut changed = false;
    if let Some(Value::Array(selects)) = value.get_mut("selects") {
        for sel in selects {
            if let Some(Value::String(qn)) = sel.get_mut("queryName")
                && let Some(rewritten) = rename.apply_to_query_ref(qn)
            {
                *qn = rewritten;
                changed = true;
            }
        }
    }
    changed
}

impl LegacyReport {
    fn section_mut(
        &mut self,
        page_name: &str,
    ) -> Option<(&mut LegacySectionJson, &mut LegacySectionParts)> {
        let sections = self.layout.sections.as_mut()?;
        let idx = sections
            .iter()
            .position(|s| s.name.as_deref() == Some(page_name))?;
        while self.sections.len() <= idx {
            self.sections.push(LegacySectionParts::default());
        }
        Some((&mut sections[idx], &mut self.sections[idx]))
    }

    fn visual_mut(
        &mut self,
        page_name: &str,
        visual_name: &str,
    ) -> Option<(&mut LegacyVisualContainerJson, &mut LegacyVisualParts)> {
        let (section, sec_parts) = self.section_mut(page_name)?;
        let containers = section.visual_containers.as_mut()?;
        while sec_parts.visuals.len() < containers.len() {
            sec_parts.visuals.push(LegacyVisualParts::default());
        }
        let idx = sec_parts.visuals.iter().position(|vp| {
            vp.config.as_ref().and_then(|c| c.name.as_deref()) == Some(visual_name)
        })?;
        Some((&mut containers[idx], &mut sec_parts.visuals[idx]))
    }

    /// Rewrites table, column and measure references throughout the legacy
    /// layout (`filters`, `visualContainers[].config`, `query`,
    /// `dataTransforms`) and re-serializes any modified embedded JSON strings.
    ///
    /// # Errors
    /// [`PbirError::Serialize`] if an updated value cannot be serialized back.
    pub fn apply_renames(&mut self, renames: &[Rename]) -> Result<(), PbirError> {
        if renames.is_empty() {
            return Ok(());
        }
        let report_path = self.path.clone();
        if rename_legacy_filter_list(
            &mut self.filters,
            renames,
            &format!("{report_path}#filters"),
        )? {
            self.layout.filters = Some(encode_json_string(
                &self.filters,
                &format!("{report_path}#filters"),
            )?);
        }
        let Some(sections) = self.layout.sections.as_mut() else {
            return Ok(());
        };
        for (si, section) in sections.iter_mut().enumerate() {
            let Some(sec_parts) = self.sections.get_mut(si) else {
                continue;
            };
            let sec_path = format!("{report_path}#sections/{si}");
            if rename_legacy_filter_list(
                &mut sec_parts.filters,
                renames,
                &format!("{sec_path}/filters"),
            )? {
                section.filters = Some(encode_json_string(
                    &sec_parts.filters,
                    &format!("{sec_path}/filters"),
                )?);
            }
            for (vi, vc) in section.visual_containers.iter_mut().flatten().enumerate() {
                let Some(vp) = sec_parts.visuals.get_mut(vi) else {
                    continue;
                };
                let vc_path = format!("{sec_path}/visualContainers/{vi}");
                if rename_legacy_filter_list(
                    &mut vp.filters,
                    renames,
                    &format!("{vc_path}/filters"),
                )? {
                    vc.filters = Some(encode_json_string(
                        &vp.filters,
                        &format!("{vc_path}/filters"),
                    )?);
                }
                if let Some(cfg) = &mut vp.config {
                    let mut val =
                        serde_json::to_value(&*cfg).map_err(|e| PbirError::Serialize {
                            path: format!("{vc_path}/config"),
                            message: e.to_string(),
                        })?;
                    if rename_legacy_value(&mut val, renames) {
                        *cfg = serde_json::from_value(val).map_err(|e| PbirError::Serialize {
                            path: format!("{vc_path}/config"),
                            message: e.to_string(),
                        })?;
                        vc.config = Some(encode_json_string(cfg, &format!("{vc_path}/config"))?);
                    }
                }
                if let Some(q) = &mut vp.query
                    && rename_legacy_value(q, renames)
                {
                    vc.query = Some(encode_json_string(q, &format!("{vc_path}/query"))?);
                }
                if let Some(dt) = &mut vp.data_transforms
                    && rename_legacy_value(dt, renames)
                {
                    vc.data_transforms = Some(encode_json_string(
                        dt,
                        &format!("{vc_path}/dataTransforms"),
                    )?);
                }
            }
        }
        Ok(())
    }

    /// Updates a visual's position in both the container and `config.layouts[0]`.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page or visual is not found, or
    /// [`PbirError::Serialize`] on non-finite coordinates or encoding failures.
    pub fn patch_visual_position(
        &mut self,
        page_name: &str,
        visual_name: &str,
        old: &Position,
        new: &Position,
    ) -> Result<(), PbirError> {
        let path = format!("legacy visual `{visual_name}` on page `{page_name}`");
        let (vc, vp) = self.visual_mut(page_name, visual_name).ok_or_else(|| {
            PbirError::Legacy(format!(
                "visual `{visual_name}` on page `{page_name}` not found"
            ))
        })?;
        for (slot, a, b, axis) in [
            (&mut vc.x, old.x, new.x, "x"),
            (&mut vc.y, old.y, new.y, "y"),
            (&mut vc.z, old.z, new.z, "z"),
            (&mut vc.width, old.width, new.width, "width"),
            (&mut vc.height, old.height, new.height, "height"),
        ] {
            if a != b {
                *slot = Some(json_number(b, &format!("{path}.{axis}"))?);
            }
        }
        if old.tab_order != new.tab_order {
            vc.tab_order = new.tab_order.map(Number::from);
        }
        if let Some(cfg) = &mut vp.config {
            let layouts = cfg.layouts.get_or_insert_with(Vec::new);
            if layouts.is_empty() {
                layouts.push(LegacyVisualLayoutJson {
                    id: Some(Number::from(0)),
                    position: Some(position_to_json(new, JsonMap::new(), &path)?),
                    ..LegacyVisualLayoutJson::default()
                });
            } else if let Some(first) = layouts.first_mut() {
                let pos = first.position.get_or_insert_with(PositionJson::default);
                for (slot, a, b, axis) in [
                    (&mut pos.x, old.x, new.x, "x"),
                    (&mut pos.y, old.y, new.y, "y"),
                    (&mut pos.z, old.z, new.z, "z"),
                    (&mut pos.width, old.width, new.width, "width"),
                    (&mut pos.height, old.height, new.height, "height"),
                ] {
                    if a != b {
                        *slot = Some(json_number(b, &format!("{path}.{axis}"))?);
                    }
                }
                if old.tab_order != new.tab_order {
                    pos.tab_order = new.tab_order.map(Number::from);
                }
                if old.angle != new.angle {
                    pos.angle = new
                        .angle
                        .map(|a| json_number(a, &format!("{path}.angle")))
                        .transpose()?;
                }
            }
            vc.config = Some(encode_json_string(cfg, &format!("{path}.config"))?);
        }
        Ok(())
    }

    /// Updates an existing visual's `objects`, `vcObjects` and/or `filters`.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page/visual is missing or [`PbirError::Serialize`]
    /// if serialization fails.
    pub fn sync_visual_state(
        &mut self,
        page_name: &str,
        visual: &Visual,
        objects_changed: bool,
        container_objects_changed: bool,
        filters_changed: bool,
    ) -> Result<(), PbirError> {
        let visual_name = visual.name.clone();
        let path = format!("legacy visual `{visual_name}` on page `{page_name}`");
        let (vc, vp) = self.visual_mut(page_name, &visual_name).ok_or_else(|| {
            PbirError::Legacy(format!(
                "visual `{visual_name}` on page `{page_name}` not found"
            ))
        })?;
        if objects_changed || container_objects_changed {
            let cfg = vp
                .config
                .as_mut()
                .ok_or_else(|| PbirError::Legacy(format!("{path} has no config")))?;
            if visual.is_group() {
                if objects_changed {
                    let group = cfg.single_visual_group.as_mut().ok_or_else(|| {
                        PbirError::Legacy(format!("{path} has no singleVisualGroup"))
                    })?;
                    group.objects = (!visual.objects.is_null()).then(|| visual.objects.clone());
                }
            } else {
                let sv = cfg
                    .single_visual
                    .as_mut()
                    .ok_or_else(|| PbirError::Legacy(format!("{path} has no singleVisual")))?;
                if objects_changed {
                    sv.objects = (!visual.objects.is_null()).then(|| visual.objects.clone());
                }
                if container_objects_changed {
                    sv.vc_objects = (!visual.container_objects.is_null())
                        .then(|| visual.container_objects.clone());
                }
            }
            vc.config = Some(encode_json_string(cfg, &format!("{path}.config"))?);
        }
        if filters_changed {
            vp.filters = filters_to_legacy_json(&visual.filters, &format!("{path}.filters"))?;
            vc.filters = Some(encode_json_string(&vp.filters, &format!("{path}.filters"))?);
        }
        Ok(())
    }

    /// Syncs a visual's mobile layout (`layouts[id = 1]`, `mobileObjects`,
    /// `mobileVcObjects`), preserving `id = 0` (desktop) and other layout entries.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page/visual is missing or [`PbirError::Serialize`]
    /// if serialization fails.
    pub fn sync_visual_mobile(
        &mut self,
        page_name: &str,
        visual: &Visual,
    ) -> Result<(), PbirError> {
        let visual_name = visual.name.clone();
        let path = format!("legacy visual `{visual_name}` on page `{page_name}`");
        let (vc, vp) = self.visual_mut(page_name, &visual_name).ok_or_else(|| {
            PbirError::Legacy(format!(
                "visual `{visual_name}` on page `{page_name}` not found"
            ))
        })?;
        let cfg = vp
            .config
            .as_mut()
            .ok_or_else(|| PbirError::Legacy(format!("{path} has no config")))?;
        let layouts = cfg.layouts.get_or_insert_with(Vec::new);
        if let Some(mobile) = &visual.mobile {
            let mut pos_extra = JsonMap::new();
            for (k, v) in &mobile.extra {
                if let Some(rest) = k.strip_prefix("position.") {
                    pos_extra.insert(rest.to_owned(), v.to_json());
                }
            }
            let mpos = position_to_json(&mobile.position, pos_extra, &format!("{path}.mobile"))?;
            if let Some(existing) = layouts
                .iter_mut()
                .find(|l| l.id.as_ref().and_then(num_i64) == Some(1))
            {
                existing.position = Some(mpos);
            } else {
                layouts.push(LegacyVisualLayoutJson {
                    id: Some(Number::from(1)),
                    position: Some(mpos),
                    ..LegacyVisualLayoutJson::default()
                });
            }
            if let Some(sv) = cfg.single_visual.as_mut() {
                sv.mobile_objects = (!mobile.objects.is_null()).then(|| mobile.objects.clone());
                sv.mobile_vc_objects =
                    (!mobile.container_objects.is_null()).then(|| mobile.container_objects.clone());
            }
        } else {
            layouts.retain(|l| l.id.as_ref().and_then(num_i64) != Some(1));
            if let Some(sv) = cfg.single_visual.as_mut() {
                sv.mobile_objects = None;
                sv.mobile_vc_objects = None;
            }
        }
        vc.config = Some(encode_json_string(cfg, &format!("{path}.config"))?);
        Ok(())
    }

    /// Updates a visual's `visualType` and/or `projections` in `Report/Layout`
    /// and removes cached `query` and `dataTransforms` so Power BI Desktop
    /// regenerates the query on open.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page/visual is missing or [`PbirError::Serialize`]
    /// if serialization fails.
    pub fn sync_visual_type_and_projections(
        &mut self,
        page_name: &str,
        visual: &Visual,
        visual_type_changed: bool,
        projections_changed: bool,
    ) -> Result<(), PbirError> {
        if !visual_type_changed && !projections_changed {
            return Ok(());
        }
        let visual_name = visual.name.clone();
        let path = format!("legacy visual `{visual_name}` on page `{page_name}`");
        let (vc, vp) = self.visual_mut(page_name, &visual_name).ok_or_else(|| {
            PbirError::Legacy(format!(
                "visual `{visual_name}` on page `{page_name}` not found"
            ))
        })?;
        let cfg = vp
            .config
            .as_mut()
            .ok_or_else(|| PbirError::Legacy(format!("{path} has no config")))?;
        if let Some(sv) = cfg.single_visual.as_mut() {
            if visual_type_changed {
                sv.visual_type = Some(visual.visual_type.clone());
            }
            if projections_changed {
                let mut projections: IndexMap<String, Vec<LegacyProjectionJson>> = IndexMap::new();
                for p in &visual.projections {
                    let mut p_extra = JsonMap::new();
                    for (pk, pv) in &p.extra {
                        p_extra.insert(pk.clone(), pv.to_json());
                    }
                    projections
                        .entry(p.role.clone())
                        .or_default()
                        .push(LegacyProjectionJson {
                            query_ref: (!p.query_ref.is_empty()).then(|| p.query_ref.clone()),
                            active: p.active,
                            extra: p_extra,
                            ..LegacyProjectionJson::default()
                        });
                }
                sv.projections = (!projections.is_empty()).then_some(projections);
            }
        }
        // Clear cached query and dataTransforms so Power BI Desktop regenerates them.
        vp.query = None;
        vc.query = None;
        vp.data_transforms = None;
        vc.data_transforms = None;
        vc.config = Some(encode_json_string(cfg, &format!("{path}.config"))?);
        Ok(())
    }

    /// Removes a visual container (and its parts) from the named section.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page or visual is not found.
    pub fn remove_visual(&mut self, page_name: &str, visual_name: &str) -> Result<(), PbirError> {
        let (section, sec_parts) = self
            .section_mut(page_name)
            .ok_or_else(|| PbirError::Legacy(format!("page `{page_name}` not found")))?;
        let containers = section
            .visual_containers
            .as_mut()
            .ok_or_else(|| PbirError::Legacy(format!("page `{page_name}` has no visuals")))?;
        let idx = sec_parts
            .visuals
            .iter()
            .position(|vp| vp.config.as_ref().and_then(|c| c.name.as_deref()) == Some(visual_name))
            .ok_or_else(|| {
                PbirError::Legacy(format!(
                    "visual `{visual_name}` on page `{page_name}` not found"
                ))
            })?;
        containers.remove(idx);
        sec_parts.visuals.remove(idx);
        Ok(())
    }

    /// Appends a new visual container to the named section.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page is not found, or [`PbirError::Serialize`]
    /// if the visual cannot be serialized.
    pub fn add_visual(&mut self, page_name: &str, visual: &Visual) -> Result<(), PbirError> {
        let (vc, parts) = visual_to_legacy(visual)?;
        let (section, sec_parts) = self
            .section_mut(page_name)
            .ok_or_else(|| PbirError::Legacy(format!("page `{page_name}` not found")))?;
        let containers = section.visual_containers.get_or_insert_with(Vec::new);
        while sec_parts.visuals.len() < containers.len() {
            sec_parts.visuals.push(LegacyVisualParts::default());
        }
        containers.push(vc);
        sec_parts.visuals.push(parts);
        Ok(())
    }

    /// Replaces `relationships` in the named section's `config` and
    /// re-serializes `section.config`.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page is not found, or [`PbirError::Serialize`]
    /// if serialization fails.
    pub fn set_page_interactions(
        &mut self,
        page_name: &str,
        interactions: &[VisualInteraction],
    ) -> Result<(), PbirError> {
        let (section, sec_parts) = self
            .section_mut(page_name)
            .ok_or_else(|| PbirError::Legacy(format!("page `{page_name}` not found")))?;
        if interactions.is_empty()
            && sec_parts
                .config
                .as_ref()
                .and_then(|c| c.relationships.as_ref())
                .is_none_or(Vec::is_empty)
        {
            return Ok(());
        }
        let cfg = sec_parts
            .config
            .get_or_insert_with(LegacySectionConfigJson::default);
        let existing = cfg.relationships.take().unwrap_or_default();
        let next: Vec<LegacyRelationshipJson> = interactions
            .iter()
            .map(|vi| {
                if let Some(prev) = existing.iter().find(|r| {
                    r.source.as_deref() == Some(vi.source.as_str())
                        && r.target.as_deref() == Some(vi.target.as_str())
                        && interaction_kind(
                            &enum_name(r.interaction_type.as_ref(), &INTERACTIONS)
                                .unwrap_or_else(|| "Default".into()),
                        ) == vi.kind
                }) {
                    return prev.clone();
                }
                LegacyRelationshipJson {
                    source: Some(vi.source.clone()),
                    target: Some(vi.target.clone()),
                    interaction_type: Some(interaction_code(&vi.kind)),
                    ..LegacyRelationshipJson::default()
                }
            })
            .collect();
        cfg.relationships = (!next.is_empty()).then_some(next);
        section.config = Some(encode_json_string(
            cfg,
            &format!("legacy page `{page_name}`.config"),
        )?);
        Ok(())
    }

    /// Updates report-level filters and re-serializes `layout.filters`.
    ///
    /// # Errors
    /// [`PbirError::Serialize`] if a filter cannot be serialized.
    pub fn set_report_filters(&mut self, filters: &[Filter]) -> Result<(), PbirError> {
        self.filters = filters_to_legacy_json(filters, "legacy report filters")?;
        self.layout.filters = Some(encode_json_string(&self.filters, "legacy report filters")?);
        Ok(())
    }

    /// Updates page-level filters and re-serializes `section.filters`.
    ///
    /// # Errors
    /// [`PbirError::Legacy`] if the page is not found, or [`PbirError::Serialize`]
    /// if a filter cannot be serialized.
    pub fn set_page_filters(
        &mut self,
        page_name: &str,
        filters: &[Filter],
    ) -> Result<(), PbirError> {
        let path = format!("legacy page `{page_name}` filters");
        let parsed = filters_to_legacy_json(filters, &path)?;
        let (section, sec_parts) = self
            .section_mut(page_name)
            .ok_or_else(|| PbirError::Legacy(format!("page `{page_name}` not found")))?;
        sec_parts.filters = parsed;
        section.filters = Some(encode_json_string(&sec_parts.filters, &path)?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_and_utf16() {
        let text = r#"{"sections":[]}"#;
        assert_eq!(decode_text(text.as_bytes()).unwrap().1, TextEncoding::Utf8);
        let le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let (decoded, enc) = decode_text(&le).unwrap();
        assert_eq!((decoded.as_str(), enc), (text, TextEncoding::Utf16Le));
        let mut bom = vec![0xFF, 0xFE];
        bom.extend_from_slice(&le);
        assert_eq!(decode_text(&bom).unwrap().1, TextEncoding::Utf16LeBom);
        let be: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        assert_eq!(decode_text(&be).unwrap().0, text);
        assert!(decode_text(&le[..le.len() - 1]).is_err());
        assert!(decode_text(&[0xFF, 0xFE, 0x00, 0xD8]).is_err());
        assert!(decode_text(&[0xC3, 0x28]).is_err());
    }

    #[test]
    fn enum_codes_map_to_names() {
        assert_eq!(
            enum_name(Some(&serde_json::json!(1)), &DISPLAY_OPTIONS).as_deref(),
            Some("FitToPage")
        );
        assert_eq!(
            enum_name(Some(&serde_json::json!(9)), &DISPLAY_OPTIONS).as_deref(),
            Some("9")
        );
        assert_eq!(
            enum_name(Some(&serde_json::json!("FitToWidth")), &DISPLAY_OPTIONS).as_deref(),
            Some("FitToWidth")
        );
    }

    #[test]
    fn legacy_mobile_layout_round_trips_and_preserves_desktop_and_tablet() {
        let config_val = serde_json::json!({
            "name": "v1",
            "layouts": [
                {"id": 0, "position": {"x": 10, "y": 20, "z": 1000, "width": 300, "height": 200}},
                {"id": 1, "position": {"x": 0, "y": 40, "z": 1000, "width": 324, "height": 120, "tabOrder": 2}},
                {"id": 2, "position": {"x": 5, "y": 5, "z": 1000, "width": 500, "height": 300}}
            ],
            "singleVisual": {
                "visualType": "card",
                "mobileObjects": {"labels": [{"properties": {}}]},
                "mobileVcObjects": {"title": [{"properties": {}}]}
            }
        });
        let layout_json = serde_json::json!({
            "id": 0,
            "sections": [{
                "name": "p1",
                "displayName": "Page 1",
                "visualContainers": [{
                    "x": 10, "y": 20, "z": 1000, "width": 300, "height": 200,
                    "config": serde_json::to_string(&config_val).unwrap()
                }]
            }]
        });
        let bytes = serde_json::to_vec(&layout_json).unwrap();
        let mut legacy = read_legacy_layout(&bytes).unwrap();
        let (ast, diags) = legacy_to_report_ast(&legacy);
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");

        let mut v1 = ast.pages[0].visual("v1").unwrap().clone();
        let mobile = v1.mobile.as_ref().expect("PhonePortrait layout id=1");
        assert_eq!(mobile.position.x, 0.0);
        assert_eq!(mobile.position.y, 40.0);
        assert_eq!(mobile.position.width, 324.0);
        assert_eq!(mobile.position.height, 120.0);
        assert_eq!(mobile.position.tab_order, Some(2));
        assert!(!mobile.objects.is_null());
        assert!(!mobile.container_objects.is_null());

        // Update mobile position and sync: desktop (id=0) and tablet (id=2) must remain intact.
        v1.mobile.as_mut().unwrap().position.y = 80.0;
        legacy.sync_visual_mobile("p1", &v1).unwrap();
        let (_, vp) = legacy.visual_mut("p1", "v1").unwrap();
        let layouts = vp.config.as_ref().unwrap().layouts.as_ref().unwrap();
        assert_eq!(layouts.len(), 3);
        assert_eq!(layouts[0].id.as_ref().and_then(num_i64), Some(0));
        assert_eq!(layouts[1].position.as_ref().unwrap().y_f64(), 80.0);
        assert_eq!(layouts[2].id.as_ref().and_then(num_i64), Some(2));

        // Clear mobile layout: id=1 and mobileObjects/mobileVcObjects are removed, id=0 and id=2 stay.
        v1.mobile = None;
        legacy.sync_visual_mobile("p1", &v1).unwrap();
        let (_, vp) = legacy.visual_mut("p1", "v1").unwrap();
        let cfg = vp.config.as_ref().unwrap();
        let layouts = cfg.layouts.as_ref().unwrap();
        assert_eq!(layouts.len(), 2);
        assert!(
            layouts
                .iter()
                .all(|l| l.id.as_ref().and_then(num_i64) != Some(1))
        );
        let sv = cfg.single_visual.as_ref().unwrap();
        assert!(sv.mobile_objects.is_none());
        assert!(sv.mobile_vc_objects.is_none());
    }
}
