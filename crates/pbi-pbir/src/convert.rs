//! Conversion of PBIR (and, via shared helpers, legacy layouts) into the
//! format-agnostic report AST of `pbi-model`.

use indexmap::IndexMap;
use pbi_model::{
    AggregationFunction, Annotation, ComparisonKind, Condition, DatasetReference, Diagnostic,
    DisplayOption, FieldExpr, Filter, FilterKind, InteractionKind, Literal, MeasureReference,
    Origin, Page, Position, Projection, PropValue, PropertyBag, PropertyVariation, Report,
    ReportMeasure, ResourceItem, ResourcePackage, ResourceRef, SortDirection, SortItem, ThemeRef,
    Visual, VisualInteraction, VisualKind, VisualMobileState,
};
use serde::Serialize;
use serde_json::{Number, Value};

use crate::error::{PbirError, codes};
use crate::json::{JsonMap, num_f64, num_i64};
use crate::pbir::{
    AnnotationJson, DefinitionPbir, FilterConfigJson, FilterJson, MOBILE_STATE_SCHEMA,
    PositionJson, ProjectionJson, ProjectionStateJson, ReportExtensionsJson, ResourcePackageJson,
    SortDefinitionJson, SortJson, ThemeCollectionJson, ThemeMetadataJson, VisualContainerJson,
    VisualContainerMobileStateJson, VisualGroupJson, VisualJson, VisualQueryJson,
    schema_kind_version,
};
use crate::query::{
    AggregationExpr, BetweenExpr, BinaryExpr, ComparisonExpr, ExprKind, HierarchyExpr,
    HierarchyLevelExpr, InExpr, PropertyExpr, PropertyVariationSourceExpr, QueryExpr,
    SourceAliases, SourceRefExpr, UnaryExpr,
};
use crate::reader::{DEFINITION_PBIR, PbirPage, PbirReport, PbirVisual, REPORT_JSON, VERSION_JSON};

/// Collects conversion diagnostics.
#[derive(Debug, Default)]
pub(crate) struct Ctx {
    pub diags: Vec<Diagnostic>,
}

impl Ctx {
    pub(crate) fn warn(&mut self, code: &str, message: String, origin: &Origin) {
        self.diags
            .push(Diagnostic::warning(code, message).with_origin(origin.clone()));
    }
}

/// Verbatim JSON of a typed value (`Null` if it cannot be serialized).
pub(crate) fn raw<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Adds `prefix + key → value` for every entry of `map`.
pub(crate) fn put_extra(bag: &mut PropertyBag, prefix: &str, map: &JsonMap) {
    for (k, v) in map {
        bag.insert(format!("{prefix}{k}"), PropValue::Json(v.clone()));
    }
}

/// Adds `key → value` if `value` is present.
pub(crate) fn put_opt<T: Serialize>(bag: &mut PropertyBag, key: &str, value: Option<&T>) {
    if let Some(v) = value {
        bag.insert(key.to_owned(), PropValue::Json(raw(v)));
    }
}

pub(crate) fn annotations(list: Option<&Vec<AnnotationJson>>) -> Vec<Annotation> {
    list.into_iter()
        .flatten()
        .map(|a| Annotation {
            name: a.name.clone().unwrap_or_default(),
            value: a.value.clone().unwrap_or_default(),
        })
        .collect()
}

/// Table of a `SourceRef` expression, resolving `Source` aliases.
fn source_entity(
    expr: &QueryExpr,
    aliases: &SourceAliases,
    origin: &Origin,
    ctx: &mut Ctx,
) -> Option<String> {
    let source_ref = expr.source_ref.as_ref()?;
    if let Some(entity) = &source_ref.entity {
        return Some(entity.clone());
    }
    let alias = source_ref.source.as_deref()?;
    match aliases.get(alias) {
        Some(entity) => Some(entity.to_owned()),
        None => {
            ctx.warn(
                codes::UNRESOLVED_ALIAS,
                format!("source alias `{alias}` is not declared in From"),
                origin,
            );
            None
        }
    }
}

/// Converts a semantic-query field expression. Unsupported shapes become
/// [`FieldExpr::Unknown`] with the source JSON.
pub(crate) fn field_expr(
    expr: &QueryExpr,
    aliases: &SourceAliases,
    origin: &Origin,
    ctx: &mut Ctx,
) -> FieldExpr {
    let unknown = || FieldExpr::Unknown(raw(expr));
    match expr.kind() {
        ExprKind::Column(p) | ExprKind::Measure(p) => {
            let entity = p
                .expression
                .as_deref()
                .and_then(|e| source_entity(e, aliases, origin, ctx));
            match (entity, &p.property) {
                (Some(entity), Some(property)) if expr.column.is_some() => {
                    FieldExpr::column(entity, property.clone())
                }
                (Some(entity), Some(property)) => FieldExpr::measure(entity, property.clone()),
                _ => unknown(),
            }
        }
        ExprKind::Aggregation(a) => {
            let code = a.function.as_ref().and_then(num_i64);
            match (a.expression.as_deref(), code) {
                (Some(inner), Some(code)) => FieldExpr::aggregation(
                    field_expr(inner, aliases, origin, ctx),
                    AggregationFunction::from_code(code),
                ),
                _ => unknown(),
            }
        }
        ExprKind::HierarchyLevel(hl) => {
            hierarchy_level(hl, aliases, origin, ctx).unwrap_or_else(unknown)
        }
        ExprKind::Literal(l) => match &l.value {
            Some(v) => FieldExpr::Literal(Literal::new(v.clone())),
            None => unknown(),
        },
        _ => unknown(),
    }
}

fn hierarchy_level(
    hl: &crate::query::HierarchyLevelExpr,
    aliases: &SourceAliases,
    origin: &Origin,
    ctx: &mut Ctx,
) -> Option<FieldExpr> {
    let level = hl.level.clone()?;
    let h = hl.expression.as_deref()?.hierarchy.as_ref()?;
    let hierarchy = h.hierarchy.clone()?;
    let source = h.expression.as_deref()?;
    let (entity, variation) = match source.kind() {
        ExprKind::SourceRef(_) => (source_entity(source, aliases, origin, ctx)?, None),
        ExprKind::PropertyVariationSource(pvs) => (
            source_entity(pvs.expression.as_deref()?, aliases, origin, ctx)?,
            Some(PropertyVariation {
                name: pvs.name.clone().unwrap_or_default(),
                property: pvs.property.clone().unwrap_or_default(),
            }),
        ),
        _ => return None,
    };
    Some(FieldExpr::HierarchyLevel {
        entity,
        hierarchy,
        level,
        variation,
    })
}

