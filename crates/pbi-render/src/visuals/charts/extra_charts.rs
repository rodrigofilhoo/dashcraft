//! Additional chart types: `ribbonChart`, `ganttChart`, `heatMap`,
//! `hundredPercentStackedAreaChart`, `realTimeLineChart`.

use super::ChartCtx;
use crate::scene::{
    Color, Group, Insets, Paint, PathData, PathNode, PathSeg, Rect, RectNode, TextAnchor,
};
use crate::visuals::common::{ellipsize, text_node};

/// Renders a Ribbon Chart: ranked stacked bars per category connected by ribbons.
pub fn render_ribbon(cc: &ChartCtx<'_>) -> Group {
    let mut g = Group::new().with_class("pbi-ribbon-chart");
    let plot = cc.area.inset(Insets {
        left: 24.0,
        top: 18.0,
        right: 24.0,
        bottom: 18.0,
    });
    let n_cats = cc.data.categories.len();
    if plot.width <= 8.0 || plot.height <= 8.0 || n_cats == 0 || cc.data.series.is_empty() {
        return g;
    }
    let mut cat_totals = vec![0.0_f64; n_cats];
    for s in &cc.data.series {
        for (c, v) in s.values.iter().enumerate() {
            if let Some(val) = v {
                cat_totals[c] += val.max(0.0);
            }
        }
    }
    let max_total = cat_totals.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
    let step_x = plot.width / n_cats as f64;
    let bar_w = (step_x * 0.42).max(6.0);

    let mut stacks: Vec<Vec<(usize, f64, f64)>> = vec![Vec::new(); n_cats];
    for (c, stack) in stacks.iter_mut().enumerate() {
        let mut items: Vec<(usize, f64)> = cc
            .data
            .series
            .iter()
            .enumerate()
            .map(|(si, s)| (si, s.values.get(c).and_then(|v| *v).unwrap_or(0.0).max(0.0)))
            .collect();
        items.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut cursor = plot.bottom();
        for (si, val) in items {
            let h = (val / max_total) * plot.height;
            let top = cursor - h;
            stack.push((si, top, cursor));
            cursor = top;
        }
    }

    for c in 0..n_cats.saturating_sub(1) {
        let x0 = plot.x + c as f64 * step_x + (step_x - bar_w) * 0.5 + bar_w;
        let x1 = plot.x + (c + 1) as f64 * step_x + (step_x - bar_w) * 0.5;
        for &(si, top0, bot0) in &stacks[c] {
            let Some(&(_, top1, bot1)) = stacks[c + 1].iter().find(|&&(s, _, _)| s == si) else {
                continue;
            };
            let c = cc.visual.theme.data_color(si);
            let mut p = PathData::new();
            p.segs.push(PathSeg::MoveTo(x0, top0));
            p.segs.push(PathSeg::LineTo(x1, top1));
            p.segs.push(PathSeg::LineTo(x1, bot1));
            p.segs.push(PathSeg::LineTo(x0, bot0));
            p.segs.push(PathSeg::Close);
            g.push(PathNode::new(p).fill(Paint::new(c, 0.35)));
        }
    }

    let label_style = cc.visual.theme.text_class("label").with_size_pt(8.0);
    for (c, stack) in stacks.iter().enumerate() {
        let bx = plot.x + c as f64 * step_x + (step_x - bar_w) * 0.5;
        for &(si, top, bot) in stack {
            let color = cc.visual.theme.data_color(si);
            g.push(
                RectNode::new(Rect::new(bx, top, bar_w, (bot - top).max(0.5)))
                    .fill(Paint::solid(color)),
            );
        }
        let lbl = ellipsize(
            cc.visual.fonts,
            &cc.data.categories[c],
            &label_style,
            step_x - 2.0,
        );
        g.push(text_node(
            bx + bar_w * 0.5,
            plot.bottom() + 12.0,
            &lbl,
            &label_style,
            TextAnchor::Middle,
            None,
        ));
    }
    g
}

