//! Conditional formatting of tables, matrices and charts.
//!
//! Power BI stores conditional formatting in a visual's `objects` as
//! semantic-query expressions in place of a static value:
//!
//! | Format style | PBIR | Here |
//! |---|---|---|
//! | Gradient (color scale) | `{"FillRule": {"Input": <field>, "FillRule": {"linearGradient2" \| "linearGradient3": {"min", ["mid",] "max", "nullColoringStrategy"}}}}` | [`ColorRule::Gradient`] |
//! | Rules | `{"Conditional": {"Cases": [{"Condition", "Value"}], "DefaultValue"}}` | [`ColorRule::Rules`], [`IconSource::Rules`] |
//! | Field value | a `Measure`, `Aggregation` or `Column` expression whose value is a color (or an icon name) | [`ColorRule::FieldValue`], [`IconSource::FieldValue`] |
//! | Data bars | `dataBars: {positiveColor, negativeColor, axisColor, reverseDirection, hideText, minValue, maxValue}` | [`DataBars`] |
//! | Icons | `icon: {kind, layout, verticalAlignment, value: <rules or field>}` | [`IconRule`] |
//!
//! Colors sit under `{"solid": {"color": {"expr": …}}}`. Where they are
//! read:
//!
//! - `tableEx` / `pivotTable`: entries of the `values` and
//!   `columnFormatting` objects whose `selector.metadata` names the
//!   formatted column or value field (its query ref): `backColor`,
//!   `fontColor`, `dataBars`, `icon`. `selector.data[].dataViewWildcard
//!   .matchingOption` says which cells: `1` values (the default without a
//!   wildcard), `2` totals and subtotals, `0` both ([`ApplyTo`]).
//! - Bar, column, pie, donut, treemap, scatter and funnel charts without a
//!   series (legend) field: `dataPoint.fill`, for every value field or the
//!   one named by `selector.metadata`.
//!
//! [`CfSpec::parse`] reads them (and lists what it cannot apply in
//! [`CfSpec::diagnostics`]); the query layer fetches every
//! [`Input::Field`] that is not already a value of the visual as a hidden
//! field ([`crate::dataview::ColumnMeta::hidden`]); renderers evaluate the
//! rules per cell with [`evaluate_cells`] over a [`CellSource`].
//!
//! # Semantics
//!
//! - **Gradients**: the input's numeric value on a linear sRGB scale from
//!   `min` to `max` (through `mid` for three colors). Bounds without a
//!   `value` come from the data: the smallest / largest input over the
//!   formatted cells that are not totals (the middle defaults to their
//!   mean). Values outside the bounds take the end colors; a constant
//!   input takes the color half-way. BLANK follows
//!   `nullColoringStrategy`: `asZero` (default), `noColor`
//!   (`dontColor`, `blank`), `specificColor` (its `color`).
//! - **Rules**: cases in order, the first whose condition holds wins, else
//!   `DefaultValue`, else no color. Conditions are `Comparison`s (`=`,
//!   `>`, `>=`, `<`, `<=`), `And`, `Or`, `Not` over fields, literals,
//!   `Arithmetic` and the visual-wide `Min`, `Max` and `Percentile` of a
//!   field (optionally wrapped in a `ScopedEval` with an empty scope), which
//!   is how ranges relative to the data ("percent") are written. BLANK
//!   matches only a comparison with `null`; numbers compare numerically,
//!   text case-insensitively.
//! - **Field values**: CSS colors ([`color::parse_css_color`]): hex,
//!   `rgb[a]()`, `hsl[a]()`, color names. Icon field values are built-in
//!   icon names ([`Icon::parse`]); image URLs are not drawn.
//! - **Data bars**: the cell's own value between `minValue` (default: the
//!   smallest value, or 0 when all are positive) and `maxValue` (default:
//!   the largest, or 0 when all are negative); positive bars grow from the
//!   axis in `positiveColor`, negative ones in `negativeColor`, with an
//!   axis line where the range crosses zero; `reverseDirection` mirrors
//!   them; `hideText` ("show bar only") hides the value. Values only, never
//!   totals.
//! - **Icons**: drawn before (`layout` `Before`, default) or after the
//!   value, or alone (`IconOnly`), aligned to the `Top` (default),
//!   `Middle` or `Bottom` of the cell.
//!
//! Anything else (other fill rules, `scopeId` selectors, URL icons, series
//! charts) renders without conditional formatting and is reported as a
//! diagnostic, never as an error.

pub mod color;
mod eval;
pub mod icons;
mod parse;

use pbi_engine::Value;
use pbi_model::names::names_eq;
use pbi_model::{ComparisonKind, FieldExpr, LiteralValue, Visual};
use serde_json::Value as Json;

