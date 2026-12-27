//! Offline map visuals (`map`, `filledMap`, `shapeMap`, `azureMap`).
//!
//! Renders simplified embedded world continent outlines and deterministically
//! geocodes common countries, US states, and major cities via an equirectangular
//! projection — 100% offline with zero network calls.

use pbi_engine::Value;

use super::VisualCtx;
use super::common::{ellipsize, text_node};
use crate::dataview::{Categorical, CellValue, DataView};
use crate::scene::{
    Clip, Color, Group, HitId, Insets, Paint, PathData, PathNode, PathSeg, Rect, RectNode, Stroke,
    TextAnchor,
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
        "washington" | "washington dc" | "washington, dc" | "dc" => (-77.04, 38.91),
        "wa" => (-120.7, 47.7),
        "seattle" => (-122.33, 47.61),
        "portland" => (-122.68, 45.52),
        "boise" => (-116.20, 43.62),
        "denver" => (-104.99, 39.74),
        "minneapolis" => (-93.27, 44.98),
        "kansas city" => (-94.58, 39.10),
        "boston" => (-71.06, 42.36),
        "burlington" => (-73.21, 44.48),
        "philadelphia" => (-75.17, 39.95),
        "asheville" => (-82.55, 35.60),
        "austin" => (-97.74, 30.27),
        "atlanta" => (-84.39, 33.75),
        "salt lake city" => (-111.89, 40.76),
        "los angeles" => (-118.24, 34.05),
        "san francisco" => (-122.42, 37.77),
        "san diego" => (-117.16, 32.72),
        "san jose" => (-121.89, 37.34),
        "chicago" => (-87.63, 41.88),
        "miami" => (-80.19, 25.76),
        "dallas" => (-96.80, 32.78),
        "houston" => (-95.37, 29.76),
        "phoenix" => (-112.07, 33.45),
        "detroit" => (-83.05, 42.33),
        "charlotte" => (-80.84, 35.23),
        "nashville" => (-86.78, 36.16),
        "orlando" => (-81.38, 28.54),
        "las vegas" => (-115.14, 36.17),
        "california" | "ca_us" => (-119.4, 36.7),
        "new york" | "ny" => (-74.0, 40.7),
        "texas" | "tx" => (-99.9, 31.9),
        "florida" | "fl" => (-81.5, 27.6),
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

#[derive(Clone, Copy)]
struct GeoViewport {
    min_lon: f64,
    max_lon: f64,
    min_lat: f64,
    max_lat: f64,
}

impl GeoViewport {
    fn world() -> Self {
        Self {
            min_lon: -180.0,
            max_lon: 180.0,
            min_lat: -85.0,
            max_lat: 85.0,
        }
    }

    fn from_points(pts: &[(f64, f64)]) -> Self {
        if pts.is_empty() {
            return Self::world();
        }
        let mut min_lon = f64::INFINITY;
        let mut max_lon = f64::NEG_INFINITY;
        let mut min_lat = f64::INFINITY;
        let mut max_lat = f64::NEG_INFINITY;
        for &(lon, lat) in pts {
            min_lon = min_lon.min(lon);
            max_lon = max_lon.max(lon);
            min_lat = min_lat.min(lat);
            max_lat = max_lat.max(lat);
        }
        let lon_span = (max_lon - min_lon).max(18.0);
        let lat_span = (max_lat - min_lat).max(10.0);
        let lon_cx = (min_lon + max_lon) * 0.5;
        let lat_cy = (min_lat + max_lat) * 0.5;
        let half_lon = lon_span * 0.65;
        let half_lat = lat_span * 0.65;
        Self {
            min_lon: (lon_cx - half_lon).max(-180.0),
            max_lon: (lon_cx + half_lon).min(180.0),
            min_lat: (lat_cy - half_lat).max(-85.0),
            max_lat: (lat_cy + half_lat).min(85.0),
        }
    }

    fn project(&self, lon: f64, lat: f64, area: Rect) -> (f64, f64) {
        let lon_span = (self.max_lon - self.min_lon).max(1e-6);
        let lat_span = (self.max_lat - self.min_lat).max(1e-6);
        let x = area.x + ((lon - self.min_lon) / lon_span) * area.width;
        let y = area.y + ((self.max_lat - lat) / lat_span) * area.height;
        (x, y)
    }
}

fn has_role(dv: &DataView, meta_idx: usize, role: &str) -> bool {
    dv.metadata
        .get(meta_idx)
        .is_some_and(|m| m.roles.iter().any(|r| r.eq_ignore_ascii_case(role)))
}

fn find_cell_values<'a>(
    dv: &DataView,
    cat: &'a Categorical,
    roles: &[&str],
) -> Option<&'a [CellValue]> {
    for r in roles {
        if let Some(c) = cat.values.iter().find(|v| has_role(dv, v.meta_idx, r)) {
            return Some(&c.values);
        }
        if let Some(c) = cat.categories.iter().find(|c| has_role(dv, c.meta_idx, r)) {
            return Some(&c.values);
        }
    }
    None
}

