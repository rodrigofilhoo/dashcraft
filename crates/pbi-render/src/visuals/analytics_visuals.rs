//! Analytical, AI-local, and KPI-specialized visuals:
//! - `decompositionTreeVisual`
//! - `keyDriversVisual`
//! - `aiNarratives`
//! - `qnaVisual`
//! - `scorecard`
//! - `animatedNumber`

use pbi_engine::Value;

use super::VisualCtx;
use super::common::{ellipsize, text_node};
use crate::dataview::{DataView, DataViewKind};
use crate::scene::{
    Color, Group, Paint, PathData, PathNode, PathSeg, Rect, RectNode, Stroke, TextAnchor,
};

fn to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(n) => Some(*n as f64),
        Value::Double(n) if n.is_finite() => Some(*n),
        Value::Decimal(d) => Some(*d as f64 / 10_000.0),
        _ => None,
    }
}

/// Dispatches analytical / AI-local / scorecard / animatedNumber visuals.
pub fn render(ctx: &VisualCtx<'_>) -> Option<Group> {
    let area = ctx.frame.content;
    if area.is_empty() || area.width < 8.0 || area.height < 8.0 {
        return None;
    }
    let dv = ctx.data.and_then(|r| r.as_ref().ok());
    match ctx.visual.visual_type.as_str() {
        "decompositionTreeVisual" => Some(render_decomp_tree(ctx, area, dv)),
        "keyDriversVisual" => Some(render_key_drivers(ctx, area, dv)),
        "aiNarratives" => Some(render_ai_narrative(ctx, area, dv)),
        "qnaVisual" => Some(render_qna(ctx, area, dv)),
        "scorecard" => Some(render_scorecard(ctx, area, dv)),
        "animatedNumber" => Some(render_animated_number(ctx, area, dv)),
        _ => None,
    }
}

fn extract_pairs(dv: Option<&DataView>) -> (String, Vec<(String, f64, String)>) {
    let Some(dv) = dv else {
        return ("Metric".to_owned(), Vec::new());
    };
    if let Some(cat) = &dv.categorical {
        let measure_name = cat
            .values
            .first()
            .and_then(|v| dv.metadata.get(v.meta_idx))
            .map(|m| m.display_name.clone())
            .unwrap_or_else(|| "Value".to_owned());
        let mut out = Vec::new();
        let n = cat.len();
        for i in 0..n {
            let label = cat
                .categories
                .first()
                .and_then(|c| c.values.get(i))
                .map(|cv| {
                    if cv.formatted.is_empty() {
                        "(Blank)".to_owned()
                    } else {
                        cv.formatted.clone()
                    }
                })
                .unwrap_or_else(|| format!("Item {}", i + 1));
            let cell = cat.values.first().and_then(|v| v.values.get(i));
            let val = cell.and_then(|c| to_f64(&c.raw)).unwrap_or(0.0);
            let txt = cell
                .map(|c| c.formatted.clone())
                .unwrap_or_else(|| format!("{val:.2}"));
            out.push((label, val, txt));
        }
        return (measure_name, out);
    }
    if let Some(single) = &dv.single {
        let name = dv
            .metadata
            .first()
            .map(|m| m.display_name.clone())
            .unwrap_or_else(|| "Value".to_owned());
        let val = to_f64(&single.raw).unwrap_or(0.0);
        return (name.clone(), vec![(name, val, single.formatted.clone())]);
    }
    ("Metric".to_owned(), Vec::new())
}