/// Converts a filter condition. Unsupported shapes become
/// [`Condition::Unknown`] with the source JSON.
pub(crate) fn condition(
    expr: &QueryExpr,
    aliases: &SourceAliases,
    origin: &Origin,
    ctx: &mut Ctx,
) -> Condition {
    let unknown = || Condition::Unknown(raw(expr));
    let fe = |e: &QueryExpr, ctx: &mut Ctx| field_expr(e, aliases, origin, ctx);
    match expr.kind() {
        ExprKind::In(i) => {
            if i.table.is_some() {
                return unknown();
            }
            let Some(expressions) = &i.expressions else {
                return unknown();
            };
            let mut values = Vec::new();
            for row in i.values.iter().flatten() {
                let mut tuple = Vec::with_capacity(row.len());
                for v in row {
                    match v.literal.as_ref().and_then(|l| l.value.as_ref()) {
                        Some(text) => tuple.push(Literal::new(text.clone())),
                        None => return unknown(),
                    }
                }
                values.push(tuple);
            }
            Condition::In {
                exprs: expressions.iter().map(|e| fe(e, ctx)).collect(),
                values,
            }
        }
        ExprKind::Comparison(c) => {
            let kind = c
                .comparison_kind
                .as_ref()
                .and_then(num_i64)
                .and_then(ComparisonKind::from_code);
            match (kind, c.left.as_deref(), c.right.as_deref()) {
                (Some(kind), Some(l), Some(r)) => Condition::Comparison {
                    kind,
                    left: fe(l, ctx),
                    right: fe(r, ctx),
                },
                _ => unknown(),
            }
        }
        ExprKind::And(b) | ExprKind::Or(b) => match (b.left.as_deref(), b.right.as_deref()) {
            (Some(l), Some(r)) => {
                let l = Box::new(condition(l, aliases, origin, ctx));
                let r = Box::new(condition(r, aliases, origin, ctx));
                if expr.and.is_some() {
                    Condition::And(l, r)
                } else {
                    Condition::Or(l, r)
                }
            }
            _ => unknown(),
        },
        ExprKind::Not(u) => match u.expression.as_deref() {
            Some(inner) => Condition::Not(Box::new(condition(inner, aliases, origin, ctx))),
            None => unknown(),
        },
        ExprKind::Contains(b) | ExprKind::StartsWith(b) => {
            match (b.left.as_deref(), b.right.as_deref()) {
                (Some(l), Some(r)) => {
                    let left = fe(l, ctx);
                    let right = fe(r, ctx);
                    if expr.contains.is_some() {
                        Condition::Contains { left, right }
                    } else {
                        Condition::StartsWith { left, right }
                    }
                }
                _ => unknown(),
            }
        }
        ExprKind::Between(b) => match (
            b.expression.as_deref(),
            b.lower_bound.as_deref(),
            b.upper_bound.as_deref(),
        ) {
            (Some(e), Some(lo), Some(hi)) => Condition::Between {
                expr: fe(e, ctx),
                lower: fe(lo, ctx),
                upper: fe(hi, ctx),
            },
            _ => unknown(),
        },
        _ => unknown(),
    }
}

/// Legacy numeric `howCreated` codes (schema enum order).
const HOW_CREATED: [&str; 6] = [
    "Auto",
    "User",
    "Drill",
    "Include",
    "Exclude",
    "Drillthrough",
];

fn how_created(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(
            num_i64(n)
                .and_then(|i| usize::try_from(i).ok())
                .and_then(|i| HOW_CREATED.get(i))
                .map_or_else(|| n.to_string(), |s| (*s).to_owned()),
        ),
        _ => None,
    }
}

/// Converts a filter card. `origin` should point at the filter itself.
pub(crate) fn filter(f: &FilterJson, origin: Origin, ctx: &mut Ctx) -> Filter {
    let aliases = f
        .filter
        .as_ref()
        .map(crate::query::QueryDefinitionJson::aliases)
        .unwrap_or_default();
    let field = f
        .field
        .as_ref()
        .or(f.expression.as_ref())
        .map(|e| field_expr(e, &aliases, &origin, ctx));
    let condition = f.filter.as_ref().and_then(|def| {
        let conditions: Vec<Condition> = def
            .where_
            .iter()
            .flatten()
            .filter_map(|w| w.condition.as_ref())
            .map(|c| condition(c, &aliases, &origin, ctx))
            .collect();
        Condition::and_all(conditions)
    });
    Filter {
        name: f.name.clone().unwrap_or_default(),
        display_name: f.display_name.clone(),
        field,
        kind: f
            .filter_type
            .as_deref()
            .map(FilterKind::parse)
            .unwrap_or_default(),
        condition,
        is_hidden_in_view_mode: f.is_hidden_in_view_mode.unwrap_or(false),
        is_locked_in_view_mode: f.is_locked_in_view_mode.unwrap_or(false),
        ordinal: f.ordinal.as_ref().and_then(crate::json::num_i64),
        require_single_select: f
            .objects
            .as_ref()
            .and_then(|o| crate::objects::bool_property(o, "general", "requireSingleSelect"))
            .unwrap_or(false),
        is_inverted_selection_mode: f
            .objects
            .as_ref()
            .and_then(|o| crate::objects::bool_property(o, "general", "isInvertedSelectionMode"))
            .unwrap_or(false),
        how_created: how_created(f.how_created.as_ref()),
        raw: raw(f),
        origin: Some(origin),
        ..Filter::default()
    }
}

/// Converts a list of filters whose JSON pointer is `{pointer}/{index}`.
pub(crate) fn filters(
    list: &[FilterJson],
    path: &str,
    pointer: &str,
    ctx: &mut Ctx,
) -> Vec<Filter> {
    list.iter()
        .enumerate()
        .map(|(i, f)| {
            filter(
                f,
                Origin::file(path).with_pointer(format!("{pointer}/{i}")),
                ctx,
            )
        })
        .collect()
}

pub(crate) fn interaction_kind(text: &str) -> InteractionKind {
    InteractionKind::parse(text)
}

pub(crate) fn sort_direction(text: &str) -> SortDirection {
    if text.eq_ignore_ascii_case("descending") {
        SortDirection::Descending
    } else {
        SortDirection::Ascending
    }
}

fn theme_ref(meta: Option<&ThemeMetadataJson>) -> Option<ResourceRef> {
    let meta = meta?;
    let mut extra = PropertyBag::new();
    put_opt(
        &mut extra,
        "reportVersionAtImport",
        meta.report_version_at_import.as_ref(),
    );
    put_extra(&mut extra, "", &meta.extra);
    Some(ResourceRef {
        name: meta.name.clone().unwrap_or_default(),
        kind: meta.package_type.clone(),
        extra,
    })
}

