//! Offline map visuals (`map`, `filledMap`, `shapeMap`, `azureMap`).
//!
//! Renders simplified embedded world continent outlines and deterministically
//! geocodes common countries, US states, and major cities via an equirectangular
//! projection — 100% offline with zero network calls.

use pbi_engine::Value;

use super::VisualCtx;
use super::common::{ellipsize, text_node};
use crate::scene::{
    Color, Group, Insets, Paint, PathData, PathNode, PathSeg, Rect, RectNode, Stroke, TextAnchor,
};

fn to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(n) => Some(*n as f64),
        Value::Double(n) if n.is_finite() => Some(*n),
        Value::Decimal(d) => Some(*d as f64 / 10_000.0),
        _ => None,
    }
}

/// Simplified offline continent polygons in `(lon, lat)` degrees.
const CONTINENTS: &[&[(f64, f64)]] = &[
    &[
        (-168.0, 66.0),
        (-140.0, 70.0),
        (-82.0, 70.0),
        (-55.0, 52.0),
        (-75.0, 35.0),
        (-81.0, 25.0),
        (-97.0, 26.0),
        (-84.0, 10.0),
        (-105.0, 20.0),
        (-125.0, 48.0),
    ],
    &[
        (-80.0, 10.0),
        (-62.0, 10.0),
        (-35.0, -6.0),
        (-40.0, -22.0),
        (-58.0, -38.0),
        (-68.0, -54.0),
        (-75.0, -45.0),
        (-71.0, -18.0),
        (-81.0, -4.0),
    ],
    &[
        (-10.0, 36.0),
        (-9.0, 43.0),
        (2.0, 51.0),
        (10.0, 58.0),
        (28.0, 70.0),
        (42.0, 66.0),
        (40.0, 45.0),
        (28.0, 41.0),
        (15.0, 38.0),
        (3.0, 42.0),
    ],
    &[
        (-17.0, 15.0),
        (-5.0, 35.0),
        (32.0, 31.0),
        (43.0, 12.0),
        (51.0, 11.0),
        (40.0, -10.0),
        (28.0, -33.0),
        (18.0, -34.0),
        (12.0, -15.0),
        (9.0, 4.0),
        (-8.0, 5.0),
    ],
    &[
        (35.0, 42.0),
        (60.0, 68.0),
        (135.0, 70.0),
        (170.0, 65.0),
        (142.0, 45.0),
        (122.0, 30.0),
        (108.0, 12.0),
        (98.0, 16.0),
        (80.0, 8.0),
        (68.0, 23.0),
        (55.0, 25.0),
        (36.0, 30.0),
    ],
    &[
        (114.0, -22.0),
        (130.0, -12.0),
        (142.0, -11.0),
        (153.0, -27.0),
        (148.0, -38.0),
        (135.0, -35.0),
        (115.0, -34.0),
    ],
];

/// Deterministic offline lookup for common countries, regions, states, and cities `(lon, lat)`.
fn geocode_offline(name: &str) -> Option<(f64, f64)> {
    let key = name.trim().to_ascii_lowercase();
    Some(match key.as_str() {
        "united states" | "usa" | "us" | "u.s." => (-98.5, 39.8),
        "canada" | "ca" => (-106.3, 56.1),
        "mexico" | "mx" => (-102.5, 23.6),
        "brazil" | "brasil" | "br" => (-51.9, -14.2),
        "argentina" | "ar" => (-63.6, -38.4),
        "chile" | "cl" => (-71.5, -35.6),
        "colombia" | "co" => (-74.3, 4.5),
        "united kingdom" | "uk" | "gb" | "great britain" | "england" => (-2.5, 54.0),
        "france" | "fr" => (2.2, 46.2),
        "germany" | "de" => (10.4, 51.1),
        "spain" | "es" => (-3.7, 40.4),
        "italy" | "it" => (12.5, 41.8),
        "portugal" | "pt" => (-8.2, 39.4),
        "netherlands" | "nl" => (5.3, 52.1),
        "sweden" | "se" => (18.6, 60.1),
        "norway" | "no" => (8.4, 60.5),
        "poland" | "pl" => (19.1, 51.9),
        "india" | "in" => (78.9, 20.6),
        "china" | "cn" => (104.2, 35.8),
        "japan" | "jp" => (138.2, 36.2),
        "south korea" | "kr" => (127.7, 35.9),
        "australia" | "au" => (133.7, -25.2),
        "new zealand" | "nz" => (174.8, -40.9),
        "south africa" | "za" => (22.9, -30.5),
        "nigeria" | "ng" => (8.6, 9.1),
        "egypt" | "eg" => (30.8, 26.8),
        "california" | "ca_us" | "los angeles" | "san francisco" => (-119.4, 36.7),
        "new york" | "ny" => (-74.0, 40.7),
        "texas" | "tx" => (-99.9, 31.9),
        "florida" | "fl" => (-81.5, 27.6),
        "washington" | "wa" | "seattle" => (-120.7, 47.7),
        "london" => (-0.1, 51.5),
        "paris" => (2.3, 48.8),
        "tokyo" => (139.7, 35.7),
        "sydney" => (151.2, -33.8),
        "sao paulo" | "são paulo" => (-46.6, -23.5),
        "north america" => (-100.0, 45.0),
        "south america" => (-60.0, -15.0),
        "europe" => (15.0, 50.0),
        "asia" => (95.0, 35.0),
        "africa" => (20.0, 5.0),
        "oceania" => (140.0, -25.0),
        _ => return None,
    })
}