struct MapPoint {
    row_idx: usize,
    lon: f64,
    lat: f64,
    val: f64,
}

/// Renders an offline map visual (`map`, `filledMap`, `shapeMap`, `azureMap`).
pub fn render(ctx: &VisualCtx<'_>) -> Option<Group> {
    let area = ctx.frame.content;
    if area.is_empty() || area.width < 12.0 || area.height < 12.0 {
        return None;
    }

    let mut g = Group::new()
        .with_class("pbi-map")
        .with_clip(Clip::rect(area));
    let ocean = Color::rgb(0xEA, 0xF2, 0xF8);
    let land = Color::rgb(0xDC, 0xE2, 0xE6);
    let land_stroke = Color::rgb(0xB3, 0xBC, 0xC4);
    g.push(RectNode::new(area).fill(Paint::solid(ocean)));

    let mut points: Vec<MapPoint> = Vec::new();
    let mut loc_field_name: Option<String> = None;

    if let Some(Ok(dv)) = ctx.data
        && let Some(cat) = &dv.categorical
    {
        let loc_col = cat
            .categories
            .iter()
            .find(|c| has_role(dv, c.meta_idx, "Category") || has_role(dv, c.meta_idx, "Location"))
            .or_else(|| cat.categories.first());
        if let Some(lc) = loc_col
            && let Some(meta) = dv.metadata.get(lc.meta_idx)
        {
            loc_field_name = Some(meta.display_name.clone());
        }

        let lat_vals = find_cell_values(dv, cat, &["Latitude", "Lat"]);
        let lon_vals = find_cell_values(dv, cat, &["Longitude", "Lon", "Long"]);
        let size_vals = find_cell_values(dv, cat, &["Size", "Values", "Y"])
            .or_else(|| cat.values.first().map(|v| v.values.as_slice()));

        let n = cat.len();
        for i in 0..n {
            let explicit_coord = lat_vals
                .and_then(|v| v.get(i))
                .and_then(|c| to_f64(&c.raw))
                .zip(lon_vals.and_then(|v| v.get(i)).and_then(|c| to_f64(&c.raw)))
                .filter(|&(lat, lon)| {
                    (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)
                });

            let coord = if let Some((lat, lon)) = explicit_coord {
                Some((lon, lat))
            } else {
                let loc = loc_col
                    .and_then(|c| c.values.get(i))
                    .map(|cv| cv.formatted.as_str())
                    .unwrap_or("");
                geocode_offline(loc)
            };

            let Some((lon, lat)) = coord else {
                continue;
            };
            let val = size_vals
                .and_then(|v| v.get(i))
                .and_then(|c| to_f64(&c.raw))
                .unwrap_or(1.0)
                .abs();
            points.push(MapPoint {
                row_idx: i,
                lon,
                lat,
                val,
            });
        }
    }

    let coords: Vec<(f64, f64)> = points.iter().map(|p| (p.lon, p.lat)).collect();
    let viewport = GeoViewport::from_points(&coords);

    let map_box = area.inset(Insets::uniform(6.0));
    for poly in CONTINENTS {
        let mut p = PathData::new();
        for (i, &(lon, lat)) in poly.iter().enumerate() {
            let (px, py) = viewport.project(lon, lat, map_box);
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
    let max_v = points
        .iter()
        .map(|p| p.val)
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let filled = matches!(ctx.visual.visual_type.as_str(), "filledMap" | "shapeMap");

    for pt in &points {
        let (px, py) = viewport.project(pt.lon, pt.lat, map_box);
        let r = if filled {
            8.0 + (pt.val / max_v) * 10.0
        } else {
            4.0 + (pt.val / max_v) * 9.0
        };
        let mut pt_group =
            Group::new().with_id(HitId::data_point(ctx.visual.name.clone(), 0, pt.row_idx));
        pt_group.push(
            PathNode::new(PathData::pie_slice(px, py, r, 0.0, 0.0, 360.0))
                .fill(Paint::new(accent, if filled { 0.45 } else { 0.75 }))
                .stroke(Stroke::new(accent, 1.0)),
        );
        g.push(pt_group);
    }

    let badge_style = ctx.theme.text_class("label").with_size_pt(7.5);
    if let Some(loc_name) = loc_field_name {
        g.push(text_node(
            area.x + 6.0,
            area.bottom() - 4.0,
            ellipsize(
                ctx.fonts,
                &loc_name,
                &badge_style,
                (area.width * 0.5).max(20.0),
            ),
            &badge_style,
            TextAnchor::Start,
            None,
        ));
    }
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