fn theme_collection(tc: Option<&ThemeCollectionJson>) -> ThemeRef {
    ThemeRef {
        base_theme: theme_ref(tc.and_then(|t| t.base_theme.as_ref())),
        custom_theme: theme_ref(tc.and_then(|t| t.custom_theme.as_ref())),
        ..ThemeRef::default()
    }
}

fn resource_package(p: &ResourcePackageJson) -> ResourcePackage {
    let mut extra = PropertyBag::new();
    put_opt(&mut extra, "id", p.id.as_ref());
    put_opt(&mut extra, "disabled", p.disabled.as_ref());
    put_extra(&mut extra, "", &p.extra);
    ResourcePackage {
        name: p.name.clone().unwrap_or_default(),
        kind: p.package_type.clone(),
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
                    kind: i.item_type.clone(),
                    extra,
                }
            })
            .collect(),
        extra,
    }
}

fn dataset_reference(def: &DefinitionPbir) -> DatasetReference {
    if let Some(path) = def.by_path() {
        return DatasetReference::ByPath {
            path: path.to_owned(),
        };
    }
    match def.by_connection() {
        Some(c) => DatasetReference::ByConnection {
            connection_string: c.connection_string.clone(),
            model_id: c.pbi_service_model_id.as_ref().and_then(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            }),
            database_name: c.pbi_model_database_name.clone(),
            connection_type: c.connection_type.clone(),
            name: c.name.clone(),
            raw: raw(c),
        },
        None => DatasetReference::None,
    }
}

fn schema_version(versions: &mut indexmap::IndexMap<String, String>, schema: Option<&String>) {
    if let Some((kind, version)) = schema.and_then(|s| schema_kind_version(s)) {
        versions.insert(kind.to_owned(), version.to_owned());
    }
}

/// Converts a PBIR report into the report AST.
///
/// - `name` comes from `.platform` (empty if absent; `pbi-core` falls back
///   to the folder name).
/// - `dataset_reference` comes from `definition.pbir` (`None` if absent,
///   e.g. inside a PBIX, where `pbi-core` sets `Embedded`).
/// - IDs are left default; `pbi_model::Document::assign_ids` assigns them.
///
/// Returns conversion diagnostics only; read diagnostics are in
/// [`PbirReport::diagnostics`].
pub fn to_report_ast(pbir: &PbirReport) -> (Report, Vec<Diagnostic>) {
    let mut ctx = Ctx::default();
    let mut report = Report::default();

    if let Some(platform) = &pbir.platform {
        let meta = platform.metadata.as_ref();
        report.name = meta
            .and_then(|m| m.display_name.clone())
            .unwrap_or_default();
        schema_version(&mut report.schema_versions, platform.schema.as_ref());
        put_opt(
            &mut report.extra,
            "logicalId",
            platform.config.as_ref().and_then(|c| c.logical_id.as_ref()),
        );
    }
    if let Some(def) = &pbir.definition_pbir {
        report.dataset_reference = dataset_reference(def);
        if let Some(v) = &def.version {
            report
                .schema_versions
                .insert(DEFINITION_PBIR.to_owned(), v.clone());
        }
        schema_version(&mut report.schema_versions, def.schema.as_ref());
    }
    if let Some(rj) = &pbir.report {
        report.schema = rj.schema.clone();
        schema_version(&mut report.schema_versions, rj.schema.as_ref());
        report.theme = theme_collection(rj.theme_collection.as_ref());
        report.filters = filters(rj.filters(), REPORT_JSON, "/filterConfig/filters", &mut ctx);
        report.settings = rj.settings.clone().unwrap_or(Value::Null);
        report.objects = rj.objects.clone().unwrap_or(Value::Null);
        report.resource_packages = rj
            .resource_packages
            .iter()
            .flatten()
            .map(resource_package)
            .collect();
        report.annotations = annotations(rj.annotations.as_ref());
        let extra = &mut report.extra;
        put_opt(extra, "reportSource", rj.report_source.as_ref());
        put_opt(
            extra,
            "publicCustomVisuals",
            rj.public_custom_visuals.as_ref(),
        );
        put_opt(
            extra,
            "organizationCustomVisuals",
            rj.organization_custom_visuals.as_ref(),
        );
        put_opt(
            extra,
            "dataSourceVariables",
            rj.data_source_variables.as_ref(),
        );
        put_opt(
            extra,
            "slowDataSourceSettings",
            rj.slow_data_source_settings.as_ref(),
        );
        if let Some(fc) = &rj.filter_config {
            put_opt(extra, "filterSortOrder", fc.filter_sort_order.as_ref());
        }
        put_extra(extra, "", &rj.extra);
        report.origin = Some(Origin::file(REPORT_JSON));
    }
    if let Some(version) = &pbir.version {
        schema_version(&mut report.schema_versions, version.schema.as_ref());
        if let Some(v) = &version.version {
            report
                .schema_versions
                .insert(VERSION_JSON.to_owned(), v.clone());
        }
    }
    if let Some(meta) = &pbir.pages_meta {
        schema_version(&mut report.schema_versions, meta.schema.as_ref());
        report.active_page = meta.active_page_name.clone();
        put_opt(
            &mut report.extra,
            "landingPageName",
            meta.landing_page_name.as_ref(),
        );
        put_extra(&mut report.extra, "pages.", &meta.extra);
    }
    if let Some(ext) = &pbir.extensions {
        report.measures = report_measures(ext);
    }
    report.pages = pbir.pages.iter().map(|p| page(p, &mut ctx)).collect();
    report.bookmarks = crate::bookmarks::pbir_bookmarks(&pbir.files, &mut ctx);
    (report, ctx.diags)
}

/// The measures of `reportExtensions.json`, entity by entity in file order
/// (every measure, so positions match the file).
fn report_measures(ext: &ReportExtensionsJson) -> Vec<ReportMeasure> {
    let mut out = Vec::new();
    for entity in ext.entities.iter().flatten() {
        let table = entity.name.clone().unwrap_or_default();
        for m in entity.measures.iter().flatten() {
            let references = m
                .references
                .as_ref()
                .and_then(|r| r.measures.as_ref())
                .into_iter()
                .flatten()
                .map(|r| MeasureReference {
                    schema: r.schema.clone().unwrap_or_default(),
                    table: r.entity.clone().unwrap_or_default(),
                    name: r.name.clone().unwrap_or_default(),
                })
                .collect();
            out.push(ReportMeasure {
                table: table.clone(),
                name: m.name.clone().unwrap_or_default(),
                expression: m.expression.clone().unwrap_or_default(),
                data_type: m.data_type.clone(),
                format_string: m.format_string.clone(),
                hidden: m.hidden.unwrap_or(false),
                display_folder: m.display_folder.clone(),
                description: m.description.clone(),
                references,
            });
        }
    }
    out
}