use crate::dataview::{ColumnMeta, DataView, DataViewKind, FieldRefKind};
use crate::scene::{Color, Paint};
use crate::theme::ThemeResolver;

pub use eval::Stats;
pub use icons::{CustomIcon, Icon, IconShape, ResolvedIcon};

/// A resolved conditional-formatting value.
#[derive(Debug, Clone, PartialEq)]
pub enum CfValue {
    Color(Paint),
    Icon(Icon, IconLayout, IconAlign),
    DataBar(Bar),
    Text(String),
    Url(String),
}

/// Which cells a rule formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyTo {
    /// Values only (`matchingOption` 1; the default).
    Values,
    /// Totals and subtotals only (`matchingOption` 2).
    Totals,
    /// Values and totals (`matchingOption` 0).
    Both,
}

impl ApplyTo {
    pub fn values(self) -> bool {
        matches!(self, ApplyTo::Values | ApplyTo::Both)
    }

    pub fn totals(self) -> bool {
        matches!(self, ApplyTo::Totals | ApplyTo::Both)
    }
}

/// What a rule reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// The formatted cell's own value (data bars).
    Own,
    /// A field of the model (a measure, an aggregation of a column or a
    /// column): a value of the visual or a hidden field.
    Field(FieldExpr),
}

/// One equality predicate from a `scopeId` selector (`field = literal`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScopePredicate {
    pub field: FieldExpr,
    pub value: LiteralValue,
}

/// Per-point scope selector for `dataPoint.fill` (`scopeId` and/or `(category, series)`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PointScope {
    pub predicates: Vec<ScopePredicate>,
}

/// One conditional format.
#[derive(Debug, Clone, PartialEq)]
pub struct CfRule {
    /// Query ref of the formatted column or measure (`selector.metadata`);
    /// `None`: every value field (charts).
    pub target: Option<String>,
    pub apply: ApplyTo,
    /// Optional per-point `scopeId` / `(category, series)` filter for `dataPoint.fill`.
    pub scope: Option<PointScope>,
    /// Inputs, referred to by index from the action.
    pub inputs: Vec<Input>,
    pub action: Action,
    /// Where the rule was read (`values.backColor`), for diagnostics.
    pub origin: String,
}

/// What a rule formats.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Background(ColorRule),
    FontColor(ColorRule),
    /// Chart data point fill.
    Fill(ColorRule),
    DataBars(DataBars),
    Icon(IconRule),
    /// Conditional web URL (`values.webUrl`, `columnFormatting.webUrl`).
    WebUrl(UrlRule),
}

/// A conditional color.
#[derive(Debug, Clone, PartialEq)]
pub enum ColorRule {
    /// Color scale over input 0.
    Gradient(Box<Gradient>),
    /// Rules: the first matching case's color.
    Rules(Cases<Json>),
    /// Input 0 is a CSS color.
    FieldValue,
    /// Static or theme color (e.g. a per-point `scopeId` override).
    Static(Json),
}

/// A conditional web URL (`webUrl` / `visualLink.url`).
#[derive(Debug, Clone, PartialEq)]
pub enum UrlRule {
    /// Rules: the first matching case's URL.
    Rules(Cases<String>),
    /// Input 0 is a URL string.
    FieldValue,
}

/// A conditional text expression (`fx` on `title.text`, `subTitle.text`,
/// `actionButton` text, card labels, etc.).
#[derive(Debug, Clone, PartialEq)]
pub enum TextRule {
    /// Rules: the first matching case's text.
    Rules(Cases<String>),
    /// Input 0's formatted or raw string value.
    FieldValue,
}

/// A color scale (`linearGradient2` / `linearGradient3`).
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub min: Stop,
    pub mid: Option<Stop>,
    pub max: Stop,
    pub nulls: NullColor,
}

/// A gradient stop: its color (PBIR color expression) and an explicit
/// value (`None`: from the data).
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub color: Json,
    pub value: Option<f64>,
}

/// How a gradient colors BLANK (`nullColoringStrategy`).
#[derive(Debug, Clone, PartialEq)]
pub enum NullColor {
    AsZero,
    NoColor,
    Color(Json),
}

/// Cases of a rule set: `(condition, value)` in order, and the default.
#[derive(Debug, Clone, PartialEq)]
pub struct Cases<T> {
    pub cases: Vec<(Cond, T)>,
    pub default: Option<T>,
}

/// A rule condition.
#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    Compare {
        kind: ComparisonKind,
        left: Operand,
        right: Operand,
    },
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
    Not(Box<Cond>),
}

/// An arithmetic operator (`Arithmetic.Operator` 0–3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithOp {
    Add,
    Subtract,
    Multiply,
    Divide,
}