/// Renders a Gantt Chart: horizontal timeline bars per category.
pub fn render_gantt(cc: &ChartCtx<'_>) -> Group {
    let mut g = Group::new().with_class("pbi-gantt-chart");
    let n_cats = cc.data.categories.len();
    if n_cats == 0 || cc.area.width < 24.0 || cc.area.height < 20.0 {
        return g;
    }
    let label_w = (cc.area.width * 0.28).clamp(50.0, 140.0);
    let plot = Rect::new(
        cc.area.x + label_w,
        cc.area.y + 8.0,
        (cc.area.width - label_w - 8.0).max(10.0),
        (cc.area.height - 16.0).max(10.0),
    );
    let row_h = (plot.height / n_cats as f64).clamp(14.0, 28.0);
    let label_style = cc.visual.theme.text_class("label").with_size_pt(8.5);
    let grid_color = cc
        .visual
        .theme
        .named_color("backgroundNeutral")
        .unwrap_or(Color::rgb(0xE1, 0xDF, 0xDD));

    let vals: Vec<f64> = (0..n_cats)
        .map(|i| {
            cc.data
                .series
                .first()
                .and_then(|s| s.values.get(i))
                .and_then(|v| *v)
                .unwrap_or(1.0)
                .max(0.0)
        })
        .collect();
    let max_v = vals.iter().copied().fold(0.0_f64, f64::max).max(1.0);

    for (i, cat) in cc.data.categories.iter().enumerate() {
        let y = plot.y + i as f64 * row_h;
        if y + row_h > plot.bottom() + 2.0 {
            break;
        }
        let lbl = ellipsize(cc.visual.fonts, cat, &label_style, label_w - 8.0);
        g.push(text_node(
            cc.area.x + 4.0,
            y + row_h * 0.65,
            &lbl,
            &label_style,
            TextAnchor::Start,
            None,
        ));
        g.push(
            RectNode::new(Rect::new(plot.x, y + row_h - 0.5, plot.width, 0.5))
                .fill(Paint::solid(grid_color)),
        );
        let offset_frac = (i as f64 / (n_cats.max(2) as f64)) * 0.35;
        let dur_frac = (vals[i] / max_v).clamp(0.08, 1.0 - offset_frac);
        let bx = plot.x + offset_frac * plot.width;
        let bw = (dur_frac * plot.width).max(6.0);
        let color = cc.visual.theme.data_color(i);
        g.push(
            RectNode::new(Rect::new(bx, y + 3.0, bw, (row_h - 6.0).max(4.0)))
                .fill(Paint::solid(color)),
        );
    }
    g
}

