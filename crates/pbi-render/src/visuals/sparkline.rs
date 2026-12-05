//! Sparkline cell renderer for `tableEx` and `pivotTable` cells.
//!
//! Encoded cell payload format:
//! `__sparkline__:<line|column>:<#RRGGBB>:<v1,v2,...>` (empty token = gap/null).

use crate::scene::{
    Color, Group, Insets, Paint, PathData, PathNode, PathSeg, Rect, RectNode, Stroke,
};

/// Prefix identifying a sparkline-encoded cell text.
pub const SPARKLINE_PREFIX: &str = "__sparkline__:";

/// Encodes a sparkline payload string for a table/matrix cell.
pub fn encode_payload(chart_type: &str, color_hex: &str, values: &[Option<f64>]) -> String {
    let kind = if chart_type.eq_ignore_ascii_case("column") {
        "column"
    } else {
        "line"
    };
    let color = if color_hex.starts_with('#') && (color_hex.len() == 7 || color_hex.len() == 4) {
        color_hex
    } else {
        "#118DFF"
    };
    let nums: Vec<String> = values
        .iter()
        .map(|v| match v {
            Some(n) if n.is_finite() => format!("{n:.4}"),
            _ => String::new(),
        })
        .collect();
    format!("{SPARKLINE_PREFIX}{kind}:{color}:{}", nums.join(","))
}

fn parse_hex_color(s: &str) -> Color {
    let hex = s.trim_start_matches('#');
    if hex.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        )
    {
        return Color::rgb(r, g, b);
    }
    Color::rgb(0x11, 0x8D, 0xFF)
}

/// Renders a sparkline cell inside `rect` if `text` is a sparkline payload.
pub fn render_cell(rect: Rect, text: &str) -> Option<Group> {
    let rest = text.strip_prefix(SPARKLINE_PREFIX)?;
    let mut parts = rest.splitn(3, ':');
    let kind = parts.next()?;
    let color_str = parts.next()?;
    let data_str = parts.next()?;
    let color = parse_hex_color(color_str);

    let values: Vec<Option<f64>> = if data_str.is_empty() {
        Vec::new()
    } else {
        data_str
            .split(',')
            .map(|tok| {
                let t = tok.trim();
                if t.is_empty() {
                    None
                } else {
                    t.parse::<f64>().ok().filter(|n| n.is_finite())
                }
            })
            .collect()
    };

    let area = rect.inset(Insets {
        left: 4.0,
        top: 3.0,
        right: 4.0,
        bottom: 3.0,
    });
    if area.width <= 4.0 || area.height <= 4.0 || values.is_empty() {
        return Some(Group::new().with_class("pbi-sparkline"));
    }

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for v in values.iter().flatten() {
        min_v = min_v.min(*v);
        max_v = max_v.max(*v);
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        return Some(Group::new().with_class("pbi-sparkline"));
    }
    let span = (max_v - min_v).max(1e-9);
    let mut g = Group::new().with_class("pbi-sparkline");

    if kind == "column" {
        let n = values.len().max(1);
        let slot = area.width / n as f64;
        let gap = (slot * 0.18).min(2.0);
        let bar_w = (slot - gap).max(1.0);
        let base_val = if min_v < 0.0 && max_v > 0.0 {
            0.0
        } else {
            min_v
        };
        let base_y = area.y + area.height - ((base_val - min_v) / span) * area.height;
        for (idx, v) in values.iter().enumerate() {
            let Some(val) = v else { continue };
            let y = area.y + area.height - ((*val - min_v) / span) * area.height;
            let top = y.min(base_y);
            let h = (y - base_y).abs().max(1.0);
            let x = area.x + idx as f64 * slot + gap * 0.5;
            g.push(RectNode::new(Rect::new(x, top, bar_w, h)).fill(Paint::solid(color)));
        }
    } else {
        let n = values.len();
        let mut path = PathData::new();
        let mut started = false;
        let mut last_pt: Option<(f64, f64)> = None;
        for (idx, v) in values.iter().enumerate() {
            let Some(val) = v else {
                started = false;
                continue;
            };
            let x = if n <= 1 {
                area.x + area.width * 0.5
            } else {
                area.x + (idx as f64 / (n - 1) as f64) * area.width
            };
            let y = area.y + area.height - ((*val - min_v) / span) * area.height;
            if !started {
                path.segs.push(PathSeg::MoveTo(x, y));
                started = true;
            } else {
                path.segs.push(PathSeg::LineTo(x, y));
            }
            last_pt = Some((x, y));
        }
        g.push(PathNode::new(path).stroke(Stroke::new(color, 1.5)));
        if let Some((lx, ly)) = last_pt {
            g.push(
                RectNode::new(Rect::new(lx - 1.5, ly - 1.5, 3.0, 3.0)).fill(Paint::solid(color)),
            );
        }
    }

    Some(g)
}