/// A rule operand.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    /// The value of input `i` at the cell.
    Input(usize),
    Literal(LiteralValue),
    /// Smallest value of input `i` over the formatted cells.
    Min(usize),
    /// Largest value of input `i` over the formatted cells.
    Max(usize),
    /// Percentile `k` (0–1) of input `i` over the formatted cells.
    Percentile {
        input: usize,
        k: f64,
        exclusive: bool,
    },
    Arith {
        op: ArithOp,
        left: Box<Operand>,
        right: Box<Operand>,
    },
}

/// Data bars (on the cell's own value, input 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DataBars {
    pub positive: Option<Json>,
    pub negative: Option<Json>,
    pub axis: Option<Json>,
    pub reverse: bool,
    /// "Show bar only".
    pub hide_text: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Where an icon goes relative to the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconLayout {
    #[default]
    Before,
    After,
    IconOnly,
}

/// Vertical alignment of an icon in its cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// Conditional icons.
#[derive(Debug, Clone, PartialEq)]
pub struct IconRule {
    pub source: IconSource,
    pub layout: IconLayout,
    pub align: IconAlign,
}

/// Where an icon name or SVG resource comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum IconSource {
    /// The first matching case's icon name or `data:image/svg+xml` URI.
    Rules(Cases<String>),
    /// Input 0 is an icon name or `data:image/svg+xml` URI.
    FieldValue,
    /// A `RegisteredResources` SVG item.
    Resource { package: String, item: String },
}

/// The conditional formats of a visual.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CfSpec {
    pub rules: Vec<CfRule>,
    /// Conditional formatting that is not applied, with the reason.
    pub diagnostics: Vec<String>,
}

impl CfSpec {
    /// Reads the conditional formats of `visual` (see the module docs).
    pub fn parse(visual: &Visual) -> Self {
        parse::parse(visual)
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The distinct model fields the rules read.
    pub fn field_inputs(&self) -> Vec<&FieldExpr> {
        let mut out: Vec<&FieldExpr> = Vec::new();
        for rule in &self.rules {
            for input in &rule.inputs {
                if let Input::Field(f) = input
                    && !out.iter().any(|o| same_input(o, f))
                {
                    out.push(f);
                }
            }
        }
        out
    }

    /// Rules formatting the column or measure with `query_ref` (rules
    /// without a target included when `wildcard`).
    pub fn rules_for<'a>(&'a self, query_ref: &'a str, wildcard: bool) -> Vec<&'a CfRule> {
        self.rules
            .iter()
            .filter(|r| match &r.target {
                Some(t) => t == query_ref,
                None => wildcard,
            })
            .collect()
    }
}

/// `true` if two inputs are the same field (names case-insensitive).
fn same_input(a: &FieldExpr, b: &FieldExpr) -> bool {
    match (a, b) {
        (
            FieldExpr::Aggregation {
                expr: ea,
                function: fa,
            },
            FieldExpr::Aggregation {
                expr: eb,
                function: fb,
            },
        ) => fa == fb && same_input(ea, eb),
        (FieldExpr::Aggregation { .. }, _) | (_, FieldExpr::Aggregation { .. }) => false,
        _ => {
            std::mem::discriminant(a) == std::mem::discriminant(b)
                && match (a.entity(), a.property(), b.entity(), b.property()) {
                    (Some(t1), Some(p1), Some(t2), Some(p2)) => {
                        names_eq(t1, t2) && names_eq(p1, p2)
                    }
                    _ => a == b,
                }
        }
    }
}

/// The query ref a hidden field gets for `field` (also how renderers find
/// it among the hidden fields).
pub fn input_key(field: &FieldExpr) -> String {
    field.query_ref().unwrap_or_else(|| format!("{field:?}"))
}

/// `true` if a visible value column (`meta`) already holds `field`'s
/// values: the same measure (measure names are unique in a model), or the
/// same aggregation of the same column.
pub fn meta_matches(meta: &ColumnMeta, field: &FieldExpr) -> bool {
    let src = &meta.source;
    let prop = |p: &str| src.property.as_deref().is_some_and(|x| names_eq(x, p));
    match field {
        FieldExpr::Measure { property, .. } => {
            meta.is_measure && src.kind == FieldRefKind::Measure && prop(property)
        }
        FieldExpr::Aggregation { expr, function } => {
            let (Some(entity), Some(property)) = (expr.entity(), expr.property()) else {
                return false;
            };
            meta.is_measure
                && src.kind == FieldRefKind::Aggregation
                && src.aggregation == Some(*function)
                && src.entity.as_deref().is_some_and(|e| names_eq(e, entity))
                && prop(property)
        }
        _ => false,
    }
}

/// Finds the metadata index holding `field`'s values among `metas`: a
/// hidden field with its key first, then a visible value column
/// ([`meta_matches`]).
pub fn find_input(metas: &[ColumnMeta], field: &FieldExpr) -> Option<usize> {
    let key = input_key(field);
    metas
        .iter()
        .position(|m| m.hidden && m.query_ref == key)
        .or_else(|| {
            metas
                .iter()
                .position(|m| !m.hidden && meta_matches(m, field))
        })
}

/// A data bar inside a cell: fractions (0–1) of the bar area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub from: f64,
    pub to: f64,
    pub paint: Paint,
    /// Axis position and color, when the range crosses zero.
    pub axis: Option<(f64, Color)>,
}

