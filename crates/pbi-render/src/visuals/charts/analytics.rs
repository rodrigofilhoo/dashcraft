//! Chart analytics overlays & Small Multiples:
//! - Reference lines (`yAxisConstantLine`, `averageLine`, `minLine`, `maxLine`,
//!   `medianLine`, `percentileLine`)
//! - OLS trend line (`trendLine`)
//! - Error bars (`errorBars`)
//! - Forecast (`forecast`: Holt / Holt-Winters + v5.54 `bandAreaShow` / `bandLineShow`)
//! - Anomaly detection (`anomalyDetection` in line charts: expected band + outlier markers)
//! - Small Multiples (`Rows` role facet grid, up to 36 cells per page, pagination/scroll,
//!   shared Y axis, `objects.smallMultiples` formatting)

use pbi_model::Visual;
use serde_json::Value as Json;

use super::axis::{SCROLLBAR_SIZE, scrollbar};
use super::{ChartCtx, ChartData, ChartKind, PlotGeometry, bar, line, pie, scale, scatter};
use crate::analytics_math;
use crate::dataview::DataView;
use crate::scene::{
    Clip, Color, Group, Paint, PathBuilder, PathData, PathNode, PathSeg, Rect, RectNode, Stroke,
    TextAnchor,
};
use crate::text::TextStyle;
use crate::theme::ThemeResolver;
use crate::visuals::common::{ellipsize, text_node};

/// Maximum facet cells per page (`rows * cols <= 36`).
pub const SMALL_MULTIPLES_MAX_CELLS: u32 = 36;

/// Returns `true` if `visual` has a `Rows` projection for Small Multiples.
pub fn has_small_multiples(visual: &Visual, dv: &DataView) -> bool {
    let has_rows_role = visual.projections_for("Rows").next().is_some();
    has_rows_role
        && dv
            .categorical
            .as_ref()
            .is_some_and(|c| c.categories.len() >= 2)
}

fn default_sm_cols(total: usize) -> u32 {
    match total {
        0 | 1 => 1,
        2..=4 => 2,
        5..=9 => 3,
        10..=16 => 4,
        17..=25 => 5,
        _ => 6,
    }
}

fn resolve_sm_grid(
    req_rows: Option<u32>,
    req_cols: Option<u32>,
    total_facets: usize,
) -> (usize, usize) {
    let total = total_facets.max(1) as u32;
    let (rows, cols) = match (req_rows, req_cols) {
        (Some(r), Some(c)) => {
            let r = r.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            let max_c = analytics_math::sm_max(r, 1).1.max(1);
            let c = c.clamp(1, max_c);
            (r, c)
        }
        (Some(r), None) => {
            let r = r.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            let max_c = analytics_math::sm_max(r, 1).1.max(1);
            let c = total.div_ceil(r).clamp(1, max_c);
            (r, c)
        }
        (None, Some(c)) => {
            let c = c.clamp(1, SMALL_MULTIPLES_MAX_CELLS);
            let max_r = analytics_math::sm_max(1, c).0.max(1);
            let r = total.div_ceil(c).clamp(1, max_r);
            (r, c)
        }
        (None, None) => {
            let c = default_sm_cols(total_facets);
            let max_r = analytics_math::sm_max(1, c).0.max(1);
            let r = total.div_ceil(c).clamp(1, max_r);
            (r, c)
        }
    };
    (rows as usize, cols as usize)
}