/// Renders a Heat Map: 2D matrix of color-scaled cells across categories and series.
pub fn render_heatmap(cc: &ChartCtx<'_>) -> Group {
    let mut g = Group::new().with_class("pbi-heatmap");
    let n_rows = cc.data.categories.len();
    let n_cols = cc.data.series.len();
    if n_rows == 0 || n_cols == 0 || cc.area.width < 24.0 || cc.area.height < 24.0 {
        return g;
    }
    let label_w = (cc.area.width * 0.25).clamp(40.0, 120.0);
    let header_h = 20.0;
    let plot = Rect::new(
        cc.area.x + label_w,
        cc.area.y + header_h,
        (cc.area.width - label_w - 6.0).max(10.0),
        (cc.area.height - header_h - 6.0).max(10.0),
    );
    let cell_w = plot.width / n_cols as f64;
    let cell_h = (plot.height / n_rows as f64).min(30.0);

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for s in &cc.data.series {
        for v in s.values.iter().flatten() {
            min_v = min_v.min(*v);
            max_v = max_v.max(*v);
        }
    }
    let span = (max_v - min_v).max(1e-9);
    let low = Color::rgb(0xEF, 0xF6, 0xFC);
    let high = cc
        .visual
        .theme
        .named_color("tableAccent")
        .unwrap_or(Color::rgb(0x11, 0x8D, 0xFF));
    let label_style = cc.visual.theme.text_class("label").with_size_pt(8.0);

    for (ci, s) in cc.data.series.iter().enumerate() {
        let lbl = ellipsize(cc.visual.fonts, &s.name, &label_style, cell_w - 4.0);
        g.push(text_node(
            plot.x + (ci as f64 + 0.5) * cell_w,
            cc.area.y + 14.0,
            &lbl,
            &label_style,
            TextAnchor::Middle,
            None,
        ));
    }

    for (ri, cat) in cc.data.categories.iter().enumerate() {
        let y = plot.y + ri as f64 * cell_h;
        if y + cell_h > plot.bottom() + 2.0 {
            break;
        }
        let lbl = ellipsize(cc.visual.fonts, cat, &label_style, label_w - 6.0);
        g.push(text_node(
            cc.area.x + 4.0,
            y + cell_h * 0.65,
            &lbl,
            &label_style,
            TextAnchor::Start,
            None,
        ));
        for (ci, s) in cc.data.series.iter().enumerate() {
            let val = s.values.get(ri).and_then(|v| *v).unwrap_or(min_v);
            let t = ((val - min_v) / span).clamp(0.0, 1.0);
            let fill = Color::rgb(
                (low.r as f64 + t * (high.r as f64 - low.r as f64)) as u8,
                (low.g as f64 + t * (high.g as f64 - low.g as f64)) as u8,
                (low.b as f64 + t * (high.b as f64 - low.b as f64)) as u8,
            );
            let x = plot.x + ci as f64 * cell_w;
            g.push(
                RectNode::new(Rect::new(
                    x + 1.0,
                    y + 1.0,
                    (cell_w - 2.0).max(2.0),
                    (cell_h - 2.0).max(2.0),
                ))
                .fill(Paint::solid(fill)),
            );
        }
    }
    g
}

/// Renders 100% Stacked Area Chart.
pub fn render_percent_area(cc: &ChartCtx<'_>) -> Group {
    let mut g = Group::new().with_class("pbi-percent-area-chart");
    let plot = cc.area.inset(Insets {
        left: 24.0,
        top: 16.0,
        right: 24.0,
        bottom: 16.0,
    });
    let n_cats = cc.data.categories.len();
    if n_cats < 2 || cc.data.series.is_empty() || plot.width <= 8.0 || plot.height <= 8.0 {
        return g;
    }
    let mut totals = vec![0.0_f64; n_cats];
    for s in &cc.data.series {
        for (c, v) in s.values.iter().enumerate() {
            totals[c] += v.unwrap_or(0.0).max(0.0);
        }
    }

    let mut cumulative = vec![0.0_f64; n_cats];
    for (si, _) in cc.data.series.iter().enumerate() {
        let color = cc.visual.theme.data_color(si);
        let prev = cumulative.clone();
        for c in 0..n_cats {
            let v = cc.data.series[si]
                .values
                .get(c)
                .and_then(|x| *x)
                .unwrap_or(0.0)
                .max(0.0);
            let frac = if totals[c] > 0.0 { v / totals[c] } else { 0.0 };
            cumulative[c] = (cumulative[c] + frac).min(1.0);
        }
        let mut p = PathData::new();
        for (c, &cum) in cumulative.iter().enumerate() {
            let x = plot.x + (c as f64 / (n_cats - 1) as f64) * plot.width;
            let y = plot.y + plot.height * (1.0 - cum);
            if c == 0 {
                p.segs.push(PathSeg::MoveTo(x, y));
            } else {
                p.segs.push(PathSeg::LineTo(x, y));
            }
        }
        for (c, &pv) in prev.iter().enumerate().rev() {
            let x = plot.x + (c as f64 / (n_cats - 1) as f64) * plot.width;
            let y = plot.y + plot.height * (1.0 - pv);
            p.segs.push(PathSeg::LineTo(x, y));
        }
        p.segs.push(PathSeg::Close);
        g.push(PathNode::new(p).fill(Paint::new(color, 0.75)));
    }
    g
}