/// The conditional formatting of one cell.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellStyle {
    pub background: Option<Paint>,
    pub font: Option<Color>,
    /// Chart data point fill.
    pub fill: Option<Paint>,
    pub bar: Option<Bar>,
    pub icon: Option<(Icon, IconLayout, IconAlign)>,
    /// Custom sanitized SVG icon (`RegisteredResources` / `data:image/svg+xml`).
    pub custom_icon: Option<(CustomIcon, IconLayout, IconAlign)>,
    /// Data bars with "show bar only".
    pub hide_text: bool,
    /// Conditional web URL (`values.webUrl` / `columnFormatting.webUrl`).
    pub web_url: Option<String>,
}

impl CellStyle {
    pub fn is_empty(&self) -> bool {
        *self == CellStyle::default()
    }
}

/// The cells of one formatted column (a table column, a matrix value
/// field, a chart measure) as rules see them.
pub trait CellSource {
    /// Number of cells.
    fn cell_count(&self) -> usize;
    /// `true` for total and subtotal cells.
    fn is_total(&self, cell: usize) -> bool;
    /// Binds an input to a data column id (`None`: not in the data, the
    /// rule is skipped).
    fn bind(&self, input: &Input) -> Option<usize>;
    /// The value of bound column `column` at `cell`.
    fn value(&self, column: usize, cell: usize) -> Value;
    /// Value of a scope field (category or series column) at `cell` for
    /// per-point `scopeId` selectors. Default: `None`.
    fn scope_value(&self, _field: &FieldExpr, _cell: usize) -> Option<Value> {
        None
    }
    /// Formatted display text of bound column `column` at `cell`, if any.
    fn formatted_value(&self, _column: usize, _cell: usize) -> Option<String> {
        None
    }
}

/// Evaluates `rules` over every cell of `source` (later rules override
/// earlier ones for the same property).
pub fn evaluate_cells(
    rules: &[&CfRule],
    source: &dyn CellSource,
    theme: &ThemeResolver,
) -> Vec<CellStyle> {
    let n = source.cell_count();
    let mut out = vec![CellStyle::default(); n];
    for rule in rules {
        let Some(columns) = rule
            .inputs
            .iter()
            .map(|i| source.bind(i))
            .collect::<Option<Vec<usize>>>()
        else {
            continue;
        };
        let stats = Stats::collect(&columns, source, rule);
        let mut values = Vec::with_capacity(columns.len());
        for (cell, style) in out.iter_mut().enumerate() {
            let total = source.is_total(cell);
            let wanted = if total {
                rule.apply.totals()
            } else {
                rule.apply.values()
            };
            if !wanted {
                continue;
            }
            if let Some(scope) = &rule.scope
                && !scope.matches(source, cell)
            {
                continue;
            }
            values.clear();
            values.extend(columns.iter().map(|&c| source.value(c, cell)));
            match &rule.action {
                Action::Background(r) => {
                    if let Some(p) = r.paint(&values, &stats, theme) {
                        style.background = Some(p);
                    }
                }
                Action::FontColor(r) => {
                    if let Some(p) = r.paint(&values, &stats, theme) {
                        style.font = Some(p.color);
                    }
                }
                Action::Fill(r) => {
                    if let Some(p) = r.paint(&values, &stats, theme) {
                        style.fill = Some(p);
                    }
                }
                Action::DataBars(b) if !total => {
                    style.hide_text |= b.hide_text;
                    if let Some(v) = values.first()
                        && let Some(bar) = b.bar(v, &stats, theme)
                    {
                        style.bar = Some(bar);
                    }
                }
                Action::DataBars(_) => {}
                Action::Icon(i) => {
                    if let Some(icon) = i.icon(&values, &stats) {
                        style.icon = Some((icon, i.layout, i.align));
                        style.custom_icon = None;
                    } else if let Some(custom) = i.custom_icon(&values, &stats, theme) {
                        style.custom_icon = Some((custom, i.layout, i.align));
                        style.icon = None;
                    }
                }
                Action::WebUrl(u) => {
                    if let Some(url) = u.url(&values, &stats) {
                        style.web_url = Some(url);
                    }
                }
            }
        }
    }
    out
}