fn compute_shared_y_domain(
    cc: &ChartCtx<'_>,
    facets: &[(String, Vec<usize>)],
) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut any = false;

    let include_zero = !matches!(
        cc.kind,
        ChartKind::Line | ChartKind::RealTimeLine | ChartKind::Scatter
    );

    match cc.kind {
        ChartKind::Bar(super::Stacking::Percent)
        | ChartKind::Column(super::Stacking::Percent)
        | ChartKind::PercentArea => {
            return Some((0.0, 1.0));
        }
        ChartKind::Bar(super::Stacking::Stacked)
        | ChartKind::Column(super::Stacking::Stacked)
        | ChartKind::Combo(super::Stacking::Stacked)
        | ChartKind::StackedArea => {
            for (_, idxs) in facets {
                let sub = subset_chart_data(cc.data, idxs);
                let primary: Vec<usize> = sub
                    .series
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| !s.secondary)
                    .map(|(i, _)| i)
                    .collect();
                let segs = bar::segments(&sub, &primary, 0..sub.len(), super::Stacking::Stacked);
                for s in segs {
                    if s.from.is_finite() {
                        lo = lo.min(s.from);
                        any = true;
                    }
                    if s.to.is_finite() {
                        hi = hi.max(s.to);
                        any = true;
                    }
                }
            }
        }
        _ => {
            for (_, idxs) in facets {
                let sub = subset_chart_data(cc.data, idxs);
                for s in sub.series.iter().filter(|s| !s.secondary) {
                    for v in s.values.iter().flatten().copied().filter(|v| v.is_finite()) {
                        lo = lo.min(v);
                        hi = hi.max(v);
                        any = true;
                    }
                }
            }
        }
    }

    if !any {
        return None;
    }
    if include_zero || (lo >= 0.0 && lo < hi * 0.6) || (hi <= 0.0 && hi > lo * 0.6) {
        lo = lo.min(0.0);
        hi = hi.max(0.0);
    }
    if (hi - lo).abs() <= f64::EPSILON {
        let pad = lo.abs().max(1.0) * 0.1;
        return Some((lo - pad, hi + pad));
    }
    if matches!(cc.kind, ChartKind::Line | ChartKind::RealTimeLine) && lo > 0.0 {
        Some(scale::nice_domain(lo, hi, 5))
    } else {
        Some((lo, hi))
    }
}