fn render_decomp_tree(ctx: &VisualCtx<'_>, area: Rect, dv: Option<&DataView>) -> Group {
    let mut g = Group::new().with_class("pbi-decomp-tree");
    let (measure_name, mut pairs) = extract_pairs(dv);
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total: f64 = pairs.iter().map(|p| p.1).sum();

    let accent = ctx.theme.data_color(0);
    let bg_card = Color::rgb(0xF8, 0xF8, 0xF8);
    let border = Color::rgb(0xE1, 0xDF, 0xDD);
    let title_style = ctx.theme.text_class("semiboldLabel").with_size_pt(9.5);
    let sub_style = ctx.theme.text_class("label").with_size_pt(8.5);

    let root_w = (area.width * 0.34).clamp(70.0, 150.0);
    let root_h = 44.0_f64.min(area.height - 8.0);
    let root_y = area.y + (area.height - root_h) * 0.5;
    let root_rect = Rect::new(area.x + 6.0, root_y, root_w, root_h);

    g.push(
        RectNode::new(root_rect)
            .fill(Paint::solid(bg_card))
            .stroke(Stroke::new(accent, 1.5)),
    );
    let r_lbl = ellipsize(ctx.fonts, &measure_name, &title_style, root_w - 10.0);
    g.push(text_node(
        root_rect.x + 6.0,
        root_rect.y + 16.0,
        &r_lbl,
        &title_style,
        TextAnchor::Start,
        None,
    ));
    g.push(text_node(
        root_rect.x + 6.0,
        root_rect.y + 32.0,
        format!("{total:.1}"),
        &sub_style,
        TextAnchor::Start,
        None,
    ));

    let branch_x = root_rect.right() + 26.0;
    let branch_w = (area.right() - branch_x - 8.0).max(40.0);
    let max_branches = pairs.len().min(6);
    if max_branches == 0 {
        return g;
    }
    let slot_h = (area.height / max_branches as f64).clamp(22.0, 38.0);
    let max_val = pairs.first().map(|p| p.1.abs()).unwrap_or(1.0).max(1e-9);

    for (idx, (lbl, val, txt)) in pairs.into_iter().take(max_branches).enumerate() {
        let by = area.y + idx as f64 * slot_h + 2.0;
        let bh = (slot_h - 6.0).max(16.0);
        let mid_y = by + bh * 0.5;

        let mut conn = PathData::new();
        conn.segs.push(PathSeg::MoveTo(
            root_rect.right(),
            root_rect.y + root_rect.height * 0.5,
        ));
        conn.segs
            .push(PathSeg::LineTo(root_rect.right() + 12.0, mid_y));
        conn.segs.push(PathSeg::LineTo(branch_x, mid_y));
        g.push(PathNode::new(conn).stroke(Stroke::new(border, 1.2)));

        let br = Rect::new(branch_x, by, branch_w, bh);
        g.push(
            RectNode::new(br)
                .fill(Paint::solid(Color::WHITE))
                .stroke(Stroke::new(border, 1.0)),
        );
        let bar_w = ((val.abs() / max_val) * (branch_w - 4.0)).max(2.0);
        g.push(
            RectNode::new(Rect::new(branch_x + 2.0, br.bottom() - 4.0, bar_w, 3.0))
                .fill(Paint::solid(accent)),
        );
        let text_lbl = ellipsize(
            ctx.fonts,
            &format!("{lbl}: {txt}"),
            &sub_style,
            branch_w - 10.0,
        );
        g.push(text_node(
            branch_x + 6.0,
            by + bh * 0.52,
            &text_lbl,
            &sub_style,
            TextAnchor::Start,
            None,
        ));
    }
    g
}