/// Extended conditional-formatting targets beyond cell/bar values:
/// container chrome (titles, subtitles, background, border), headers, totals,
/// cards, gauges, KPIs, and chart legend series overrides.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExtendedCfTarget {
    Container {
        object: String,
        property: String,
    },
    Visual {
        object: String,
        property: String,
        selector_metadata: Option<String>,
    },
}

/// One extended conditional-formatting rule.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtendedCfRule {
    pub target: ExtendedCfTarget,
    pub inputs: Vec<Input>,
    pub color: ColorRule,
}

/// One extended conditional text rule (`fx` on `title.text`, `subTitle.text`,
/// `actionButton` text, card labels, etc.).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtendedTextRule {
    pub target: ExtendedCfTarget,
    pub inputs: Vec<Input>,
    pub text: TextRule,
}

/// One extended conditional web-URL rule (`visualLink.url`, etc.).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtendedUrlRule {
    pub target: ExtendedCfTarget,
    pub inputs: Vec<Input>,
    pub url: UrlRule,
}

/// Extended conditional formats parsed from `containerObjects` and `objects`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExtendedCfSpec {
    pub rules: Vec<ExtendedCfRule>,
    pub text_rules: Vec<ExtendedTextRule>,
    pub url_rules: Vec<ExtendedUrlRule>,
}

impl ExtendedCfSpec {
    /// Parses extended conditional formats (titles, headers, totals, cards,
    /// gauges, KPIs, text `fx`, URLs, and legend-series fills) from `visual`.
    pub fn parse(visual: &Visual) -> Self {
        parse::parse_extended(visual)
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.text_rules.is_empty() && self.url_rules.is_empty()
    }

    /// The distinct model fields referenced by extended rules.
    pub fn field_inputs(&self) -> Vec<&FieldExpr> {
        let mut out: Vec<&FieldExpr> = Vec::new();
        let all_inputs = self
            .rules
            .iter()
            .flat_map(|r| r.inputs.iter())
            .chain(self.text_rules.iter().flat_map(|r| r.inputs.iter()))
            .chain(self.url_rules.iter().flat_map(|r| r.inputs.iter()));
        for input in all_inputs {
            if let Input::Field(f) = input
                && !out.iter().any(|o| same_input(o, f))
            {
                out.push(f);
            }
        }
        out
    }

    /// Extended field inputs that should be planned as hidden query fields
    /// (container chrome, cards, gauges, KPIs, text `fx`, URLs, and grid headers/totals).
    pub fn query_field_inputs(&self) -> Vec<&FieldExpr> {
        self.field_inputs()
    }

    /// Finds a container rule for `(object, property)`.
    pub fn container_rule(&self, object: &str, property: &str) -> Option<&ExtendedCfRule> {
        self.rules.iter().find(|r| match &r.target {
            ExtendedCfTarget::Container {
                object: o,
                property: p,
            } => o == object && p == property,
            _ => false,
        })
    }

    /// Finds a container text rule for `(object, property)` (e.g. `title.text`, `subTitle.text`).
    pub fn container_text_rule(&self, object: &str, property: &str) -> Option<&ExtendedTextRule> {
        self.text_rules.iter().find(|r| match &r.target {
            ExtendedCfTarget::Container {
                object: o,
                property: p,
            } => o == object && p == property,
            _ => false,
        })
    }

    /// Finds a visual rule for `(object, property)` with optional `metadata`.
    pub fn visual_rule(
        &self,
        object: &str,
        property: &str,
        metadata: Option<&str>,
    ) -> Option<&ExtendedCfRule> {
        self.rules.iter().find(|r| match &r.target {
            ExtendedCfTarget::Visual {
                object: o,
                property: p,
                selector_metadata,
            } => target_matches(
                o,
                p,
                selector_metadata.as_deref(),
                object,
                property,
                metadata,
            ),
            _ => false,
        })
    }

    /// Finds a visual text rule for `(object, property)` with optional `metadata`.
    pub fn visual_text_rule(
        &self,
        object: &str,
        property: &str,
        metadata: Option<&str>,
    ) -> Option<&ExtendedTextRule> {
        self.text_rules.iter().find(|r| match &r.target {
            ExtendedCfTarget::Visual {
                object: o,
                property: p,
                selector_metadata,
            } => target_matches(
                o,
                p,
                selector_metadata.as_deref(),
                object,
                property,
                metadata,
            ),
            _ => false,
        })
    }

    /// Finds a visual URL rule for `(object, property)` with optional `metadata`.
    pub fn visual_url_rule(
        &self,
        object: &str,
        property: &str,
        metadata: Option<&str>,
    ) -> Option<&ExtendedUrlRule> {
        self.url_rules.iter().find(|r| match &r.target {
            ExtendedCfTarget::Visual {
                object: o,
                property: p,
                selector_metadata,
            } => target_matches(
                o,
                p,
                selector_metadata.as_deref(),
                object,
                property,
                metadata,
            ),
            _ => false,
        })
    }
}