/// Renders a Small Multiples grid partitioned by the first `Rows` category.
pub fn render_small_multiples(cc: &ChartCtx<'_>, dv: &DataView) -> Option<Group> {
    let cat = dv.categorical.as_ref()?;
    let rows_meta_idx = dv
        .metadata
        .iter()
        .position(|m| m.roles.iter().any(|r| r == "Rows"))?;
    let facet_cat_idx = cat
        .categories
        .iter()
        .position(|c| c.meta_idx == rows_meta_idx)?;

    let facet_col = &cat.categories[facet_cat_idx];
    let mut facets: Vec<(String, Vec<usize>)> = Vec::new();
    for (r, cv) in facet_col.values.iter().enumerate() {
        let label = if cv.formatted.is_empty() {
            "(Blank)".to_owned()
        } else {
            cv.formatted.clone()
        };
        if let Some((_, idxs)) = facets.iter_mut().find(|(k, _)| k == &label) {
            idxs.push(r);
        } else {
            facets.push((label, vec![r]));
        }
    }
    if facets.is_empty() {
        return None;
    }

    let objs = cc.objects();
    let req_rows = objs
        .number("smallMultiples", "rows")
        .filter(|v| v.is_finite() && *v >= 1.0)
        .map(|v| v.round() as u32);
    let req_cols = objs
        .number("smallMultiples", "columns")
        .filter(|v| v.is_finite() && *v >= 1.0)
        .map(|v| v.round() as u32);
    let (grid_rows, cols) = resolve_sm_grid(req_rows, req_cols, facets.len());
    let page_cap = (grid_rows * cols).max(1);
    let total_facets = facets.len();
    let needs_scroll = total_facets > page_cap;

    let page_idx = objs
        .number("smallMultiples", "page")
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map_or(0usize, |v| v.floor() as usize);
    let total_pages = total_facets.div_ceil(page_cap);
    let page = page_idx.min(total_pages.saturating_sub(1));
    let start = page * page_cap;
    let end = (start + page_cap).min(total_facets);
    let visible_rows = (end - start).div_ceil(cols).max(1);

    let shared_y_axis = objs.bool("smallMultiples", "sharedYAxis").unwrap_or(true);
    let shared_y_domain = if shared_y_axis {
        compute_shared_y_domain(cc, &facets)
    } else {
        None
    };

    let gap = objs
        .number("smallMultiples", "padding")
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(8.0);
    let show_border = objs
        .bool("smallMultiples", "showBorder")
        .or_else(|| objs.bool("smallMultiples", "border"))
        .unwrap_or(true);
    let default_border = cc
        .visual
        .theme
        .named_color("backgroundNeutral")
        .unwrap_or(Color::rgb(0xE1, 0xDF, 0xDD));
    let border_color = objs
        .color("smallMultiples", "borderColor")
        .unwrap_or(default_border);
    let border_width = objs
        .number("smallMultiples", "borderWidth")
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.75);
    let bg_color = objs
        .color("smallMultiples", "backgroundColor")
        .or_else(|| objs.color("smallMultiples", "background"));

    let show_header = objs
        .bool("smallMultiples", "showHeader")
        .or_else(|| objs.bool("smallMultiples", "header"))
        .unwrap_or(true);
    let mut label_style = cc.visual.theme.text_class("label").with_size_pt(8.5);
    if let Some(c) = objs.color("smallMultiples", "headerColor") {
        label_style = label_style.with_color(c);
    }
    if let Some(sz) = objs
        .number("smallMultiples", "headerFontSize")
        .filter(|v| v.is_finite() && *v >= 4.0)
    {
        label_style = label_style.with_size_pt(sz);
    }
    if let Some(fam) = objs.text("smallMultiples", "headerFontFamily") {
        label_style = label_style.with_family(fam);
    }

    let scroll_reserve = if needs_scroll {
        SCROLLBAR_SIZE + 4.0
    } else {
        0.0
    };
    let grid_w = (cc.area.width - scroll_reserve).max(24.0);
    let cell_w = ((grid_w - gap * (cols as f64 - 1.0)) / cols as f64).max(24.0);
    let cell_h =
        ((cc.area.height - gap * (visible_rows as f64 - 1.0)) / visible_rows as f64).max(24.0);
    let header_h = if show_header {
        (label_style.line_height() + 4.0).max(16.0)
    } else {
        2.0
    };

    let mut root = Group::new().with_class("pbi-small-multiples");
    for (idx, (facet_name, row_indices)) in
        facets.into_iter().skip(start).take(end - start).enumerate()
    {
        let r_idx = idx / cols;
        let c_idx = idx % cols;
        let fx = cc.area.x + c_idx as f64 * (cell_w + gap);
        let fy = cc.area.y + r_idx as f64 * (cell_h + gap);
        let cell_rect = Rect::new(fx, fy, cell_w, cell_h);

        let mut fg = Group::new().with_class("pbi-small-multiple-cell");
        if bg_color.is_some() || show_border {
            let mut node = RectNode::new(cell_rect);
            if let Some(bg) = bg_color {
                node = node.fill(Paint::solid(bg));
            }
            if show_border && border_width > 0.0 {
                node = node.stroke(Stroke::new(border_color, border_width));
            }
            fg.push(node);
        }
        if show_header {
            let title = ellipsize(
                cc.visual.fonts,
                &facet_name,
                &label_style,
                (cell_w - 8.0).max(10.0),
            );
            fg.push(text_node(
                fx + 4.0,
                fy + label_style.ascent() + 2.0,
                &title,
                &label_style,
                TextAnchor::Start,
                None,
            ));
        }

        let sub_area = Rect::new(
            fx + 2.0,
            fy + header_h,
            (cell_w - 4.0).max(4.0),
            (cell_h - header_h - 2.0).max(4.0),
        );
        let sub_data = subset_chart_data(cc.data, &row_indices);
        let sub_cc = ChartCtx {
            visual: cc.visual,
            props: cc.props,
            data: &sub_data,
            kind: cc.kind,
            area: sub_area,
            shared_y_domain,
        };
        let (mut sub_group, geom) = match cc.kind {
            ChartKind::Pie | ChartKind::Donut => (pie::render(&sub_cc), None),
            ChartKind::Bar(s) => bar::render_bar_with_geometry(&sub_cc, s),
            ChartKind::Column(s) => bar::render_column_with_geometry(&sub_cc, s, false),
            ChartKind::Combo(s) => bar::render_column_with_geometry(&sub_cc, s, true),
            ChartKind::Line
            | ChartKind::Area
            | ChartKind::StackedArea
            | ChartKind::PercentArea
            | ChartKind::RealTimeLine => line::render_with_geometry(&sub_cc),
            ChartKind::Scatter => scatter::render_with_geometry(&sub_cc),
            _ => bar::render_column_with_geometry(&sub_cc, super::Stacking::Clustered, false),
        };
        if let Some(overlays) = render_overlays(&sub_cc, geom.as_ref()) {
            sub_group.push(overlays);
        }
        fg.push(sub_group);
        root.push(fg);
    }

    if needs_scroll {
        let track = Rect::new(
            cc.area.right() - SCROLLBAR_SIZE,
            cc.area.y,
            SCROLLBAR_SIZE,
            cc.area.height,
        );
        let visible = (page_cap as f64 / total_facets as f64).clamp(0.0, 1.0);
        let offset = if total_pages > 1 {
            (page as f64 / (total_pages - 1) as f64) * (1.0 - visible)
        } else {
            0.0
        };
        scrollbar(&mut root, track, visible, offset, true);
    }

    Some(root)
}