fn render_key_drivers(ctx: &VisualCtx<'_>, area: Rect, dv: Option<&DataView>) -> Group {
    let mut g = Group::new().with_class("pbi-key-influencers");
    let (measure_name, mut pairs) = extract_pairs(dv);
    let title_style = ctx.theme.text_class("semiboldLabel").with_size_pt(9.5);
    let sub_style = ctx.theme.text_class("label").with_size_pt(8.5);
    let accent = ctx.theme.data_color(0);

    g.push(text_node(
        area.x + 8.0,
        area.y + 16.0,
        ellipsize(
            ctx.fonts,
            &format!("What influences {measure_name}"),
            &title_style,
            area.width - 16.0,
        ),
        &title_style,
        TextAnchor::Start,
        None,
    ));

    if pairs.is_empty() {
        g.push(text_node(
            area.x + 8.0,
            area.y + 36.0,
            "Add Analyze and Explain by fields.",
            &sub_style,
            TextAnchor::Start,
            None,
        ));
        return g;
    }

    let mean = pairs.iter().map(|p| p.1).sum::<f64>() / pairs.len().max(1) as f64;
    pairs.sort_by(|a, b| (b.1 - mean).abs().total_cmp(&(a.1 - mean).abs()));
    let max_delta = pairs
        .first()
        .map(|p| (p.1 - mean).abs())
        .unwrap_or(1.0)
        .max(1e-9);

    let row_h = 26.0;
    let bar_max_w = (area.width * 0.45).max(30.0);
    for (idx, (lbl, val, _)) in pairs.into_iter().take(6).enumerate() {
        let y = area.y + 28.0 + idx as f64 * row_h;
        if y + row_h > area.bottom() {
            break;
        }
        let ratio = (val - mean) / mean.abs().max(1.0);
        let factor = 1.0 + ratio;
        let impact_lbl = ellipsize(
            ctx.fonts,
            &format!("{lbl} ({factor:.2}x)"),
            &sub_style,
            area.width - bar_max_w - 20.0,
        );
        g.push(text_node(
            area.x + 8.0,
            y + 16.0,
            &impact_lbl,
            &sub_style,
            TextAnchor::Start,
            None,
        ));
        let bw = (((val - mean).abs() / max_delta) * bar_max_w).max(4.0);
        let bx = area.right() - bar_max_w - 8.0;
        g.push(RectNode::new(Rect::new(bx, y + 6.0, bw, 12.0)).fill(Paint::solid(accent)));
    }
    g
}

fn render_ai_narrative(ctx: &VisualCtx<'_>, area: Rect, dv: Option<&DataView>) -> Group {
    let mut g = Group::new().with_class("pbi-smart-narrative");
    let (measure_name, mut pairs) = extract_pairs(dv);
    let title_style = ctx.theme.text_class("semiboldLabel").with_size_pt(9.5);
    let body_style = ctx.theme.text_class("label").with_size_pt(9.0);

    let mut lines = vec![format!("Smart narrative — {measure_name}")];
    if pairs.is_empty() {
        lines.push("Add fields to generate an automatic summary.".to_owned());
    } else {
        let total: f64 = pairs.iter().map(|p| p.1).sum();
        let avg = total / pairs.len() as f64;
        pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
        if let Some(top) = pairs.first() {
            let share = if total.abs() > 1e-9 {
                (top.1 / total) * 100.0
            } else {
                0.0
            };
            lines.push(format!(
                "• {} accounts for the highest share ({}, {:.1}% of total).",
                top.0, top.2, share
            ));
        }
        if let Some(bot) = pairs.last()
            && pairs.len() > 1
        {
            lines.push(format!("• {} has the lowest value ({}).", bot.0, bot.2));
        }
        lines.push(format!(
            "• Across {} items, total is {:.1} and average is {:.1}.",
            pairs.len(),
            total,
            avg
        ));
    }

    for (idx, line) in lines.into_iter().enumerate() {
        let y = area.y + 18.0 + idx as f64 * 18.0;
        if y > area.bottom() - 4.0 {
            break;
        }
        let st = if idx == 0 { &title_style } else { &body_style };
        let clipped = ellipsize(ctx.fonts, &line, st, area.width - 16.0);
        g.push(text_node(
            area.x + 8.0,
            y,
            &clipped,
            st,
            TextAnchor::Start,
            None,
        ));
    }
    g
}