fn target_matches(
    o: &str,
    p: &str,
    selector_metadata: Option<&str>,
    object: &str,
    property: &str,
    metadata: Option<&str>,
) -> bool {
    o == object
        && p == property
        && match (metadata, selector_metadata) {
            (Some(m), Some(sm)) => m == sm,
            (None, None) => true,
            (Some(_), None) => true,
            (None, Some(_)) => false,
        }
}

/// Evaluates a scalar [`ExtendedCfRule`] over `source` (using row 0 by default)
/// and returns the resolved [`Paint`].
pub fn evaluate_scalar_paint(
    rule: &ExtendedCfRule,
    source: &dyn CellSource,
    theme: &ThemeResolver,
) -> Option<Paint> {
    let n = source.cell_count();
    if n == 0 {
        return None;
    }
    let cols: Vec<usize> = rule
        .inputs
        .iter()
        .filter_map(|inp| source.bind(inp))
        .collect();
    if cols.len() != rule.inputs.len() {
        return None;
    }
    let temp_rule = CfRule {
        target: None,
        apply: ApplyTo::Values,
        scope: None,
        inputs: rule.inputs.clone(),
        action: Action::Fill(rule.color.clone()),
        origin: String::new(),
    };
    let stats = Stats::collect(&cols, source, &temp_rule);
    let values: Vec<Value> = cols.iter().map(|&c| source.value(c, 0)).collect();
    rule.color.paint(&values, &stats, theme)
}

/// Evaluates a scalar [`ExtendedCfRule`] against a [`DataView`] (supporting
/// `Single`, `Table`, `Categorical`, and `Matrix` data views, including hidden
/// conditional-formatting fields).
pub fn evaluate_dataview_paint(
    rule: &ExtendedCfRule,
    dv: &DataView,
    theme: &ThemeResolver,
) -> Option<Paint> {
    let source = DataViewCells { dv };
    evaluate_scalar_paint(rule, &source, theme)
}

/// Evaluates a scalar [`ExtendedTextRule`] against a [`DataView`].
pub fn evaluate_dataview_text(rule: &ExtendedTextRule, dv: &DataView) -> Option<String> {
    let source = DataViewCells { dv };
    evaluate_scalar_text(&rule.text, &rule.inputs, &source)
}

/// Evaluates a scalar [`ExtendedUrlRule`] against a [`DataView`].
pub fn evaluate_dataview_url(rule: &ExtendedUrlRule, dv: &DataView) -> Option<String> {
    let source = DataViewCells { dv };
    let n = source.cell_count();
    if n == 0 {
        return None;
    }
    let cols: Vec<usize> = rule
        .inputs
        .iter()
        .filter_map(|inp| source.bind(inp))
        .collect();
    if cols.len() != rule.inputs.len() {
        return None;
    }
    let temp_rule = CfRule {
        target: None,
        apply: ApplyTo::Values,
        scope: None,
        inputs: rule.inputs.clone(),
        action: Action::WebUrl(rule.url.clone()),
        origin: String::new(),
    };
    let stats = Stats::collect(&cols, &source, &temp_rule);
    let values: Vec<Value> = cols.iter().map(|&c| source.value(c, 0)).collect();
    rule.url.url(&values, &stats)
}

/// Evaluates a dynamic text `fx` expression (`{"expr": ...}` or static literal)
/// against a [`DataView`] (supporting `title.text`, `subTitle.text`,
/// `cardVisual` labels, and `actionButton` text).
pub fn evaluate_text_expr(expr: &Json, dv: &DataView) -> Option<String> {
    if let Some(static_text) = parse::static_text_expr(expr) {
        return Some(static_text);
    }
    let (inputs, rule) = parse::parse_text_expr(expr)?;
    let source = DataViewCells { dv };
    evaluate_scalar_text(&rule, &inputs, &source)
}

/// Evaluates a [`TextRule`] over `source` at row 0.
pub fn evaluate_scalar_text(
    rule: &TextRule,
    inputs: &[Input],
    source: &dyn CellSource,
) -> Option<String> {
    if source.cell_count() == 0 {
        return None;
    }
    let cols: Vec<usize> = inputs.iter().filter_map(|inp| source.bind(inp)).collect();
    if cols.len() != inputs.len() {
        return None;
    }
    let temp_rule = CfRule {
        target: None,
        apply: ApplyTo::Values,
        scope: None,
        inputs: inputs.to_vec(),
        action: Action::Background(ColorRule::FieldValue),
        origin: String::new(),
    };
    let stats = Stats::collect(&cols, source, &temp_rule);
    let values: Vec<Value> = cols.iter().map(|&c| source.value(c, 0)).collect();
    let formatted: Vec<Option<String>> =
        cols.iter().map(|&c| source.formatted_value(c, 0)).collect();
    rule.text(&values, &formatted, &stats)
}