fn subset_chart_data(data: &ChartData, indices: &[usize]) -> ChartData {
    let categories = indices
        .iter()
        .filter_map(|&i| data.categories.get(i).cloned())
        .collect();
    let category_values = indices
        .iter()
        .filter_map(|&i| data.category_values.get(i).cloned())
        .collect();
    let series = data
        .series
        .iter()
        .map(|s| {
            let mut next = s.clone();
            next.values = indices
                .iter()
                .map(|&i| s.values.get(i).copied().unwrap_or(None))
                .collect();
            next.formatted = indices
                .iter()
                .map(|&i| s.formatted.get(i).cloned().unwrap_or_default())
                .collect();
            if !s.formats.is_empty() {
                next.formats = indices
                    .iter()
                    .map(|&i| s.formats.get(i).cloned().unwrap_or(None))
                    .collect();
            }
            if !s.fills.is_empty() {
                next.fills = indices
                    .iter()
                    .map(|&i| s.fills.get(i).copied().unwrap_or(None))
                    .collect();
            }
            if !s.highlights.is_empty() {
                next.highlights = indices
                    .iter()
                    .map(|&i| s.highlights.get(i).copied().unwrap_or(None))
                    .collect();
            }
            next
        })
        .collect();
    let mut out = data.clone();
    out.categories = categories;
    out.category_values = category_values;
    out.series = series;
    out.truncated = false;
    out
}