fn render_qna(ctx: &VisualCtx<'_>, area: Rect, dv: Option<&DataView>) -> Group {
    let mut g = Group::new().with_class("pbi-qna");
    let border = Color::rgb(0xC8, 0xC6, 0xC4);
    let search_rect = Rect::new(
        area.x + 8.0,
        area.y + 8.0,
        (area.width - 16.0).max(20.0),
        28.0,
    );
    g.push(
        RectNode::new(search_rect)
            .fill(Paint::solid(Color::WHITE))
            .stroke(Stroke::new(border, 1.0)),
    );
    let prompt_style = ctx.theme.text_class("label").with_size_pt(9.0);
    g.push(text_node(
        search_rect.x + 10.0,
        search_rect.y + 18.0,
        "Ask a question about your data",
        &prompt_style,
        TextAnchor::Start,
        None,
    ));

    let (measure_name, pairs) = extract_pairs(dv);
    if let Some((lbl, _, txt)) = pairs.first() {
        let val_style = ctx.theme.text_class("title").with_size_pt(14.0);
        g.push(text_node(
            area.x + 10.0,
            area.y + 62.0,
            ellipsize(
                ctx.fonts,
                &format!("{measure_name} ({lbl}): {txt}"),
                &val_style,
                area.width - 20.0,
            ),
            &val_style,
            TextAnchor::Start,
            None,
        ));
    }
    g
}

fn render_scorecard(ctx: &VisualCtx<'_>, area: Rect, dv: Option<&DataView>) -> Group {
    let mut g = Group::new().with_class("pbi-scorecard");
    let (name, pairs) = extract_pairs(dv);
    let accent = ctx.theme.data_color(0);
    let title_style = ctx.theme.text_class("semiboldLabel").with_size_pt(10.0);
    let val_style = ctx.theme.text_class("title").with_size_pt(16.0);
    let sub_style = ctx.theme.text_class("label").with_size_pt(8.5);

    g.push(text_node(
        area.x + 8.0,
        area.y + 18.0,
        ellipsize(ctx.fonts, &name, &title_style, area.width - 16.0),
        &title_style,
        TextAnchor::Start,
        None,
    ));
    let val_text = pairs.first().map(|p| p.2.as_str()).unwrap_or("—");
    g.push(text_node(
        area.x + 8.0,
        area.y + 44.0,
        val_text,
        &val_style,
        TextAnchor::Start,
        None,
    ));

    let bar_y = area.y + 56.0;
    if bar_y + 8.0 < area.bottom() {
        let bw = (area.width - 16.0).max(10.0);
        g.push(
            RectNode::new(Rect::new(area.x + 8.0, bar_y, bw, 6.0))
                .fill(Paint::solid(Color::rgb(0xED, 0xEB, 0xE9))),
        );
        g.push(
            RectNode::new(Rect::new(area.x + 8.0, bar_y, bw * 0.72, 6.0))
                .fill(Paint::solid(accent)),
        );
        g.push(text_node(
            area.x + 8.0,
            bar_y + 20.0,
            "On track",
            &sub_style,
            TextAnchor::Start,
            None,
        ));
    }
    g
}

fn render_animated_number(ctx: &VisualCtx<'_>, area: Rect, dv: Option<&DataView>) -> Group {
    let mut g = Group::new().with_class("pbi-animated-number");
    let (name, pairs) = extract_pairs(dv);
    let val_text = match dv.map(|d| d.kind) {
        Some(DataViewKind::Single) | Some(DataViewKind::Categorical) => {
            pairs.first().map(|p| p.2.as_str()).unwrap_or("—")
        }
        _ => "—",
    };
    let val_style = ctx.theme.text_class("callout").with_size_pt(22.0);
    let lbl_style = ctx.theme.text_class("label").with_size_pt(9.5);
    let cx = area.x + area.width * 0.5;
    let cy = area.y + area.height * 0.5;
    g.push(text_node(
        cx,
        cy + 4.0,
        val_text,
        &val_style,
        TextAnchor::Middle,
        None,
    ));
    g.push(text_node(
        cx,
        cy + 22.0,
        ellipsize(ctx.fonts, &name, &lbl_style, area.width - 12.0),
        &lbl_style,
        TextAnchor::Middle,
        None,
    ));
    g
}