/// Evaluates `dataPoint.fill` rules (including per-point `scopeId` and
/// `(category, series)` selectors) for one series of a `Categorical` [`DataView`].
pub fn evaluate_categorical_fills(
    rules: &[&CfRule],
    dv: &DataView,
    series_col: usize,
    series_field: Option<&FieldExpr>,
    series_value: Option<&Value>,
    theme: &ThemeResolver,
) -> Vec<Option<Color>> {
    let Some(cat) = dv.categorical.as_ref() else {
        return Vec::new();
    };
    let len = cat.len();
    let source = CategoricalPointCells {
        dv,
        cat,
        series_col,
        series_field,
        series_value,
        len,
    };
    evaluate_cells(rules, &source, theme)
        .into_iter()
        .map(|s| s.fill.map(|p| p.color))
        .collect()
}

struct CategoricalPointCells<'a> {
    dv: &'a DataView,
    cat: &'a crate::dataview::Categorical,
    series_col: usize,
    series_field: Option<&'a FieldExpr>,
    series_value: Option<&'a Value>,
    len: usize,
}

impl CellSource for CategoricalPointCells<'_> {
    fn cell_count(&self) -> usize {
        self.len
    }

    fn is_total(&self, _cell: usize) -> bool {
        false
    }

    fn bind(&self, input: &Input) -> Option<usize> {
        let Input::Field(field) = input else {
            return Some(self.series_col);
        };
        let meta = find_input(&self.dv.metadata, field)?;
        if let Some(p) = self.cat.values.iter().position(|v| v.meta_idx == meta) {
            return Some(p);
        }
        let h = self.cat.hidden.iter().position(|h| h.meta_idx == meta)?;
        Some(DV_HIDDEN + h)
    }

    fn value(&self, column: usize, cell: usize) -> Value {
        let found = if column >= DV_HIDDEN {
            self.cat
                .hidden
                .get(column - DV_HIDDEN)
                .and_then(|h| h.values.get(cell))
        } else {
            self.cat.values.get(column).and_then(|v| v.values.get(cell))
        };
        found.map(|v| v.raw.clone()).unwrap_or_default()
    }

    fn scope_value(&self, field: &FieldExpr, cell: usize) -> Option<Value> {
        if let (Some(sf), Some(sv)) = (self.series_field, self.series_value)
            && same_input(sf, field)
        {
            return Some(sv.clone());
        }
        for c in &self.cat.categories {
            let meta = self.dv.metadata.get(c.meta_idx)?;
            if meta_matches_any(meta, field) {
                return c.values.get(cell).map(|v| v.raw.clone());
            }
        }
        None
    }
}

fn meta_matches_any(meta: &ColumnMeta, field: &FieldExpr) -> bool {
    if meta_matches(meta, field) {
        return true;
    }
    let src = &meta.source;
    let prop = |p: &str| src.property.as_deref().is_some_and(|x| names_eq(x, p));
    let ent = |e: &str| src.entity.as_deref().is_some_and(|x| names_eq(x, e));
    match field {
        FieldExpr::Column { entity, property } => {
            src.kind == FieldRefKind::Column && ent(entity) && prop(property)
        }
        FieldExpr::HierarchyLevel {
            entity,
            hierarchy,
            level,
            ..
        } => {
            ent(entity)
                && prop(level)
                && src
                    .hierarchy
                    .as_deref()
                    .is_some_and(|h| names_eq(h, hierarchy))
        }
        _ => false,
    }
}

/// [`CellSource`] adapter over any [`DataView`] for scalar extended CF rules.
struct DataViewCells<'a> {
    dv: &'a DataView,
}

const DV_HIDDEN: usize = usize::MAX / 4;