fn project(lon: f64, lat: f64, area: Rect) -> (f64, f64) {
    let x = area.x + ((lon + 180.0) / 360.0) * area.width;
    let y = area.y + ((90.0 - lat) / 180.0) * area.height;
    (x, y)
}

/// Renders an offline map visual (`map`, `filledMap`, `shapeMap`, `azureMap`).
pub fn render(ctx: &VisualCtx<'_>) -> Option<Group> {
    let area = ctx.frame.content;
    if area.is_empty() || area.width < 12.0 || area.height < 12.0 {
        return None;
    }

    let mut g = Group::new().with_class("pbi-map");
    let ocean = Color::rgb(0xEA, 0xF2, 0xF8);
    let land = Color::rgb(0xDC, 0xE2, 0xE6);
    let land_stroke = Color::rgb(0xB3, 0xBC, 0xC4);
    g.push(RectNode::new(area).fill(Paint::solid(ocean)));

    let map_box = area.inset(Insets::uniform(6.0));
    for poly in CONTINENTS {
        let mut p = PathData::new();
        for (i, &(lon, lat)) in poly.iter().enumerate() {
            let (px, py) = project(lon, lat, map_box);
            if i == 0 {
                p.segs.push(PathSeg::MoveTo(px, py));
            } else {
                p.segs.push(PathSeg::LineTo(px, py));
            }
        }
        p.segs.push(PathSeg::Close);
        g.push(
            PathNode::new(p)
                .fill(Paint::solid(land))
                .stroke(Stroke::new(land_stroke, 0.75)),
        );
    }

    let accent = ctx.theme.data_color(0);

    if let Some(Ok(dv)) = ctx.data
        && let Some(cat) = &dv.categorical
    {
        let n = cat.len();
        let vals: Vec<f64> = (0..n)
            .map(|i| {
                cat.values
                    .first()
                    .and_then(|v| v.values.get(i))
                    .and_then(|c| to_f64(&c.raw))
                    .unwrap_or(1.0)
                    .abs()
            })
            .collect();
        let max_v = vals.iter().copied().fold(0.0_f64, f64::max).max(1.0);
        let filled = matches!(ctx.visual.visual_type.as_str(), "filledMap" | "shapeMap");

        for (i, &val) in vals.iter().enumerate() {
            let loc = cat
                .categories
                .first()
                .and_then(|c| c.values.get(i))
                .map(|cv| cv.formatted.as_str())
                .unwrap_or("");
            let Some((lon, lat)) = geocode_offline(loc) else {
                continue;
            };
            let (px, py) = project(lon, lat, map_box);
            let r = if filled {
                8.0 + (val / max_v) * 10.0
            } else {
                4.0 + (val / max_v) * 9.0
            };
            g.push(
                PathNode::new(PathData::pie_slice(px, py, r, 0.0, 0.0, 360.0))
                    .fill(Paint::new(accent, if filled { 0.45 } else { 0.75 }))
                    .stroke(Stroke::new(accent, 1.0)),
            );
        }
    }

    let badge_style = ctx.theme.text_class("label").with_size_pt(7.5);
    g.push(text_node(
        area.right() - 6.0,
        area.bottom() - 4.0,
        ellipsize(ctx.fonts, "Offline map", &badge_style, area.width - 12.0),
        &badge_style,
        TextAnchor::End,
        None,
    ));

    Some(g)
}