fn page(p: &PbirPage, ctx: &mut Ctx) -> Page {
    let path = p.path();
    let pj = &p.page;
    let mut extra = PropertyBag::new();
    put_opt(&mut extra, "pageBinding", pj.page_binding.as_ref());
    put_opt(&mut extra, "type", pj.page_type.as_ref());
    put_opt(&mut extra, "howCreated", pj.how_created.as_ref());
    put_opt(
        &mut extra,
        "autoPageGenerationConfig",
        pj.auto_page_generation_config.as_ref(),
    );
    if let Some(fc) = &pj.filter_config {
        put_opt(&mut extra, "filterSortOrder", fc.filter_sort_order.as_ref());
    }
    let visibility = pj.visibility.as_deref();
    if !matches!(
        visibility,
        None | Some("HiddenInViewMode" | "AlwaysVisible")
    ) {
        put_opt(&mut extra, "visibility", pj.visibility.as_ref());
    }
    put_extra(&mut extra, "", &pj.extra);
    Page {
        name: pj.name.clone().unwrap_or_else(|| p.dir.clone()),
        display_name: pj.display_name.clone().unwrap_or_default(),
        schema: pj.schema.clone(),
        width: pj.width.as_ref().and_then(num_f64).unwrap_or(1280.0),
        height: pj.height.as_ref().and_then(num_f64).unwrap_or(720.0),
        display_option: pj
            .display_option
            .as_deref()
            .map(DisplayOption::parse)
            .unwrap_or_default(),
        filters: filters(pj.filters(), &path, "/filterConfig/filters", ctx),
        visuals: p.visuals.iter().map(|v| visual(p, v, ctx)).collect(),
        visual_interactions: pj
            .visual_interactions
            .iter()
            .flatten()
            .map(|vi| VisualInteraction {
                source: vi.source.clone().unwrap_or_default(),
                target: vi.target.clone().unwrap_or_default(),
                kind: interaction_kind(vi.interaction_type.as_deref().unwrap_or("Default")),
            })
            .collect(),
        objects: pj.objects.clone().unwrap_or(Value::Null),
        is_hidden: visibility == Some("HiddenInViewMode"),
        annotations: annotations(pj.annotations.as_ref()),
        extra,
        origin: Some(Origin::file(path)),
        ..Page::default()
    }
}

fn visual(page: &PbirPage, v: &PbirVisual, ctx: &mut Ctx) -> Visual {
    let path = page.visual_path(v);
    let origin = Origin::file(path.clone());
    let vc = &v.visual;
    let mut out = Visual {
        name: vc.name.clone().unwrap_or_else(|| v.dir.clone()),
        schema: vc.schema.clone(),
        is_hidden: vc.is_hidden.unwrap_or(false),
        parent_group_name: vc.parent_group_name.clone(),
        annotations: annotations(vc.annotations.as_ref()),
        filters: filters(vc.filters(), &path, "/filterConfig/filters", ctx),
        origin: Some(origin.clone()),
        ..Visual::default()
    };
    if let Some(pos) = &vc.position {
        out.position = Position {
            x: pos.x_f64(),
            y: pos.y_f64(),
            z: pos.z_f64(),
            width: pos.width_f64(),
            height: pos.height_f64(),
            tab_order: pos.tab_order_i64(),
            angle: pos.angle_f64(),
        };
        put_extra(&mut out.extra, "position.", &pos.extra);
    }
    out.mobile = v.mobile.as_ref().map(|m| {
        let mut extra = PropertyBag::new();
        if let Some(pos) = &m.position {
            put_extra(&mut extra, "position.", &pos.extra);
        }
        put_extra(&mut extra, "", &m.extra);
        let position = m
            .position
            .as_ref()
            .map_or_else(Position::default, |pos| Position {
                x: pos.x_f64(),
                y: pos.y_f64(),
                z: pos.z_f64(),
                width: pos.width_f64(),
                height: pos.height_f64(),
                tab_order: pos.tab_order_i64(),
                angle: pos.angle_f64(),
            });
        Box::new(VisualMobileState {
            schema: m.schema.clone(),
            position,
            objects: m.objects.clone().unwrap_or(Value::Null),
            container_objects: m.visual_container_objects.clone().unwrap_or(Value::Null),
            extra,
        })
    });
    if let Some(group) = &vc.visual_group {
        out.kind = VisualKind::Group;
        out.display_name = group.display_name.clone();
        out.objects = group.objects.clone().unwrap_or(Value::Null);
        put_opt(&mut out.extra, "groupMode", group.group_mode.as_ref());
        put_extra(&mut out.extra, "visualGroup.", &group.extra);
    }
    if let Some(vj) = &vc.visual {
        out.visual_type = vj.visual_type.clone().unwrap_or_default();
        out.objects = vj.objects.clone().unwrap_or(Value::Null);
        out.container_objects = vj.visual_container_objects.clone().unwrap_or(Value::Null);
        let extra = &mut out.extra;
        put_opt(
            extra,
            "autoSelectVisualType",
            vj.auto_select_visual_type.as_ref(),
        );
        put_opt(extra, "expansionStates", vj.expansion_states.as_ref());
        put_opt(extra, "syncGroup", vj.sync_group.as_ref());
        put_opt(
            extra,
            "drillFilterOtherVisuals",
            vj.drill_filter_other_visuals.as_ref(),
        );
        put_extra(extra, "visual.", &vj.extra);
        if let Some(query) = &vj.query {
            let none = SourceAliases::default();
            for (role, state) in query.query_state.iter().flatten() {
                for p in state.projections.iter().flatten() {
                    let mut pextra = PropertyBag::new();
                    put_opt(&mut pextra, "format", p.format.as_ref());
                    put_opt(&mut pextra, "hidden", p.hidden.as_ref());
                    put_extra(&mut pextra, "", &p.extra);
                    out.projections.push(Projection {
                        role: role.clone(),
                        field: p
                            .field
                            .as_ref()
                            .map(|f| field_expr(f, &none, &origin, ctx))
                            .unwrap_or_default(),
                        query_ref: p.query_ref.clone().unwrap_or_default(),
                        native_query_ref: p.native_query_ref.clone(),
                        display_name: p.display_name.clone(),
                        active: p.active,
                        extra: pextra,
                    });
                }
                put_opt(
                    &mut out.extra,
                    &format!("queryState.{role}.showAll"),
                    state.show_all.as_ref(),
                );
                put_opt(
                    &mut out.extra,
                    &format!("queryState.{role}.fieldParameters"),
                    state.field_parameters.as_ref(),
                );
                put_extra(&mut out.extra, &format!("queryState.{role}."), &state.extra);
            }
            if let Some(sd) = &query.sort_definition {
                for s in sd.sort.iter().flatten() {
                    out.sort.push(SortItem {
                        field: s
                            .field
                            .as_ref()
                            .map(|f| field_expr(f, &none, &origin, ctx))
                            .unwrap_or_default(),
                        direction: sort_direction(s.direction.as_deref().unwrap_or_default()),
                    });
                }
                put_opt(&mut out.extra, "isDefaultSort", sd.is_default_sort.as_ref());
                put_extra(&mut out.extra, "sortDefinition.", &sd.extra);
            }
            put_opt(&mut out.extra, "query.options", query.options.as_ref());
            put_opt(
                &mut out.extra,
                "query.isDrillDisabled",
                query.is_drill_disabled.as_ref(),
            );
            put_extra(&mut out.extra, "query.", &query.extra);
        }
    }
    put_opt(&mut out.extra, "howCreated", vc.how_created.as_ref());
    if let Some(fc) = &vc.filter_config {
        put_opt(
            &mut out.extra,
            "filterSortOrder",
            fc.filter_sort_order.as_ref(),
        );
    }
    put_extra(&mut out.extra, "", &vc.extra);
    out
}