fn entry_bool(props: &Json, prop: &str) -> Option<bool> {
    let raw = props.get(prop)?.pointer("/expr/Literal/Value")?.as_str()?;
    match raw {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn entry_number(props: &Json, prop: &str) -> Option<f64> {
    let raw = props.get(prop)?.pointer("/expr/Literal/Value")?.as_str()?;
    raw.trim_end_matches(['D', 'L', 'M', 'd', 'l', 'm'])
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

fn entry_text(props: &Json, prop: &str) -> Option<String> {
    let raw = props.get(prop)?.pointer("/expr/Literal/Value")?.as_str()?;
    let trimmed = raw.trim();
    if trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2 {
        Some(trimmed[1..trimmed.len() - 1].to_owned())
    } else {
        Some(trimmed.to_owned())
    }
}

fn entry_color(props: &Json, prop: &str, resolver: &ThemeResolver) -> Option<Color> {
    props.get(prop).and_then(|v| resolver.color(v))
}

fn entry_stroke(
    props: &Json,
    default_color: Color,
    default_width: f64,
    default_dash: Option<Vec<f64>>,
    resolver: &ThemeResolver,
) -> Stroke {
    let color = entry_color(props, "lineColor", resolver).unwrap_or(default_color);
    let transparency = entry_number(props, "transparency")
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    let opacity = 1.0 - transparency / 100.0;
    let width = entry_number(props, "lineWidth")
        .filter(|w| *w > 0.0)
        .unwrap_or(default_width);
    let dash = match entry_text(props, "style")
        .as_deref()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("solid") => Vec::new(),
        Some("dotted") => vec![1.5, 2.5],
        Some("dashed") => vec![4.0, 3.0],
        _ => default_dash.unwrap_or_default(),
    };
    let mut stroke = Stroke::new(color, width).with_opacity(opacity);
    if !dash.is_empty() {
        stroke = stroke.with_dash(dash);
    }
    stroke
}

fn enabled_entries<'a>(visual: &'a Visual, key: &str) -> Vec<&'a Json> {
    visual
        .objects
        .get(key)
        .and_then(Json::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|e| e.get("properties"))
                .filter(|p| entry_bool(p, "show").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

/// Renders analytics overlays (reference lines, OLS trend line, error bars,
/// Holt-Winters forecast + confidence band, anomaly markers) onto `geom`.
pub fn render_overlays(cc: &ChartCtx<'_>, geom: Option<&PlotGeometry>) -> Option<Group> {
    let geom = geom?;
    let plot = geom.rect;
    if plot.width <= 4.0 || plot.height <= 4.0 {
        return None;
    }
    let visual = cc.visual.visual;
    let first_series = cc.data.series.first()?;
    let n_cats = cc.data.categories.len();
    let continuous = cc.data.continuous_kind().is_some();

    let domain_x = |i: usize| -> f64 {
        if continuous {
            cc.data.category_number(i).unwrap_or(i as f64)
        } else {
            i as f64
        }
    };

    let cat_px = |i: usize| -> f64 {
        let dx = domain_x(i);
        if geom.horizontal {
            geom.y_scale.map(dx)
        } else {
            geom.x_scale.map(dx)
        }
    };

    let val_px = |v: f64| -> f64 {
        if geom.horizontal {
            geom.x_scale.map_clamped(v)
        } else {
            geom.y_scale.map_clamped(v)
        }
    };

    let mut g = Group::new()
        .with_class("pbi-analytics-overlays")
        .with_clip(Clip::rect(plot));
    let mut any = false;
    let resolver = cc.resolver();
    let label_style = TextStyle::default()
        .with_size_pt(7.5)
        .with_color(Color::rgb(0x60, 0x5E, 0x5C));

    let mut draw_ref_line = |val: f64, label: &str, stroke: Stroke, show_label: bool| {
        if !val.is_finite() {
            return;
        }
        let pos = val_px(val);
        let mut p = PathData::new();
        if geom.horizontal {
            p.segs.push(PathSeg::MoveTo(pos, plot.y));
            p.segs.push(PathSeg::LineTo(pos, plot.bottom()));
            g.push(PathNode::new(p).stroke(stroke));
            if show_label {
                g.push(text_node(
                    pos - 3.0,
                    plot.y + 10.0,
                    format!("{label}: {val:.1}"),
                    &label_style,
                    TextAnchor::End,
                    None,
                ));
            }
        } else {
            p.segs.push(PathSeg::MoveTo(plot.x, pos));
            p.segs.push(PathSeg::LineTo(plot.right(), pos));
            g.push(PathNode::new(p).stroke(stroke));
            if show_label {
                g.push(text_node(
                    plot.right() - 2.0,
                    (pos - 3.0).max(plot.y + 8.0),
                    format!("{label}: {val:.1}"),
                    &label_style,
                    TextAnchor::End,
                    None,
                ));
            }
        }
        any = true;
    };

    // 1. Reference lines
    for props in enabled_entries(visual, "yAxisConstantLine") {
        if let Some(v) = entry_number(props, "value") {
            let stroke = entry_stroke(
                props,
                Color::rgb(0xD8, 0x3B, 0x01),
                1.25,
                Some(vec![4.0, 3.0]),
                resolver,
            );
            let show_lbl = entry_bool(props, "dataLabelShow").unwrap_or(true);
            let name = entry_text(props, "displayName").unwrap_or_else(|| "Const".to_owned());
            draw_ref_line(v, &name, stroke, show_lbl);
        }
    }
    for props in enabled_entries(visual, "averageLine") {
        if let Some(avg) = analytics_math::mean_v(&first_series.values) {
            let stroke = entry_stroke(
                props,
                Color::rgb(0x00, 0x78, 0xD4),
                1.25,
                Some(vec![4.0, 3.0]),
                resolver,
            );
            let show_lbl = entry_bool(props, "dataLabelShow").unwrap_or(true);
            draw_ref_line(avg, "Avg", stroke, show_lbl);
        }
    }
    for props in enabled_entries(visual, "minLine") {
        if let Some(mn) = analytics_math::min_v(&first_series.values) {
            let stroke = entry_stroke(
                props,
                Color::rgb(0x10, 0x7C, 0x10),
                1.25,
                Some(vec![4.0, 3.0]),
                resolver,
            );
            let show_lbl = entry_bool(props, "dataLabelShow").unwrap_or(true);
            draw_ref_line(mn, "Min", stroke, show_lbl);
        }
    }
    for props in enabled_entries(visual, "maxLine") {
        if let Some(mx) = analytics_math::max_v(&first_series.values) {
            let stroke = entry_stroke(
                props,
                Color::rgb(0xA8, 0x00, 0x00),
                1.25,
                Some(vec![4.0, 3.0]),
                resolver,
            );
            let show_lbl = entry_bool(props, "dataLabelShow").unwrap_or(true);
            draw_ref_line(mx, "Max", stroke, show_lbl);
        }
    }
    for props in enabled_entries(visual, "medianLine") {
        if let Some(med) = analytics_math::percentile_v(&first_series.values, 0.5) {
            let stroke = entry_stroke(
                props,
                Color::rgb(0x87, 0x64, 0xB8),
                1.25,
                Some(vec![4.0, 3.0]),
                resolver,
            );
            let show_lbl = entry_bool(props, "dataLabelShow").unwrap_or(true);
            draw_ref_line(med, "Med", stroke, show_lbl);
        }
    }
    for props in enabled_entries(visual, "percentileLine") {
        let pct = entry_number(props, "percentile")
            .unwrap_or(90.0)
            .clamp(0.0, 100.0);
        if let Some(pval) = analytics_math::percentile_v(&first_series.values, pct / 100.0) {
            let stroke = entry_stroke(
                props,
                Color::rgb(0x00, 0x82, 0x72),
                1.25,
                Some(vec![4.0, 3.0]),
                resolver,
            );
            let show_lbl = entry_bool(props, "dataLabelShow").unwrap_or(true);
            draw_ref_line(pval, &format!("P{pct:.0}"), stroke, show_lbl);
        }
    }

    // 2. OLS Trend line
    for props in enabled_entries(visual, "trendLine") {
        let combine = entry_bool(props, "combineSeries").unwrap_or(true);
        let series_list: Vec<&super::SeriesData> = if combine {
            vec![first_series]
        } else {
            cc.data.series.iter().collect()
        };
        let stroke = entry_stroke(
            props,
            Color::rgb(0x32, 0x31, 0x30),
            1.5,
            Some(vec![5.0, 3.0]),
            resolver,
        );
        for sd in series_list {
            let pts: Vec<(f64, Option<f64>)> = (0..n_cats)
                .map(|i| (domain_x(i), sd.values.get(i).copied().flatten()))
                .collect();
            let Some((slope, intercept)) = analytics_math::ols(&pts) else {
                continue;
            };
            let valid_xs: Vec<f64> = pts
                .iter()
                .filter_map(|(x, y)| y.filter(|v| v.is_finite()).map(|_| *x))
                .collect();
            let (Some(&x_min), Some(&x_max)) = (valid_xs.first(), valid_xs.last()) else {
                continue;
            };
            let (x0, x1) = (
                valid_xs.iter().copied().fold(x_min, f64::min),
                valid_xs.iter().copied().fold(x_max, f64::max),
            );
            let y0 = slope * x0 + intercept;
            let y1 = slope * x1 + intercept;
            let mut p = PathData::new();
            if geom.horizontal {
                p.segs
                    .push(PathSeg::MoveTo(val_px(y0), geom.y_scale.map(x0)));
                p.segs
                    .push(PathSeg::LineTo(val_px(y1), geom.y_scale.map(x1)));
            } else {
                p.segs
                    .push(PathSeg::MoveTo(geom.x_scale.map(x0), val_px(y0)));
                p.segs
                    .push(PathSeg::LineTo(geom.x_scale.map(x1), val_px(y1)));
            }
            g.push(PathNode::new(p).stroke(stroke.clone()));
            any = true;
        }
    }

    // 3. Error bars
    for props in enabled_entries(visual, "errorBars") {
        let valid: Vec<(usize, f64)> = first_series
            .values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.filter(|x| x.is_finite()).map(|x| (i, x)))
            .collect();
        if valid.is_empty() {
            continue;
        }
        let l_pct = entry_number(props, "lowerPercentage")
            .or_else(|| entry_number(props, "percentage"))
            .map(|p| if p > 1.0 { p / 100.0 } else { p.max(0.0) });
        let u_pct = entry_number(props, "upperPercentage")
            .or_else(|| entry_number(props, "percentage"))
            .map(|p| if p > 1.0 { p / 100.0 } else { p.max(0.0) });

        let fallback_err = if l_pct.is_none() && u_pct.is_none() {
            let mean = analytics_math::mean_v(&first_series.values).unwrap_or(0.0);
            let var = valid.iter().map(|&(_, v)| (v - mean).powi(2)).sum::<f64>()
                / valid.len().max(1) as f64;
            let span = (geom.y_scale.d1 - geom.y_scale.d0).abs().max(1e-9);
            (var.sqrt() * 0.5).max(span * 0.04)
        } else {
            0.0
        };

        let color = entry_color(props, "barColor", resolver)
            .or_else(|| entry_color(props, "lineColor", resolver))
            .unwrap_or(Color::rgb(0x60, 0x5E, 0x5C));
        let stroke = Stroke::new(color, 1.0);

        for &(i, v) in &valid {
            let (lo, hi) = if let (Some(lp), Some(up)) = (l_pct, u_pct) {
                analytics_math::error_pct(v, lp, up)
            } else {
                (v - fallback_err, v + fallback_err)
            };
            let c_px = cat_px(i);
            let p_lo = val_px(lo);
            let p_hi = val_px(hi);
            let mut p = PathData::new();
            if geom.horizontal {
                p.segs.push(PathSeg::MoveTo(p_lo, c_px));
                p.segs.push(PathSeg::LineTo(p_hi, c_px));
                p.segs.push(PathSeg::MoveTo(p_lo, c_px - 3.0));
                p.segs.push(PathSeg::LineTo(p_lo, c_px + 3.0));
                p.segs.push(PathSeg::MoveTo(p_hi, c_px - 3.0));
                p.segs.push(PathSeg::LineTo(p_hi, c_px + 3.0));
            } else {
                p.segs.push(PathSeg::MoveTo(c_px, p_hi));
                p.segs.push(PathSeg::LineTo(c_px, p_lo));
                p.segs.push(PathSeg::MoveTo(c_px - 3.0, p_hi));
                p.segs.push(PathSeg::LineTo(c_px + 3.0, p_hi));
                p.segs.push(PathSeg::MoveTo(c_px - 3.0, p_lo));
                p.segs.push(PathSeg::LineTo(c_px + 3.0, p_lo));
            }
            g.push(PathNode::new(p).stroke(stroke.clone()));
        }
        any = true;
    }

    // 4. Forecast (Holt / Holt-Winters + v5.54 bandAreaShow / bandLineShow)
    if !geom.horizontal {
        for props in enabled_entries(visual, "forecast") {
            let vals = analytics_math::finite(&first_series.values);
            if vals.len() < 2 {
                continue;
            }
            let horizon = entry_number(props, "forecastLength")
                .unwrap_or(3.0)
                .clamp(1.0, 100.0) as usize;
            let season = entry_number(props, "seasonality")
                .filter(|s| *s >= 2.0)
                .map(|s| s.round() as usize);
            let ignore_last = entry_number(props, "ignoreLast")
                .unwrap_or(0.0)
                .max(0.0)
                .round() as usize;
            let conf = entry_number(props, "confidenceLevel")
                .map(|c| if c > 1.0 { c / 100.0 } else { c })
                .filter(|c| *c > 0.0 && *c < 1.0)
                .unwrap_or(0.95);

            let res = analytics_math::holt_winters(&vals, horizon, season, ignore_last, conf);
            if res.points.is_empty() {
                continue;
            }

            let line_color =
                entry_color(props, "lineColor", resolver).unwrap_or(Color::rgb(0x11, 0x8D, 0xFF));
            let line_stroke = entry_stroke(props, line_color, 1.5, Some(vec![3.0, 3.0]), resolver);
            let band_area_show = entry_bool(props, "bandAreaShow").unwrap_or(true);
            let band_line_show = entry_bool(props, "bandLineShow").unwrap_or(false);
            let band_match = entry_bool(props, "bandAreaMatchColor").unwrap_or(true);
            let band_color = if band_match {
                line_color
            } else {
                entry_color(props, "bandAreaColor", resolver).unwrap_or(line_color)
            };
            let band_trans = entry_number(props, "bandAreaTransparency")
                .unwrap_or(80.0)
                .clamp(0.0, 100.0);
            let band_opacity = 1.0 - band_trans / 100.0;

            let n = vals.len();
            let start_idx = n.saturating_sub(ignore_last);
            let last_hist_idx = start_idx.saturating_sub(1);
            let last_hist_x = cat_px(last_hist_idx.min(n_cats.saturating_sub(1)));
            let last_hist_y = val_px(vals[last_hist_idx]);

            let future_total = (start_idx + horizon).saturating_sub(n_cats).max(1);
            let right_edge_x = cat_px(n_cats.saturating_sub(1));
            let step_x = ((plot.right() - right_edge_x).max(0.0)) / future_total as f64;

            let px_of = |idx: usize| -> f64 {
                if idx < n_cats {
                    cat_px(idx)
                } else {
                    let k = idx - n_cats + 1;
                    (right_edge_x + k as f64 * step_x).min(plot.right())
                }
            };

            let mapped: Vec<(f64, f64, f64, f64)> = res
                .points
                .iter()
                .map(|pt| {
                    (
                        px_of(pt.index),
                        val_px(pt.value),
                        val_px(pt.lower),
                        val_px(pt.upper),
                    )
                })
                .collect();

            if band_area_show && !mapped.is_empty() {
                let mut b = PathBuilder::new();
                b.move_to(last_hist_x, last_hist_y);
                for &(px, _, _, py_hi) in &mapped {
                    b.line_to(px, py_hi);
                }
                for &(px, _, py_lo, _) in mapped.iter().rev() {
                    b.line_to(px, py_lo);
                }
                b.close();
                g.push(PathNode::new(b.build()).fill(Paint::new(band_color, band_opacity)));
            }

            if band_line_show && !mapped.is_empty() {
                let band_line_color = if entry_bool(props, "bandLineMatchColor").unwrap_or(true) {
                    line_color
                } else {
                    band_color
                };
                let bl_stroke = Stroke::new(band_line_color, 1.0).with_dash(vec![2.0, 2.0]);
                let mut upper_p = PathBuilder::new();
                let mut lower_p = PathBuilder::new();
                upper_p.move_to(last_hist_x, last_hist_y);
                lower_p.move_to(last_hist_x, last_hist_y);
                for &(px, _, py_lo, py_hi) in &mapped {
                    upper_p.line_to(px, py_hi);
                    lower_p.line_to(px, py_lo);
                }
                g.push(PathNode::new(upper_p.build()).stroke(bl_stroke.clone()));
                g.push(PathNode::new(lower_p.build()).stroke(bl_stroke));
            }

            let mut f_path = PathBuilder::new();
            f_path.move_to(last_hist_x, last_hist_y);
            for &(px, py, _, _) in &mapped {
                f_path.line_to(px, py);
            }
            g.push(PathNode::new(f_path.build()).stroke(line_stroke));
            any = true;
        }
    }

    // 5. Anomaly detection (lineChart & line-family charts)
    let is_line_chart = matches!(
        cc.kind,
        ChartKind::Line
            | ChartKind::RealTimeLine
            | ChartKind::Area
            | ChartKind::StackedArea
            | ChartKind::PercentArea
    );
    if is_line_chart && !geom.horizontal {
        for props in enabled_entries(visual, "anomalyDetection") {
            let sensitivity = entry_number(props, "sensitivity")
                .map(|s| if s > 1.0 { s / 100.0 } else { s })
                .unwrap_or(0.7)
                .clamp(0.0, 1.0);
            let res = analytics_math::detect_anomalies(&first_series.values, sensitivity);
            if res.points.len() < 3 {
                continue;
            }

            let band_color = entry_color(props, "expectedValueRangeColor", resolver)
                .unwrap_or(Color::rgb(0x9A, 0xA0, 0xA6));
            let band_pts: Vec<(f64, f64, f64)> = res
                .points
                .iter()
                .filter(|pt| pt.observed.is_some())
                .map(|pt| (cat_px(pt.index), val_px(pt.lower), val_px(pt.upper)))
                .collect();
            if band_pts.len() >= 2 {
                let mut b = PathBuilder::new();
                for (k, &(px, _, py_hi)) in band_pts.iter().enumerate() {
                    if k == 0 {
                        b.move_to(px, py_hi);
                    } else {
                        b.line_to(px, py_hi);
                    }
                }
                for &(px, py_lo, _) in band_pts.iter().rev() {
                    b.line_to(px, py_lo);
                }
                b.close();
                g.push(PathNode::new(b.build()).fill(Paint::new(band_color, 0.18)));
            }

            let marker_color = entry_color(props, "anomalyColor", resolver)
                .unwrap_or(Color::rgb(0xD1, 0x34, 0x38));
            for pt in &res.points {
                if pt.is_anomaly
                    && let Some(obs) = pt.observed
                {
                    let cx = cat_px(pt.index);
                    let cy = val_px(obs);
                    g.push(
                        PathNode::new(PathData::pie_slice(cx, cy, 4.5, 0.0, 0.0, 360.0))
                            .fill(Paint::solid(marker_color))
                            .stroke(Stroke::new(Color::WHITE, 1.0)),
                    );
                }
            }
            any = true;
        }
    }

    if any { Some(g) } else { None }
}
