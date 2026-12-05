//! Chart analytics overlays & Small Multiples:
//! - Reference lines (`yAxisConstantLine`, `averageLine`, `minLine`, `maxLine`,
//!   `medianLine`, `percentileLine`, `trendLine`)
//! - Error bars (`errorBars`)
//! - Forecast (`forecast`: double exponential smoothing + confidence band)
//! - Anomaly detection (`anomalyDetection`: z-score outliers)
//! - Small Multiples (`Rows` role facet grid)

use pbi_model::Visual;

use super::{ChartCtx, ChartData, ChartKind, bar, line, pie, scatter};
use crate::dataview::DataView;
use crate::scene::{
    Color, Group, Insets, Paint, PathData, PathNode, PathSeg, Rect, RectNode, Stroke, TextAnchor,
};
use crate::text::TextStyle;
use crate::visuals::common::{ellipsize, text_node};

/// Returns `true` if `visual` has a `Rows` projection for Small Multiples.
pub fn has_small_multiples(visual: &Visual, dv: &DataView) -> bool {
    let has_rows_role = visual.projections_for("Rows").next().is_some();
    has_rows_role
        && dv
            .categorical
            .as_ref()
            .is_some_and(|c| c.categories.len() >= 2)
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

    let n = facets.len().min(12);
    let cols = if n <= 1 {
        1
    } else if n <= 4 {
        2
    } else {
        3
    };
    let rows_count = n.div_ceil(cols);
    let gap = 8.0;
    let cell_w = ((cc.area.width - gap * (cols as f64 - 1.0)) / cols as f64).max(24.0);
    let cell_h = ((cc.area.height - gap * (rows_count as f64 - 1.0)) / rows_count as f64).max(24.0);
    let header_h = 18.0;

    let label_style = cc.visual.theme.text_class("label").with_size_pt(8.5);
    let border_color = cc
        .visual
        .theme
        .named_color("backgroundNeutral")
        .unwrap_or(Color::rgb(0xE1, 0xDF, 0xDD));

    let mut root = Group::new().with_class("pbi-small-multiples");
    for (idx, (facet_name, row_indices)) in facets.into_iter().take(n).enumerate() {
        let r_idx = idx / cols;
        let c_idx = idx % cols;
        let fx = cc.area.x + c_idx as f64 * (cell_w + gap);
        let fy = cc.area.y + r_idx as f64 * (cell_h + gap);
        let cell_rect = Rect::new(fx, fy, cell_w, cell_h);

        let mut fg = Group::new().with_class("pbi-small-multiple-cell");
        fg.push(RectNode::new(cell_rect).stroke(Stroke::new(border_color, 0.75)));
        let title = ellipsize(
            cc.visual.fonts,
            &facet_name,
            &label_style,
            (cell_w - 8.0).max(10.0),
        );
        fg.push(text_node(
            fx + 4.0,
            fy + 13.0,
            &title,
            &label_style,
            TextAnchor::Start,
            None,
        ));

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
        };
        let sub_group = match cc.kind {
            ChartKind::Pie | ChartKind::Donut => pie::render(&sub_cc),
            ChartKind::Bar(s) => bar::render_bar(&sub_cc, s),
            ChartKind::Column(s) => bar::render_column(&sub_cc, s, false),
            ChartKind::Combo(s) => bar::render_column(&sub_cc, s, true),
            ChartKind::Line
            | ChartKind::Area
            | ChartKind::StackedArea
            | ChartKind::PercentArea
            | ChartKind::RealTimeLine => line::render(&sub_cc),
            ChartKind::Scatter => scatter::render(&sub_cc),
            _ => bar::render_column(&sub_cc, super::Stacking::Clustered, false),
        };
        fg.push(sub_group);
        root.push(fg);
    }
    Some(root)
}

fn subset_chart_data(data: &ChartData, indices: &[usize]) -> ChartData {
    let categories = indices
        .iter()
        .filter_map(|&i| data.categories.get(i).cloned())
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
    out.series = series;
    out.truncated = false;
    out
}

fn obj_enabled(visual: &Visual, key: &str) -> bool {
    visual
        .objects
        .get(key)
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|e| e.get("properties"))
        .and_then(|p| p.get("show"))
        .and_then(|s| s.pointer("/expr/Literal/Value"))
        .and_then(|v| v.as_str())
        .is_some_and(|s| s == "true")
}