pub(crate) fn json_number(v: f64, path: &str) -> Result<Number, PbirError> {
    if !v.is_finite() {
        return Err(PbirError::Serialize {
            path: path.to_owned(),
            message: format!("non-finite number {v}"),
        });
    }
    let normalized = if v == 0.0 { 0.0 } else { v };
    serde_json::from_str::<Number>(&normalized.to_string()).map_err(|e| PbirError::Serialize {
        path: path.to_owned(),
        message: e.to_string(),
    })
}

pub(crate) fn position_to_json(
    pos: &Position,
    extra: JsonMap,
    path: &str,
) -> Result<PositionJson, PbirError> {
    Ok(PositionJson {
        x: Some(json_number(pos.x, &format!("{path}.x"))?),
        y: Some(json_number(pos.y, &format!("{path}.y"))?),
        z: Some(json_number(pos.z, &format!("{path}.z"))?),
        height: Some(json_number(pos.height, &format!("{path}.height"))?),
        width: Some(json_number(pos.width, &format!("{path}.width"))?),
        tab_order: pos.tab_order.map(Number::from),
        angle: pos
            .angle
            .map(|a| json_number(a, &format!("{path}.angle")))
            .transpose()?,
        extra,
        key_order: Default::default(),
    })
}

/// Converts a [`FieldExpr`] back to a PBIR semantic-query expression.
pub fn field_expr_to_json(expr: &FieldExpr) -> QueryExpr {
    field_expr_to_json_with(expr, &mut |entity| QueryExpr::entity_ref(entity))
}

/// Converts a [`FieldExpr`] to a semantic-query expression, letting the caller
/// build each `SourceRef` (entity name in PBIR, query alias in legacy).
pub(crate) fn field_expr_to_json_with(
    expr: &FieldExpr,
    source_ref: &mut dyn FnMut(&str) -> QueryExpr,
) -> QueryExpr {
    match expr {
        FieldExpr::Column { entity, property } => QueryExpr {
            column: Some(PropertyExpr::new(source_ref(entity), property)),
            ..QueryExpr::default()
        },
        FieldExpr::Measure { entity, property } => QueryExpr {
            measure: Some(PropertyExpr::new(source_ref(entity), property)),
            ..QueryExpr::default()
        },
        FieldExpr::Aggregation { expr, function } => QueryExpr {
            aggregation: Some(AggregationExpr {
                expression: Some(Box::new(field_expr_to_json_with(expr, source_ref))),
                function: Some(Number::from(function.code())),
                ..AggregationExpr::default()
            }),
            ..QueryExpr::default()
        },
        FieldExpr::HierarchyLevel {
            entity,
            hierarchy,
            level,
            variation,
        } => {
            let source = match variation {
                Some(v) => QueryExpr {
                    property_variation_source: Some(PropertyVariationSourceExpr {
                        expression: Some(Box::new(source_ref(entity))),
                        name: Some(v.name.clone()),
                        property: Some(v.property.clone()),
                        ..PropertyVariationSourceExpr::default()
                    }),
                    ..QueryExpr::default()
                },
                None => source_ref(entity),
            };
            let hierarchy_expr = QueryExpr {
                hierarchy: Some(HierarchyExpr {
                    expression: Some(Box::new(source)),
                    hierarchy: Some(hierarchy.clone()),
                    ..HierarchyExpr::default()
                }),
                ..QueryExpr::default()
            };
            QueryExpr {
                hierarchy_level: Some(HierarchyLevelExpr {
                    expression: Some(Box::new(hierarchy_expr)),
                    level: Some(level.clone()),
                    ..HierarchyLevelExpr::default()
                }),
                ..QueryExpr::default()
            }
        }
        FieldExpr::Literal(lit) => QueryExpr::literal(&lit.raw),
        FieldExpr::Unknown(value) => {
            if value.is_null() {
                QueryExpr::default()
            } else {
                serde_json::from_value(value.clone()).unwrap_or_default()
            }
        }
    }
}