impl CellSource for DataViewCells<'_> {
    fn cell_count(&self) -> usize {
        match self.dv.kind {
            DataViewKind::Single => usize::from(self.dv.single.is_some()),
            DataViewKind::Table => self
                .dv
                .table
                .as_ref()
                .map_or(0, |t| t.rows.len().max(usize::from(t.totals.is_some()))),
            DataViewKind::Categorical => self.dv.categorical.as_ref().map_or(0, |c| {
                c.len()
                    .max(usize::from(!c.values.is_empty() || !c.hidden.is_empty()))
            }),
            DataViewKind::Matrix => usize::from(self.dv.matrix.is_some()),
            DataViewKind::Empty => 0,
        }
    }

    fn is_total(&self, _cell: usize) -> bool {
        false
    }

    fn bind(&self, input: &Input) -> Option<usize> {
        let Input::Field(field) = input else {
            return Some(0);
        };
        let meta = find_input(&self.dv.metadata, field)?;
        match self.dv.kind {
            DataViewKind::Single => (meta == 0).then_some(0),
            DataViewKind::Table => {
                let t = self.dv.table.as_ref()?;
                if let Some(p) = t.columns.iter().position(|&m| m == meta) {
                    return Some(p);
                }
                let h = t.hidden.iter().position(|h| h.meta_idx == meta)?;
                Some(DV_HIDDEN + h)
            }
            DataViewKind::Categorical => {
                let c = self.dv.categorical.as_ref()?;
                if let Some(p) = c.values.iter().position(|v| v.meta_idx == meta) {
                    return Some(p);
                }
                let h = c.hidden.iter().position(|h| h.meta_idx == meta)?;
                Some(DV_HIDDEN + h)
            }
            DataViewKind::Matrix => {
                let m = self.dv.matrix.as_ref()?;
                if let Some(p) = m.values.iter().position(|&v| v == meta) {
                    return Some(p);
                }
                let h = m.hidden.iter().position(|&h| h == meta)?;
                Some(DV_HIDDEN + h)
            }
            DataViewKind::Empty => None,
        }
    }

    fn value(&self, column: usize, cell: usize) -> Value {
        match self.dv.kind {
            DataViewKind::Single => self
                .dv
                .single
                .as_ref()
                .map(|c| c.raw.clone())
                .unwrap_or_default(),
            DataViewKind::Table => {
                let Some(t) = self.dv.table.as_ref() else {
                    return Value::Blank;
                };
                let found = if column >= DV_HIDDEN {
                    t.hidden.get(column - DV_HIDDEN).and_then(|h| {
                        if t.rows.is_empty() {
                            h.total.as_ref()
                        } else {
                            h.values.get(cell)
                        }
                    })
                } else if t.rows.is_empty() {
                    t.totals.as_ref().and_then(|tot| tot.get(column))
                } else {
                    t.rows.get(cell).and_then(|r| r.get(column))
                };
                found.map(|c| c.raw.clone()).unwrap_or_default()
            }
            DataViewKind::Categorical => {
                let Some(c) = self.dv.categorical.as_ref() else {
                    return Value::Blank;
                };
                let found = if column >= DV_HIDDEN {
                    c.hidden
                        .get(column - DV_HIDDEN)
                        .and_then(|h| h.values.get(cell))
                } else {
                    c.values.get(column).and_then(|v| v.values.get(cell))
                };
                found.map(|v| v.raw.clone()).unwrap_or_default()
            }
            DataViewKind::Matrix => {
                let Some(m) = self.dv.matrix.as_ref() else {
                    return Value::Blank;
                };
                let col_idx = m.columns.len().saturating_sub(1);
                let found = if column >= DV_HIDDEN {
                    let h = column - DV_HIDDEN;
                    m.rows.hidden.get(col_idx * m.hidden.len() + h)
                } else {
                    m.rows.cells.get(col_idx * m.values.len() + column)
                };
                found.map(|v| v.raw.clone()).unwrap_or_default()
            }
            DataViewKind::Empty => Value::Blank,
        }
    }

    fn formatted_value(&self, column: usize, cell: usize) -> Option<String> {
        let cell_val = match self.dv.kind {
            DataViewKind::Single => self.dv.single.as_ref(),
            DataViewKind::Table => {
                let t = self.dv.table.as_ref()?;
                if column >= DV_HIDDEN {
                    t.hidden.get(column - DV_HIDDEN).and_then(|h| {
                        if t.rows.is_empty() {
                            h.total.as_ref()
                        } else {
                            h.values.get(cell)
                        }
                    })
                } else if t.rows.is_empty() {
                    t.totals.as_ref().and_then(|tot| tot.get(column))
                } else {
                    t.rows.get(cell).and_then(|r| r.get(column))
                }
            }
            DataViewKind::Categorical => {
                let c = self.dv.categorical.as_ref()?;
                if column >= DV_HIDDEN {
                    c.hidden
                        .get(column - DV_HIDDEN)
                        .and_then(|h| h.values.get(cell))
                } else {
                    c.values.get(column).and_then(|v| v.values.get(cell))
                }
            }
            DataViewKind::Matrix => {
                let m = self.dv.matrix.as_ref()?;
                let col_idx = m.columns.len().saturating_sub(1);
                if column >= DV_HIDDEN {
                    let h = column - DV_HIDDEN;
                    m.rows.hidden.get(col_idx * m.hidden.len() + h)
                } else {
                    m.rows.cells.get(col_idx * m.values.len() + column)
                }
            }
            DataViewKind::Empty => None,
        }?;
        if cell_val.raw == Value::Blank {
            None
        } else {
            Some(cell_val.formatted.clone())
        }
    }
}

#[cfg(test)]
mod tests;