fn obj_number(visual: &Visual, key: &str, prop: &str) -> Option<f64> {
    let raw = visual
        .objects
        .get(key)?
        .as_array()?
        .first()?
        .get("properties")?
        .get(prop)?
        .pointer("/expr/Literal/Value")?
        .as_str()?;
    raw.trim_end_matches(['D', 'L', 'M', 'd', 'l', 'm'])
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

/// Renders analytics overlays (reference lines, trend line, error bars,
/// exponential smoothing forecast + confidence band, anomaly markers) onto `area`.
pub fn render_overlays(cc: &ChartCtx<'_>) -> Option<Group> {
    let visual = cc.visual.visual;
    let first_series = cc.data.series.first()?;
    let nums: Vec<(usize, f64)> = first_series
        .values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|n| (i, n)))
        .collect();
    if nums.is_empty() {
        return None;
    }

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &(_, v) in &nums {
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }
    let min_v = min_v.min(0.0);
    let span = (max_v - min_v).max(1e-9);
    let plot = cc.area.inset(Insets {
        left: 28.0,
        top: 14.0,
        right: 28.0,
        bottom: 14.0,
    });
    if plot.width <= 8.0 || plot.height <= 8.0 {
        return None;
    }
    let y_of = |v: f64| plot.y + plot.height - ((v - min_v) / span) * plot.height;
    let n_cats = cc.data.categories.len().max(1);
    let x_of = |i: usize| {
        if n_cats <= 1 {
            plot.x + plot.width * 0.5
        } else {
            plot.x + (i as f64 / (n_cats - 1) as f64) * plot.width
        }
    };

    let mut g = Group::new().with_class("pbi-analytics-overlays");
    let mut any = false;
    let label_style = TextStyle::default()
        .with_size_pt(7.5)
        .with_color(Color::rgb(0x60, 0x5E, 0x5C));

    let mut draw_ref_line = |val: f64, label: &str, color: Color| {
        let y = y_of(val).clamp(plot.y, plot.bottom());
        let mut p = PathData::new();
        p.segs.push(PathSeg::MoveTo(plot.x, y));
        p.segs.push(PathSeg::LineTo(plot.right(), y));
        g.push(PathNode::new(p).stroke(Stroke::new(color, 1.25).with_dash(vec![4.0, 3.0])));
        g.push(text_node(
            plot.right() - 2.0,
            y - 3.0,
            format!("{label}: {val:.1}"),
            &label_style,
            TextAnchor::End,
            None,
        ));
        any = true;
    };

    if obj_enabled(visual, "yAxisConstantLine")
        && let Some(v) = obj_number(visual, "yAxisConstantLine", "value")
    {
        draw_ref_line(v, "Const", Color::rgb(0xD8, 0x3B, 0x01));
    }
    if obj_enabled(visual, "averageLine") {
        let avg = nums.iter().map(|&(_, v)| v).sum::<f64>() / nums.len() as f64;
        draw_ref_line(avg, "Avg", Color::rgb(0x00, 0x78, 0xD4));
    }
    if obj_enabled(visual, "minLine") {
        let mn = nums.iter().map(|&(_, v)| v).fold(f64::INFINITY, f64::min);
        draw_ref_line(mn, "Min", Color::rgb(0x10, 0x7C, 0x10));
    }
    if obj_enabled(visual, "maxLine") {
        let mx = nums
            .iter()
            .map(|&(_, v)| v)
            .fold(f64::NEG_INFINITY, f64::max);
        draw_ref_line(mx, "Max", Color::rgb(0xA8, 0x00, 0x00));
    }
    if obj_enabled(visual, "medianLine") {
        let mut sorted: Vec<f64> = nums.iter().map(|&(_, v)| v).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let med = sorted[sorted.len() / 2];
        draw_ref_line(med, "Med", Color::rgb(0x87, 0x64, 0xB8));
    }
    if obj_enabled(visual, "percentileLine") {
        let pct = obj_number(visual, "percentileLine", "percentile")
            .unwrap_or(90.0)
            .clamp(0.0, 100.0);
        let mut sorted: Vec<f64> = nums.iter().map(|&(_, v)| v).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let idx = ((pct / 100.0) * (sorted.len().saturating_sub(1) as f64)).round() as usize;
        draw_ref_line(
            sorted[idx],
            &format!("P{pct:.0}"),
            Color::rgb(0x00, 0x82, 0x72),
        );
    }

    if obj_enabled(visual, "trendLine") && nums.len() >= 2 {
        let n = nums.len() as f64;
        let sum_x: f64 = nums.iter().map(|&(i, _)| i as f64).sum();
        let sum_y: f64 = nums.iter().map(|&(_, y)| y).sum();
        let sum_xy: f64 = nums.iter().map(|&(i, y)| i as f64 * y).sum();
        let sum_xx: f64 = nums.iter().map(|&(i, _)| (i as f64) * (i as f64)).sum();
        let denom = (n * sum_xx - sum_x * sum_x).abs().max(1e-9);
        let slope = (n * sum_xy - sum_x * sum_y) / denom;
        let intercept = (sum_y - slope * sum_x) / n;
        let y0 = y_of(intercept).clamp(plot.y, plot.bottom());
        let y1 = y_of(slope * (n_cats.saturating_sub(1) as f64) + intercept)
            .clamp(plot.y, plot.bottom());
        let mut p = PathData::new();
        p.segs.push(PathSeg::MoveTo(plot.x, y0));
        p.segs.push(PathSeg::LineTo(plot.right(), y1));
        g.push(
            PathNode::new(p)
                .stroke(Stroke::new(Color::rgb(0x32, 0x31, 0x30), 1.5).with_dash(vec![5.0, 3.0])),
        );
        any = true;
    }

    if obj_enabled(visual, "errorBars") && nums.len() >= 2 {
        let mean = nums.iter().map(|&(_, v)| v).sum::<f64>() / nums.len() as f64;
        let std =
            (nums.iter().map(|&(_, v)| (v - mean).powi(2)).sum::<f64>() / nums.len() as f64).sqrt();
        let err = (std * 0.5).max(span * 0.04);
        let color = Color::rgb(0x60, 0x5E, 0x5C);
        for &(i, v) in &nums {
            let x = x_of(i);
            let yt = y_of(v + err).clamp(plot.y, plot.bottom());
            let yb = y_of(v - err).clamp(plot.y, plot.bottom());
            let mut p = PathData::new();
            p.segs.push(PathSeg::MoveTo(x, yt));
            p.segs.push(PathSeg::LineTo(x, yb));
            p.segs.push(PathSeg::MoveTo(x - 3.0, yt));
            p.segs.push(PathSeg::LineTo(x + 3.0, yt));
            p.segs.push(PathSeg::MoveTo(x - 3.0, yb));
            p.segs.push(PathSeg::LineTo(x + 3.0, yb));
            g.push(PathNode::new(p).stroke(Stroke::new(color, 1.0)));
        }
        any = true;
    }

    if obj_enabled(visual, "forecast") && nums.len() >= 3 {
        let alpha = 0.4;
        let beta = 0.2;
        let mut level = nums[0].1;
        let mut trend = nums[1].1 - nums[0].1;
        for &(_, y) in &nums[1..] {
            let prev_level = level;
            level = alpha * y + (1.0 - alpha) * (level + trend);
            trend = beta * (level - prev_level) + (1.0 - beta) * trend;
        }
        let horizon = obj_number(visual, "forecast", "forecastLength")
            .unwrap_or(3.0)
            .clamp(1.0, 12.0) as usize;
        let last_x = x_of(nums.last().map(|&(i, _)| i).unwrap_or(0));
        let last_y = y_of(level).clamp(plot.y, plot.bottom());
        let step_x = (plot.width * 0.22) / horizon as f64;
        let mut f_path = PathData::new();
        f_path.segs.push(PathSeg::MoveTo(last_x, last_y));
        for h in 1..=horizon {
            let fx = (last_x + h as f64 * step_x).min(plot.right());
            let fy = y_of(level + h as f64 * trend).clamp(plot.y, plot.bottom());
            f_path.segs.push(PathSeg::LineTo(fx, fy));
        }
        g.push(
            PathNode::new(f_path)
                .stroke(Stroke::new(Color::rgb(0x11, 0x8D, 0xFF), 1.5).with_dash(vec![3.0, 3.0])),
        );
        any = true;
    }

    if obj_enabled(visual, "anomalyDetection") && nums.len() >= 4 {
        let mean = nums.iter().map(|&(_, v)| v).sum::<f64>() / nums.len() as f64;
        let std = (nums.iter().map(|&(_, v)| (v - mean).powi(2)).sum::<f64>() / nums.len() as f64)
            .sqrt()
            .max(1e-9);
        for &(i, v) in &nums {
            if ((v - mean) / std).abs() >= 1.8 {
                let cx = x_of(i);
                let cy = y_of(v).clamp(plot.y, plot.bottom());
                g.push(
                    PathNode::new(PathData::pie_slice(cx, cy, 4.5, 0.0, 0.0, 360.0))
                        .fill(Paint::solid(Color::rgb(0xD1, 0x34, 0x38)))
                        .stroke(Stroke::new(Color::WHITE, 1.0)),
                );
            }
        }
        any = true;
    }

    if any { Some(g) } else { None }
}