pub(crate) fn condition_to_json_with(
    cond: &Condition,
    source_ref: &mut dyn FnMut(&str) -> QueryExpr,
) -> QueryExpr {
    match cond {
        Condition::In { exprs, values } => QueryExpr {
            in_: Some(InExpr {
                expressions: Some(
                    exprs
                        .iter()
                        .map(|e| field_expr_to_json_with(e, source_ref))
                        .collect(),
                ),
                values: Some(
                    values
                        .iter()
                        .map(|row| row.iter().map(|l| QueryExpr::literal(&l.raw)).collect())
                        .collect(),
                ),
                ..InExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::Comparison { kind, left, right } => QueryExpr {
            comparison: Some(ComparisonExpr {
                comparison_kind: Some(Number::from(kind.code())),
                left: Some(Box::new(field_expr_to_json_with(left, source_ref))),
                right: Some(Box::new(field_expr_to_json_with(right, source_ref))),
                ..ComparisonExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::And(l, r) => QueryExpr {
            and: Some(BinaryExpr {
                left: Some(Box::new(condition_to_json_with(l, source_ref))),
                right: Some(Box::new(condition_to_json_with(r, source_ref))),
                ..BinaryExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::Or(l, r) => QueryExpr {
            or: Some(BinaryExpr {
                left: Some(Box::new(condition_to_json_with(l, source_ref))),
                right: Some(Box::new(condition_to_json_with(r, source_ref))),
                ..BinaryExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::Not(inner) => QueryExpr {
            not: Some(UnaryExpr {
                expression: Some(Box::new(condition_to_json_with(inner, source_ref))),
                ..UnaryExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::Contains { left, right } => QueryExpr {
            contains: Some(BinaryExpr {
                left: Some(Box::new(field_expr_to_json_with(left, source_ref))),
                right: Some(Box::new(field_expr_to_json_with(right, source_ref))),
                ..BinaryExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::StartsWith { left, right } => QueryExpr {
            starts_with: Some(BinaryExpr {
                left: Some(Box::new(field_expr_to_json_with(left, source_ref))),
                right: Some(Box::new(field_expr_to_json_with(right, source_ref))),
                ..BinaryExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::Between { expr, lower, upper } => QueryExpr {
            between: Some(BetweenExpr {
                expression: Some(Box::new(field_expr_to_json_with(expr, source_ref))),
                lower_bound: Some(Box::new(field_expr_to_json_with(lower, source_ref))),
                upper_bound: Some(Box::new(field_expr_to_json_with(upper, source_ref))),
                ..BetweenExpr::default()
            }),
            ..QueryExpr::default()
        },
        Condition::Unknown(value) => {
            if value.is_null() {
                QueryExpr::default()
            } else {
                serde_json::from_value(value.clone()).unwrap_or_default()
            }
        }
    }
}

pub fn filter_to_json(
    filter: &Filter,
    legacy_mode: bool,
    path: &str,
) -> Result<FilterJson, PbirError> {
    if !filter.raw.is_null() {
        let mut fj: FilterJson =
            serde_json::from_value(filter.raw.clone()).map_err(|e| PbirError::Serialize {
                path: path.to_owned(),
                message: e.to_string(),
            })?;
        if !legacy_mode && fj.field.is_none() && fj.expression.is_some() {
            fj.field = fj.expression.take();
        } else if legacy_mode && fj.expression.is_none() && fj.field.is_some() {
            fj.expression = fj.field.take();
        }
        return Ok(fj);
    }
    let field_expr = filter.field.as_ref().map(field_expr_to_json);
    let filter_def = filter.condition.as_ref().map(|cond| {
        let mut from = Vec::new();
        let mut aliases: IndexMap<String, String> = IndexMap::new();
        let mut alias_for = |entity: &str| {
            if let Some(existing) = aliases.get(entity) {
                return QueryExpr {
                    source_ref: Some(SourceRefExpr {
                        source: Some(existing.clone()),
                        ..SourceRefExpr::default()
                    }),
                    ..QueryExpr::default()
                };
            }
            let alias = format!("t{}", aliases.len());
            aliases.insert(entity.to_owned(), alias.clone());
            from.push(crate::query::EntitySourceJson {
                name: Some(alias.clone()),
                entity: Some(entity.to_owned()),
                source_type: Some(Number::from(0)),
                ..crate::query::EntitySourceJson::default()
            });
            QueryExpr {
                source_ref: Some(SourceRefExpr {
                    source: Some(alias),
                    ..SourceRefExpr::default()
                }),
                ..QueryExpr::default()
            }
        };
        let condition = condition_to_json_with(cond, &mut alias_for);
        crate::query::FilterDefinitionJson {
            version: Some(Number::from(2)),
            from: (!from.is_empty()).then_some(from),
            where_: Some(vec![crate::query::QueryFilterJson {
                condition: Some(condition),
                ..crate::query::QueryFilterJson::default()
            }]),
            ..crate::query::FilterDefinitionJson::default()
        }
    });
    let how_created = filter.how_created.as_deref().map(|h| {
        if legacy_mode {
            HOW_CREATED
                .iter()
                .position(|name| name.eq_ignore_ascii_case(h))
                .map_or_else(
                    || Value::String(h.to_owned()),
                    |idx| Value::Number(Number::from(idx)),
                )
        } else {
            Value::String(h.to_owned())
        }
    });
    let objects = crate::filter_builder::build_filter_objects(
        filter.require_single_select,
        filter.is_inverted_selection_mode,
        None,
    );
    Ok(FilterJson {
        name: (!filter.name.is_empty()).then(|| filter.name.clone()),
        display_name: filter.display_name.clone(),
        ordinal: filter.ordinal.map(Number::from),
        field: if legacy_mode {
            None
        } else {
            field_expr.clone()
        },
        expression: if legacy_mode { field_expr } else { None },
        filter_type: Some(filter.kind.as_str().to_owned()),
        filter: filter_def,
        how_created,
        is_hidden_in_view_mode: filter.is_hidden_in_view_mode.then_some(true),
        is_locked_in_view_mode: filter.is_locked_in_view_mode.then_some(true),
        objects,
        ..FilterJson::default()
    })
}

/// Converts a format-agnostic [`Visual`] back into a PBIR [`VisualContainerJson`].
///
/// # Errors
/// [`PbirError::Serialize`] if the visual's position contains a non-finite
/// number or a filter's raw JSON cannot be represented as [`FilterJson`].
pub fn visual_to_pbir(visual: &Visual) -> Result<VisualContainerJson, PbirError> {
    let path = format!("visual `{}`", visual.name);
    let mut pos_extra = JsonMap::new();
    let mut group_mode: Option<String> = None;
    let mut vg_extra = JsonMap::new();
    let mut auto_select_visual_type: Option<bool> = None;
    let mut expansion_states: Option<Value> = None;
    let mut sync_group: Option<Value> = None;
    let mut drill_filter_other_visuals: Option<bool> = None;
    let mut visual_extra = JsonMap::new();
    let mut role_extras: IndexMap<String, ProjectionStateJson> = IndexMap::new();
    let mut is_default_sort: Option<bool> = None;
    let mut sd_extra = JsonMap::new();
    let mut query_options: Option<Value> = None;
    let mut is_drill_disabled: Option<bool> = None;
    let mut query_extra = JsonMap::new();
    let mut how_created: Option<String> = None;
    let mut filter_sort_order: Option<String> = None;
    let mut vc_extra = JsonMap::new();

    for (k, prop) in &visual.extra {
        let json = prop.to_json();
        if let Some(rest) = k.strip_prefix("position.") {
            pos_extra.insert(rest.to_owned(), json);
        } else if k == "groupMode" {
            if let Value::String(s) = json {
                group_mode = Some(s);
            } else {
                vg_extra.insert("groupMode".to_owned(), json);
            }
        } else if let Some(rest) = k.strip_prefix("visualGroup.") {
            vg_extra.insert(rest.to_owned(), json);
        } else if k == "autoSelectVisualType" {
            if let Value::Bool(b) = json {
                auto_select_visual_type = Some(b);
            } else {
                visual_extra.insert("autoSelectVisualType".to_owned(), json);
            }
        } else if k == "expansionStates" {
            if json.is_null() {
                visual_extra.insert("expansionStates".to_owned(), json);
            } else {
                expansion_states = Some(json);
            }
        } else if k == "syncGroup" {
            if json.is_null() {
                visual_extra.insert("syncGroup".to_owned(), json);
            } else {
                sync_group = Some(json);
            }
        } else if k == "drillFilterOtherVisuals" {
            if let Value::Bool(b) = json {
                drill_filter_other_visuals = Some(b);
            } else {
                visual_extra.insert("drillFilterOtherVisuals".to_owned(), json);
            }
        } else if let Some(rest) = k.strip_prefix("visual.") {
            visual_extra.insert(rest.to_owned(), json);
        } else if let Some(rest) = k.strip_prefix("queryState.") {
            if let Some((role, prop_name)) = rest.split_once('.') {
                let state = role_extras.entry(role.to_owned()).or_default();
                match prop_name {
                    "showAll" => {
                        if let Value::Bool(b) = json {
                            state.show_all = Some(b);
                        } else {
                            state.extra.insert(prop_name.to_owned(), json);
                        }
                    }
                    "fieldParameters" => {
                        if json.is_null() {
                            state.extra.insert(prop_name.to_owned(), json);
                        } else {
                            state.field_parameters = Some(json);
                        }
                    }
                    _ => {
                        state.extra.insert(prop_name.to_owned(), json);
                    }
                }
            }
        } else if k == "isDefaultSort" {
            if let Value::Bool(b) = json {
                is_default_sort = Some(b);
            } else {
                sd_extra.insert("isDefaultSort".to_owned(), json);
            }
        } else if let Some(rest) = k.strip_prefix("sortDefinition.") {
            sd_extra.insert(rest.to_owned(), json);
        } else if k == "query.options" {
            if json.is_null() {
                query_extra.insert("options".to_owned(), json);
            } else {
                query_options = Some(json);
            }
        } else if k == "query.isDrillDisabled" {
            if let Value::Bool(b) = json {
                is_drill_disabled = Some(b);
            } else {
                query_extra.insert("isDrillDisabled".to_owned(), json);
            }
        } else if let Some(rest) = k.strip_prefix("query.") {
            query_extra.insert(rest.to_owned(), json);
        } else if k == "howCreated" {
            if let Value::String(s) = json {
                how_created = Some(s);
            } else {
                vc_extra.insert("howCreated".to_owned(), json);
            }
        } else if k == "filterSortOrder" {
            filter_sort_order = json.as_str().map(str::to_owned);
        } else if matches!(k.as_str(), "id" | "query" | "dataTransforms")
            || k.starts_with("config.")
            || k.starts_with("singleVisual.")
        {
            // Legacy-only metadata from `legacy_visual`: do not emit at top-level PBIR.
        } else {
            vc_extra.insert(k.clone(), json);
        }
    }

    let position = Some(position_to_json(&visual.position, pos_extra, &path)?);

    let (pbir_visual, visual_group) = if visual.is_group() {
        let group = VisualGroupJson {
            display_name: visual.display_name.clone(),
            group_mode,
            objects: (!visual.objects.is_null()).then(|| visual.objects.clone()),
            extra: vg_extra,
            ..VisualGroupJson::default()
        };
        (None, Some(group))
    } else {
        let mut query_state: IndexMap<String, ProjectionStateJson> = IndexMap::new();
        for p in &visual.projections {
            let state = query_state
                .entry(p.role.clone())
                .or_insert_with(|| role_extras.shift_remove(&p.role).unwrap_or_default());
            let mut p_format = None;
            let mut p_hidden = None;
            let mut p_extra = JsonMap::new();
            for (pk, pv) in &p.extra {
                let json = pv.to_json();
                match pk.as_str() {
                    "format" => {
                        if let Value::String(s) = json {
                            p_format = Some(s);
                        } else {
                            p_extra.insert(pk.clone(), json);
                        }
                    }
                    "hidden" => {
                        if let Value::Bool(b) = json {
                            p_hidden = Some(b);
                        } else {
                            p_extra.insert(pk.clone(), json);
                        }
                    }
                    _ => {
                        p_extra.insert(pk.clone(), json);
                    }
                }
            }
            state
                .projections
                .get_or_insert_with(Vec::new)
                .push(ProjectionJson {
                    field: Some(field_expr_to_json(&p.field)),
                    query_ref: (!p.query_ref.is_empty()).then(|| p.query_ref.clone()),
                    native_query_ref: p.native_query_ref.clone(),
                    display_name: p.display_name.clone(),
                    format: p_format,
                    active: p.active,
                    hidden: p_hidden,
                    extra: p_extra,
                    ..ProjectionJson::default()
                });
        }
        for (role, state) in role_extras {
            query_state.insert(role, state);
        }

        let sort_definition =
            if !visual.sort.is_empty() || is_default_sort.is_some() || !sd_extra.is_empty() {
                let sort: Vec<SortJson> = visual
                    .sort
                    .iter()
                    .map(|s| SortJson {
                        field: Some(field_expr_to_json(&s.field)),
                        direction: Some(
                            match s.direction {
                                SortDirection::Descending => "Descending",
                                SortDirection::Ascending => "Ascending",
                            }
                            .to_owned(),
                        ),
                        ..SortJson::default()
                    })
                    .collect();
                Some(SortDefinitionJson {
                    sort: (!sort.is_empty()).then_some(sort),
                    is_default_sort,
                    extra: sd_extra,
                    ..SortDefinitionJson::default()
                })
            } else {
                None
            };

        let query = if !query_state.is_empty()
            || sort_definition.is_some()
            || query_options.is_some()
            || is_drill_disabled.is_some()
            || !query_extra.is_empty()
        {
            Some(VisualQueryJson {
                query_state: (!query_state.is_empty()).then_some(query_state),
                sort_definition,
                options: query_options,
                is_drill_disabled,
                extra: query_extra,
                ..VisualQueryJson::default()
            })
        } else {
            None
        };

        let vj = VisualJson {
            visual_type: (!visual.visual_type.is_empty()).then(|| visual.visual_type.clone()),
            auto_select_visual_type,
            query,
            expansion_states,
            objects: (!visual.objects.is_null()).then(|| visual.objects.clone()),
            visual_container_objects: (!visual.container_objects.is_null())
                .then(|| visual.container_objects.clone()),
            sync_group,
            drill_filter_other_visuals,
            extra: visual_extra,
            ..VisualJson::default()
        };
        (Some(vj), None)
    };

    let filter_config = if !visual.filters.is_empty() || filter_sort_order.is_some() {
        let mut filters = Vec::with_capacity(visual.filters.len());
        for (i, f) in visual.filters.iter().enumerate() {
            filters.push(filter_to_json(f, false, &format!("{path} filter #{i}"))?);
        }
        Some(FilterConfigJson {
            filters: (!filters.is_empty()).then_some(filters),
            filter_sort_order,
            ..FilterConfigJson::default()
        })
    } else {
        None
    };

    let annotations = if visual.annotations.is_empty() {
        None
    } else {
        Some(
            visual
                .annotations
                .iter()
                .map(|a| AnnotationJson {
                    name: Some(a.name.clone()),
                    value: Some(a.value.clone()),
                    ..AnnotationJson::default()
                })
                .collect(),
        )
    };

    Ok(VisualContainerJson {
        schema: visual.schema.clone(),
        name: (!visual.name.is_empty()).then(|| visual.name.clone()),
        position,
        visual: pbir_visual,
        visual_group,
        parent_group_name: visual.parent_group_name.clone(),
        filter_config,
        is_hidden: visual.is_hidden.then_some(true),
        annotations,
        how_created,
        extra: vc_extra,
        ..VisualContainerJson::default()
    })
}

/// Converts a [`VisualMobileState`] into a PBIR [`VisualContainerMobileStateJson`].
///
/// # Errors
/// Returns [`PbirError::Serialize`] if any position coordinate is non-finite.
pub fn mobile_to_pbir(
    mobile: &VisualMobileState,
    path: &str,
) -> Result<VisualContainerMobileStateJson, PbirError> {
    let mut pos_extra = JsonMap::new();
    let mut extra = JsonMap::new();
    for (k, v) in &mobile.extra {
        let json = v.to_json();
        if let Some(rest) = k.strip_prefix("position.") {
            pos_extra.insert(rest.to_owned(), json);
        } else {
            extra.insert(k.clone(), json);
        }
    }
    let position = Some(position_to_json(&mobile.position, pos_extra, path)?);
    Ok(VisualContainerMobileStateJson {
        schema: mobile
            .schema
            .clone()
            .or_else(|| Some(MOBILE_STATE_SCHEMA.to_owned())),
        position,
        objects: (!mobile.objects.is_null()).then(|| mobile.objects.clone()),
        visual_container_objects: (!mobile.container_objects.is_null())
            .then(|| mobile.container_objects.clone()),
        extra,
        ..VisualContainerMobileStateJson::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cond(json: &str, from: &str) -> (Condition, Vec<Diagnostic>) {
        let expr: QueryExpr = serde_json::from_str(json).unwrap();
        let def: crate::query::QueryDefinitionJson = serde_json::from_str(from).unwrap();
        let mut ctx = Ctx::default();
        let c = condition(&expr, &def.aliases(), &Origin::file("x"), &mut ctx);
        (c, ctx.diags)
    }

    #[test]
    fn conditions_resolve_aliases_and_operators() {
        let from = r#"{"From":[{"Name":"a","Entity":"Stores","Type":0}]}"#;
        let (c, d) = cond(
            r#"{"Not":{"Expression":{"Comparison":{"ComparisonKind":2,"Left":{"Column":{"Expression":{"SourceRef":{"Source":"a"}},"Property":"Square Feet"}},"Right":{"Literal":{"Value":"5L"}}}}}}"#,
            from,
        );
        assert!(d.is_empty());
        assert_eq!(
            c,
            Condition::Not(Box::new(Condition::Comparison {
                kind: ComparisonKind::GreaterThanOrEqual,
                left: FieldExpr::column("Stores", "Square Feet"),
                right: FieldExpr::Literal(Literal::new("5L")),
            }))
        );

        let (c, d) = cond(
            r#"{"Or":{"Left":{"Contains":{"Left":{"Column":{"Expression":{"SourceRef":{"Source":"b"}},"Property":"X"}},"Right":{"Literal":{"Value":"'q'"}}}},"Right":{"DateSpan":{}}}}"#,
            from,
        );
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, codes::UNRESOLVED_ALIAS);
        let Condition::Or(l, r) = c else {
            panic!("expected Or")
        };
        assert!(matches!(
            *l,
            Condition::Contains {
                left: FieldExpr::Unknown(_),
                ..
            }
        ));
        assert!(matches!(*r, Condition::Unknown(_)));
    }

    #[test]
    fn hierarchy_levels_and_aggregations() {
        let expr: QueryExpr = serde_json::from_str(
            r#"{"HierarchyLevel":{"Expression":{"Hierarchy":{"Expression":{"PropertyVariationSource":{"Expression":{"SourceRef":{"Entity":"Sales"}},"Name":"Variation","Property":"OrderDate"}},"Hierarchy":"Date Hierarchy"}},"Level":"Year"}}"#,
        )
        .unwrap();
        let mut ctx = Ctx::default();
        let f = field_expr(
            &expr,
            &SourceAliases::default(),
            &Origin::default(),
            &mut ctx,
        );
        assert_eq!(
            f.query_ref().as_deref(),
            Some("Sales.OrderDate.Date Hierarchy.Year")
        );
        let agg: QueryExpr = serde_json::from_str(
            r#"{"Aggregation":{"Expression":{"Column":{"Expression":{"SourceRef":{"Entity":"T"}},"Property":"C"}},"Function":2}}"#,
        )
        .unwrap();
        let f = field_expr(
            &agg,
            &SourceAliases::default(),
            &Origin::default(),
            &mut ctx,
        );
        assert_eq!(f.query_ref().as_deref(), Some("Count(T.C)"));
        assert!(ctx.diags.is_empty());
    }

    #[test]
    fn legacy_how_created_codes_map_to_names() {
        assert_eq!(
            how_created(Some(&serde_json::json!(1))).as_deref(),
            Some("User")
        );
        assert_eq!(
            how_created(Some(&serde_json::json!(42))).as_deref(),
            Some("42")
        );
        assert_eq!(
            how_created(Some(&serde_json::json!("Auto"))).as_deref(),
            Some("Auto")
        );
    }
}
