//! Phone layout rules, `MobileAutoLayoutService` port, and 9:16 mobile rendering.
//!
//! Incorporates the recovered constants and algorithms from `Open BI/spec 4/app/src/mobile.rs`,
//! reading `Visual.mobile` (`mobile.json` / legacy `PhonePortrait`) with a fallback to
//! `page.extra["mobileLayout"]` for legacy fixtures.

use std::collections::{HashMap, HashSet};

use pbi_model::{Page, Position, PropValue, Visual, VisualMobileState};
use serde::{Deserialize, Serialize};

use super::{
    LayoutOptions, MAX_PAGE_DIMENSION, PageLayout, VisualFrame, frame, resolve_hidden, scaling,
};
use crate::scene::Rect;
use crate::theme::{ThemeResolver, as_text};

/// Phone canvas width in page units (18 columns × 18px).
pub const PHONE_WIDTH: f64 = 324.0;
/// Maximum phone canvas height in page units (180 rows × 20px).
pub const PHONE_HEIGHT: f64 = 3600.0;
/// Visible phone viewport height (fold line) in page units.
pub const PHONE_VIEWPORT_HEIGHT: f64 = 558.0;
/// Number of grid columns on the phone canvas.
pub const GRID_COLS: usize = 18;
/// Number of grid rows on the phone canvas.
pub const GRID_ROWS: usize = 180;
/// Default cell span `(cols, rows)` when dropping a visual from the tray.
pub const NEW_VISUAL_CELLS: (usize, usize) = (6, 6);
/// Minimum visual width/height on the phone canvas.
pub const MIN_SIZE: f64 = 15.0;
/// Maximum visual width/height on the phone canvas.
pub const MAX_SIZE: f64 = 10000.0;
/// Pointer movement threshold in pixels before a drag starts.
pub const DRAG_TOLERANCE: f64 = 5.0;

/// Alias for [`PHONE_WIDTH`] (kept for existing L5/L6 callers).
pub const MOBILE_CANVAS_WIDTH: f64 = PHONE_WIDTH;
/// Alias for [`PHONE_VIEWPORT_HEIGHT`] (kept for existing L5/L6 callers).
pub const MOBILE_MIN_HEIGHT: f64 = PHONE_VIEWPORT_HEIGHT;
/// Alias for [`GRID_COLS`] (kept for existing L5/L6 callers).
pub const MOBILE_GRID_COLS: u32 = GRID_COLS as u32;
/// Width of one grid snap cell in page units (`324 / 18 = 18`).
pub const MOBILE_CELL_SIZE: f64 = 18.0;

// Auto-layout constants (from MobileAutoLayoutService).
const DESK_W: f64 = 960.0;
const DESK_H: f64 = 720.0;
const TOP_BAND: f64 = 0.05 * DESK_H; // 36.0
const GAP: f64 = 8.0;
const CARD_MAX_W: f64 = 158.0;

/// Returns `(cell_width, cell_height)` for the 18×180 phone grid (`(18.0, 20.0)`).
pub fn cell_size() -> (f64, f64) {
    (
        (PHONE_WIDTH / GRID_COLS as f64).floor(),
        (PHONE_HEIGHT / GRID_ROWS as f64).floor(),
    )
}

/// Snaps a coordinate origin `v` to the nearest grid line of step `cell`.
pub fn round_origin(v: f64, cell: f64) -> f64 {
    ((v + cell / 2.0 - 1.0) / cell).floor() * cell
}

/// Snaps a length `len` to a positive multiple of `cell`.
pub fn round_length(len: f64, cell: f64) -> f64 {
    (((len + cell / 2.0) / cell).floor()).max(1.0) * cell
}

/// Keeps a rectangle inside the phone canvas and within `[MIN_SIZE, MAX_SIZE]`.
pub fn clamp_rect(mut r: Rect) -> Rect {
    r.width = r.width.clamp(MIN_SIZE, PHONE_WIDTH.min(MAX_SIZE));
    r.height = r.height.clamp(MIN_SIZE, PHONE_HEIGHT.min(MAX_SIZE));
    r.x = r.x.clamp(0.0, PHONE_WIDTH - r.width);
    r.y = r.y.clamp(0.0, PHONE_HEIGHT - r.height);
    r
}

/// Snaps a moved rectangle to the nearest grid slot of its own size.
pub fn snap_move(r: Rect) -> Rect {
    let (cw, ch) = cell_size();
    let span_c = (r.width / cw).ceil() as i64;
    let span_r = (r.height / ch).ceil() as i64;
    let max_c = (GRID_COLS as i64 - span_c).max(0);
    let max_r = (GRID_ROWS as i64 - span_r).max(0);
    let c = (r.x / cw).round().clamp(0.0, max_c as f64);
    let rr = (r.y / ch).round().clamp(0.0, max_r as f64);
    Rect::new(c * cw, rr * ch, r.width, r.height)
}

/// Snaps a resized rectangle: origin and size rounded to grid cells.
pub fn snap_resize(r: Rect) -> Rect {
    let (cw, ch) = cell_size();
    clamp_rect(Rect::new(
        round_origin(r.x, cw),
        round_origin(r.y, ch),
        round_length(r.width, cw),
        round_length(r.height, ch),
    ))
}

/// Computes where a visual dropped from the tray at `(px, py)` lands.
pub fn drop_rect(px: f64, py: f64, snap: bool) -> Rect {
    let (cw, ch) = cell_size();
    let (mut a, mut o) = NEW_VISUAL_CELLS;
    loop {
        let w = a as f64 * cw;
        let h = o as f64 * ch;
        let n = Rect::new(px - w / 2.0, py - h / 2.0, w, h);
        if !snap {
            return clamp_rect(n);
        }
        // Slots containing the pointer; nearest center wins (overlap allowed on phone).
        let mut best: Option<(f64, Rect)> = None;
        for row in 0..=(GRID_ROWS - o) {
            for col in 0..=(GRID_COLS - a) {
                let s = Rect::new(col as f64 * cw, row as f64 * ch, w, h);
                if !s.contains(px, py) {
                    continue;
                }
                let d = ((s.x + w / 2.0 - (n.x + w / 2.0)).powi(2)
                    + (s.y + h / 2.0 - (n.y + h / 2.0)).powi(2))
                .sqrt();
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, s));
                }
            }
        }
        if let Some((_, s)) = best {
            return s;
        }
        if a <= 1 || o <= 1 {
            return clamp_rect(n);
        }
        a -= 1;
        o -= 1;
    }
}

/// Dynamic rendered phone canvas height: `max(558, ceil(bottom + 8)).min(3600)`.
pub fn rendered_height(page: &Page) -> f64 {
    let has_model_mobile = page.visuals.iter().any(|v| v.mobile.is_some());
    let bottom = if has_model_mobile {
        page.visuals
            .iter()
            .filter_map(|v| v.mobile.as_ref())
            .map(|m| m.position.y + m.position.height)
            .fold(0.0, f64::max)
    } else {
        parse_mobile_layout(page)
            .visuals
            .iter()
            .filter(|r| !r.hidden)
            .map(|r| r.y + r.height)
            .fold(0.0, f64::max)
    };
    PHONE_VIEWPORT_HEIGHT
        .max((bottom + GAP).ceil())
        .min(PHONE_HEIGHT)
}

/// Next `z` layer index for a newly placed visual on the phone canvas.
pub fn next_z(page: &Page) -> f64 {
    page.visuals
        .iter()
        .filter_map(|v| v.mobile.as_ref().map(|m| m.position.z))
        .fold(-1.0, f64::max)
        + 1000.0
}

/// Rendering layout mode: desktop canvas or 9:16 mobile canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RenderMode {
    #[default]
    Desktop,
    Mobile,
}

/// One visual's rectangle on the 9:16 mobile canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileRect {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub hidden: bool,
}

/// Parsed mobile layout configuration on a report page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileLayoutConfig {
    #[serde(default)]
    pub visuals: Vec<MobileRect>,
    #[serde(default)]
    pub allow_overlap: bool,
}

fn clamp_coord(v: f64, min: f64) -> f64 {
    if v.is_finite() {
        v.clamp(min, MAX_PAGE_DIMENSION)
    } else {
        min
    }
}

/// Reads the mobile layout configuration from `Visual.mobile` (`mobile.json` /
/// legacy `PhonePortrait`), falling back to `page.extra["mobileLayout"]` if no
/// visual has `mobile` set.
pub fn parse_mobile_layout(page: &Page) -> MobileLayoutConfig {
    let mut from_visuals: Vec<(f64, usize, MobileRect)> = page
        .visuals
        .iter()
        .enumerate()
        .filter_map(|(idx, v)| {
            v.mobile.as_ref().map(|m| {
                (
                    m.position.z,
                    idx,
                    MobileRect {
                        name: v.name.clone(),
                        x: clamp_coord(m.position.x, 0.0),
                        y: clamp_coord(m.position.y, 0.0),
                        width: clamp_coord(m.position.width, 1.0),
                        height: clamp_coord(m.position.height, 1.0),
                        hidden: false,
                    },
                )
            })
        })
        .collect();

    if !from_visuals.is_empty() {
        from_visuals.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        return MobileLayoutConfig {
            visuals: from_visuals.into_iter().map(|(_, _, r)| r).collect(),
            allow_overlap: true,
        };
    }

    let page_json = page.extra.get("mobileLayout").and_then(|v| match v {
        PropValue::Json(j) => Some(j),
        _ => None,
    });
    let mut cfg = page_json
        .and_then(|j| serde_json::from_value::<MobileLayoutConfig>(j.clone()).ok())
        .unwrap_or_default();

    // Also support `placed` alias if present when `visuals` is empty.
    if cfg.visuals.is_empty()
        && let Some(placed) = page_json
            .and_then(|j| j.get("placed"))
            .and_then(|j| serde_json::from_value::<Vec<MobileRect>>(j.clone()).ok())
    {
        cfg.visuals = placed;
    }

    let mut seen: HashSet<String> = cfg.visuals.iter().map(|r| r.name.clone()).collect();
    for v in &page.visuals {
        if seen.contains(&v.name) {
            continue;
        }
        if let Some(PropValue::Json(val)) = v.extra.get("mobileLayout")
            && let Ok(mut rect) = serde_json::from_value::<MobileRect>(val.clone())
        {
            if rect.name.is_empty() {
                rect.name = v.name.clone();
            }
            seen.insert(rect.name.clone());
            cfg.visuals.push(rect);
        }
    }

    for r in &mut cfg.visuals {
        r.x = clamp_coord(r.x, 0.0);
        r.y = clamp_coord(r.y, 0.0);
        r.width = clamp_coord(r.width, 1.0);
        r.height = clamp_coord(r.height, 1.0);
    }
    cfg
}

// ---------------------------------------------------------------------------
// Automatic phone layout (port of MobileAutoLayoutService)

fn effective_type(v: &Visual) -> String {
    if v.visual_type == "slicer" {
        let mode = pbi_pbir::objects::property(&v.objects, "data", "mode").and_then(as_text);
        match mode.as_deref() {
            Some("Dropdown") => "dropdownSlicer".into(),
            Some("Relative") | Some("RelativeTime") => "relativeSlicer".into(),
            Some("Between") | Some("Before") | Some("After") | Some("Continuous") => {
                "continuousSlicer".into()
            }
            Some("List") | Some("Vertical") => "listSlicer".into(),
            Some("Single") => "singleSlicer".into(),
            Some("Basic") => "basic".into(),
            _ => "slicer".into(),
        }
    } else {
        v.visual_type.clone()
    }
}

fn is_decoration(t: &str) -> bool {
    matches!(t, "image" | "actionButton" | "basicShape" | "shape")
}

fn is_small_fixed(t: &str) -> bool {
    matches!(
        t,
        "card"
            | "kpi"
            | "actionButton"
            | "gauge"
            | "multiRowCard"
            | "cardVisual"
            | "dropdownSlicer"
    )
}

fn filtered_decoration(t: &str) -> bool {
    matches!(t, "actionButton" | "image" | "shape" | "basicShape")
}

/// Minimum height on the phone canvas by effective visual type.
pub fn min_height(t: &str) -> f64 {
    match t {
        "matrix" | "pivotTable" | "table" | "tableEx" => 370.0,
        "azureMap"
        | "decompositionTreeVisual"
        | "filledMap"
        | "keyDriversVisual"
        | "map"
        | "rdlVisual"
        | "shapeMap"
        | "ganttChart"
        | "treemap"
        | "waterfallChart"
        | "aiNarratives" => 270.0,
        "hundredPercentStackedBarChart"
        | "hundredPercentStackedColumnChart"
        | "areaChart"
        | "clusteredBarChart"
        | "clusteredColumnChart"
        | "donutChart"
        | "funnel"
        | "lineClusteredColumnComboChart"
        | "lineStackedColumnComboChart"
        | "lineChart"
        | "scorecard"
        | "pieChart"
        | "pythonVisual"
        | "qnaVisual"
        | "scriptVisual"
        | "ribbonChart"
        | "scatterChart"
        | "stackedAreaChart"
        | "hundredPercentStackedAreaChart"
        | "barChart"
        | "columnChart"
        | "listSlicer" => 180.0,
        "multiRowCard" | "card" | "cardVisual" | "gauge" | "kpi" | "slicer"
        | "continuousSlicer" | "singleSlicer" | "basic" => 100.0,
        "relativeSlicer" => 80.0,
        "dropdownSlicer" => 60.0,
        "bookmarkNavigator" | "pageNavigator" => 50.0,
        _ => 40.0,
    }
}

/// Options for [`auto_layout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoOptions {
    pub stylable_header: bool,
}

impl Default for AutoOptions {
    fn default() -> Self {
        Self {
            stylable_header: true,
        }
    }
}

struct Cand {
    name: String,
    vtype: String,
    master: Rect,
    z: f64,
    tab: Option<i64>,
    data_fields: u32,
    phone: Option<Rect>,
    contained: Vec<usize>,
    parent: Option<usize>,
    is_contained: bool,
    containing: Rect,
}

fn intersect(a: &Rect, b: &Rect) -> Option<Rect> {
    let x0 = a.x.max(b.x);
    let x1 = a.right().min(b.right());
    let y0 = a.y.max(b.y);
    let y1 = a.bottom().min(b.bottom());
    if x0 <= x1 && y0 <= y1 {
        Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    } else {
        None
    }
}

/// Returns `canvas` minus `obstacles`, as non-overlapping rectangles split top/bottom/left/right.
pub fn non_overlapping_rects(canvas: Rect, obstacles: &[Rect]) -> Vec<Rect> {
    if obstacles.is_empty() {
        return vec![];
    }
    let mut cur = vec![canvas];
    for ob in obstacles {
        let mut next = vec![];
        for e in &cur {
            match intersect(e, ob) {
                None => next.push(*e),
                Some(i) => {
                    let parts = [
                        Rect::new(e.x, e.y, e.width, i.y - e.y),
                        Rect::new(e.x, i.bottom(), e.width, e.bottom() - i.bottom()),
                        Rect::new(e.x, i.y, i.x - e.x, i.height),
                        Rect::new(i.right(), i.y, e.right() - i.right(), i.height),
                    ];
                    next.extend(
                        parts
                            .into_iter()
                            .filter(|r| r.width > 0.0 && r.height > 0.0),
                    );
                }
            }
        }
        cur = next;
    }
    cur
}

fn overlap_pct(a: &Rect, b: &Rect) -> f64 {
    match intersect(a, b) {
        None => 0.0,
        Some(i) => {
            let m = (a.width * a.height).min(b.width * b.height);
            if m == 0.0 {
                0.0
            } else {
                i.width * i.height / m
            }
        }
    }
}

fn rect_contained(outer: &Rect, inner: &Rect) -> bool {
    !(inner.x < outer.x
        || inner.y < outer.y
        || inner.right() > outer.right()
        || inner.bottom() > outer.bottom())
}

const CANVAS: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: PHONE_WIDTH,
    height: PHONE_HEIGHT,
};

struct Auto<'a> {
    c: Vec<Cand>,
    opts: &'a AutoOptions,
}

impl<'a> Auto<'a> {
    fn header(&self) -> f64 {
        if self.opts.stylable_header { 0.0 } else { 20.0 }
    }

    fn containing_rect(&self, i: usize) -> Rect {
        let e = self.c[i].master;
        let (mut x0, mut y0, mut x1, mut y1) = (e.x, e.y, e.right(), e.bottom());
        for &k in &self.c[i].contained {
            let t = self.containing_rect(k);
            x0 = x0.min(t.x);
            y0 = y0.min(t.y);
            x1 = x1.max(t.right());
            y1 = y1.max(t.bottom());
        }
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    fn free_spaces(&self) -> Vec<Rect> {
        let mut obs: Vec<Rect> = self
            .c
            .iter()
            .filter_map(|c| c.phone)
            .map(|e| {
                Rect::new(
                    e.x.round(),
                    e.y.round(),
                    (e.width.round() + GAP).min(PHONE_WIDTH),
                    e.height.round() + GAP,
                )
            })
            .collect();
        if obs.is_empty() {
            obs.push(Rect::default());
        }
        let mut r = non_overlapping_rects(CANVAS, &obs);
        r.sort_by(|a, b| a.y.total_cmp(&b.y));
        r
    }

    fn should_rescale(&self, i: usize) -> bool {
        let c = &self.c[i];
        let e = c.containing;
        let n = c.vtype.as_str();
        e.width > PHONE_WIDTH
            || (!c.contained.is_empty()
                && (!is_decoration(n)
                    || c.contained
                        .iter()
                        .any(|&k| !is_decoration(&self.c[k].vtype))))
            || (!is_decoration(n) && !is_small_fixed(n) && n != "textbox")
    }

    fn verify_max_width(&self, i: usize) -> Option<f64> {
        let c = &self.c[i];
        if is_small_fixed(&c.vtype) && c.master.width > CARD_MAX_W {
            if c.vtype == "cardVisual" && c.data_fields > 1 {
                return None;
            }
            return Some(CARD_MAX_W / c.master.width);
        }
        None
    }

    fn min_max(&self, i: usize, e: f64) -> (f64, f64) {
        let c = &self.c[i];
        let h = c.master.height;
        let o = h.min(min_height(&c.vtype));
        let a = 0.8 * PHONE_VIEWPORT_HEIGHT;
        let mut min_ratio = if h != 0.0 { o / h } else { 1.0 };
        let mut thr = if c.contained.is_empty() {
            a / if h != 0.0 { h } else { 1.0 }
        } else {
            e
        };
        for &k in &c.contained {
            let (m, t) = self.min_max(k, e);
            min_ratio = min_ratio.max(m);
            thr = thr.min(t);
        }
        (min_ratio, thr)
    }

    fn position_candidate(&mut self, i: usize, spaces: &[Rect]) {
        let im = self.c[i].master;
        let o = self.c[i].containing;
        let mut a = 1.0;
        if self.should_rescale(i) && o.width != 0.0 {
            a = PHONE_WIDTH / o.width;
        }
        if self.c[i].contained.is_empty() {
            a = self.verify_max_width(i).unwrap_or(a);
        }
        let r = self.header();
        let (min_ratio, thr) = self.min_max(i, a);
        let l = min_ratio.max(thr);
        let mut c = a.max(min_ratio);
        if c > l {
            c = l;
        }
        let g = a * im.width;
        let u = c * im.height + r;
        for p in spaces {
            if p.y == 0.0 && p.x > 0.1 * PHONE_WIDTH && im.y > TOP_BAND {
                continue;
            }
            let e = (im.x - o.x) * a;
            let n = (im.y - o.y) * c;
            if e + g - p.width < 0.001 && n + u - p.height < 0.001 {
                self.c[i].phone = Some(Rect::new(p.x + e, p.y + n, g, u));
                break;
            }
        }
    }

    fn position_contained(&mut self, t: usize, parent: usize) {
        let i = self.header();
        let o = self.c[parent].master;
        let Some(a) = self.c[parent].phone else {
            return;
        };
        let r = self.c[t].master;
        let s = if o.width != 0.0 {
            a.width / o.width
        } else {
            1.0
        };
        let l = if a.height != 0.0 && o.height != 0.0 {
            (a.height - i) / o.height
        } else {
            1.0
        };
        self.c[t].phone = Some(Rect::new(
            a.x + (r.x - o.x) * s,
            a.y + (r.y - o.y) * l,
            r.width * s,
            r.height * l,
        ));
        let kids = self.c[t].contained.clone();
        for k in kids {
            self.position_contained(k, t);
        }
    }

    fn remove_layouts(&mut self, list: &[usize]) {
        for &k in list {
            self.c[k].phone = None;
            let kids = self.c[k].contained.clone();
            self.remove_layouts(&kids);
        }
    }

    fn apply(&mut self, cands: Vec<usize>, depth: u32) {
        for &o in &cands {
            let spaces = self.free_spaces();
            self.position_candidate(o, &spaces);
            if self.c[o].phone.is_some() {
                let kids = self.c[o].contained.clone();
                for k in kids {
                    self.position_contained(k, o);
                }
            }
        }
        self.revisit(&cands, depth);
    }

    fn revisit(&mut self, e: &[usize], depth: u32) {
        for &o in e {
            let Some(r) = self.c[o].phone else {
                continue;
            };
            let t = self.c[o].vtype.clone();
            if !is_decoration(&t)
                && self.c[o].contained.is_empty()
                && (r.width + r.x).ceil() < PHONE_WIDTH
            {
                let others: Vec<usize> = e
                    .iter()
                    .copied()
                    .filter(|&k| k != o && self.c[k].phone.is_some())
                    .collect();
                let right = others.iter().any(|&k| {
                    self.c[k]
                        .phone
                        .is_some_and(|p| p.y >= r.y && p.y <= r.y + r.height && p.x > r.x)
                });
                if !right && self.stretch(&others, o, depth) {
                    break;
                }
            }
        }
    }

    fn stretch(&mut self, others: &[usize], n: usize, depth: u32) -> bool {
        let Some(a) = self.c[n].phone else {
            return false;
        };
        if a.width == 0.0 || a.height == 0.0 {
            return false;
        }
        let r = self.c[n].master;
        let below: Vec<usize> = others
            .iter()
            .copied()
            .filter(|&k| self.c[k].phone.is_some_and(|p| p.y > a.y + a.height))
            .collect();
        let l = (PHONE_WIDTH - a.x) / a.width;
        let mut c = a;
        c.width = a.width * l;
        let keeps_ratio = r.height != 0.0 && (a.width / a.height - r.width / r.height).abs() < 1e-9;
        if keeps_ratio {
            c.height = a.height * l;
        }
        self.c[n].phone = Some(c);
        if keeps_ratio {
            self.remove_layouts(&below);
            if depth <= 10 {
                let next: Vec<usize> = below
                    .into_iter()
                    .filter(|&k| !self.c[k].is_contained)
                    .collect();
                self.apply(next, depth + 1);
                return true;
            }
        }
        false
    }
}

/// Builds a phone layout for `page` using `MobileAutoLayoutService` rules.
/// Returns `(visual_name, Position)` for the visuals that fit.
pub fn auto_layout(page: &Page, opts: &AutoOptions) -> Vec<(String, Position)> {
    let mut list: Vec<(&Visual, Rect)> = page
        .visuals
        .iter()
        .filter(|v| !v.is_group() && !page.effectively_hidden(&v.name))
        .filter_map(|v| {
            let pr = page.page_rect(v);
            let e = Rect::new(pr.x, pr.y, pr.width, pr.height);
            if filtered_decoration(&v.visual_type) {
                let fits = e.width * e.height / (DESK_W * DESK_H) < 0.6
                    && !(e.y < TOP_BAND && e.height < 0.15 * DESK_H && e.width > 0.6 * DESK_W);
                fits.then_some((v, e))
            } else {
                Some((v, e))
            }
        })
        .collect();

    // Reading order: by y, rows within 20 px sorted by x.
    list.sort_by(|(_, a), (_, b)| a.y.total_cmp(&b.y));
    let mut ordered: Vec<(&Visual, Rect)> = Vec::with_capacity(list.len());
    let mut placed_names: HashSet<&str> = HashSet::with_capacity(list.len());
    for i in 0..list.len() {
        if placed_names.contains(list[i].0.name.as_str()) {
            continue;
        }
        let anchor_y = list[i].1.y;
        let mut row: Vec<(&Visual, Rect)> = list
            .iter()
            .copied()
            .filter(|(t, r)| {
                !placed_names.contains(t.name.as_str()) && (r.y - anchor_y).abs() <= 20.0
            })
            .collect();
        row.sort_by(|(_, a), (_, b)| a.x.total_cmp(&b.x));
        for &(v, _) in &row {
            placed_names.insert(v.name.as_str());
        }
        ordered.extend(row);
    }

    let mut auto = Auto {
        c: ordered
            .iter()
            .map(|&(v, r)| Cand {
                name: v.name.clone(),
                vtype: effective_type(v),
                master: r,
                z: v.position.z,
                tab: v.position.tab_order,
                data_fields: v.projections.len() as u32,
                phone: None,
                contained: vec![],
                parent: None,
                is_contained: false,
                containing: r,
            })
            .collect(),
        opts,
    };

    // Containment hierarchy
    let n = auto.c.len();
    for e in 0..n {
        let mut ancestors = vec![];
        let mut cur = e;
        while let Some(p) = auto.c[cur].parent {
            ancestors.push(p);
            cur = p;
        }
        let em = auto.c[e].master;
        let found: Vec<usize> = (0..n)
            .filter(|&t| t != e && !ancestors.contains(&t))
            .filter(|&t| {
                rect_contained(&em, &auto.c[t].master) || overlap_pct(&em, &auto.c[t].master) > 0.8
            })
            .collect();
        for &t in &found {
            auto.c[t].is_contained = true;
            if let Some(p) = auto.c[t].parent {
                auto.c[p].contained.retain(|&k| k != t);
            }
            auto.c[t].parent = Some(e);
        }
        auto.c[e].contained = found;
    }

    let tops: Vec<usize> = (0..n).filter(|&i| !auto.c[i].is_contained).collect();
    for &t in &tops {
        auto.c[t].containing = auto.containing_rect(t);
    }
    auto.apply(tops, 1);

    auto.c
        .iter()
        .filter_map(|c| {
            c.phone.map(|p| {
                (
                    c.name.clone(),
                    Position {
                        x: p.x,
                        y: p.y,
                        z: c.z,
                        width: p.width,
                        height: p.height,
                        tab_order: c.tab,
                        angle: None,
                    },
                )
            })
        })
        .collect()
}

/// Generates a default phone layout using [`auto_layout`] (kept for existing callers).
pub fn auto_stack_mobile_layout(page: &Page) -> Vec<MobileRect> {
    auto_layout(page, &AutoOptions::default())
        .into_iter()
        .map(|(name, pos)| MobileRect {
            name,
            x: pos.x,
            y: pos.y,
            width: pos.width,
            height: pos.height,
            hidden: false,
        })
        .collect()
}

/// Merges `overlay` object map over `base` object map, preserving `base` keys not in `overlay`.
fn merge_json_objects(base: &serde_json::Value, overlay: &serde_json::Value) -> serde_json::Value {
    let Some(ov_map) = overlay.as_object() else {
        return base.clone();
    };
    if ov_map.is_empty() {
        return base.clone();
    }
    let mut merged = match base.as_object() {
        Some(m) => m.clone(),
        None => serde_json::Map::new(),
    };
    for (k, v) in ov_map {
        merged.insert(k.clone(), v.clone());
    }
    serde_json::Value::Object(merged)
}

fn visual_with_mobile_overrides(visual: &Visual, mobile: Option<&VisualMobileState>) -> Visual {
    let Some(m) = mobile else {
        return visual.clone();
    };
    let has_obj = !m.objects.is_null() && m.objects.as_object().is_some_and(|o| !o.is_empty());
    let has_vc = !m.container_objects.is_null()
        && m.container_objects
            .as_object()
            .is_some_and(|o| !o.is_empty());
    if !has_obj && !has_vc {
        return visual.clone();
    }
    let mut cloned = visual.clone();
    if has_obj {
        cloned.objects = merge_json_objects(&visual.objects, &m.objects);
    }
    if has_vc {
        cloned.container_objects =
            merge_json_objects(&visual.container_objects, &m.container_objects);
    }
    cloned
}

/// Computes a [`PageLayout`] for `page` in 9:16 mobile mode.
pub fn compute_mobile_layout(
    page: &Page,
    theme: &ThemeResolver,
    opts: &LayoutOptions,
) -> PageLayout {
    let config = parse_mobile_layout(page);
    let desktop_hidden = resolve_hidden(page);
    let by_name: HashMap<&str, &Visual> =
        page.visuals.iter().map(|v| (v.name.as_str(), v)).collect();

    let mut frames: Vec<VisualFrame> = Vec::with_capacity(config.visuals.len());

    for entry in &config.visuals {
        let Some(&visual) = by_name.get(entry.name.as_str()) else {
            continue;
        };
        let is_hidden = entry.hidden
            || desktop_hidden
                .get(visual.name.as_str())
                .copied()
                .unwrap_or(visual.is_hidden);
        if is_hidden && !opts.include_hidden {
            continue;
        }
        let outer = Rect::new(entry.x, entry.y, entry.width, entry.height);
        let effective_visual = visual_with_mobile_overrides(visual, visual.mobile.as_deref());
        let mut vf = frame(theme, &effective_visual, outer, is_hidden);
        if let Some(m) = visual.mobile.as_deref()
            && m.position.z.is_finite()
        {
            vf.z = m.position.z;
        }
        frames.push(vf);
    }

    let content_height = rendered_height(page);
    let page_size = (PHONE_WIDTH, content_height);
    let (scale, offset, canvas_size) = scaling(
        &pbi_model::DisplayOption::FitToWidth,
        page_size,
        opts.viewport,
        opts.vertical_alignment,
    );

    PageLayout {
        page_name: page.name.clone(),
        page_size,
        canvas_size,
        scale,
        offset,
        display_option: pbi_model::DisplayOption::FitToWidth,
        visuals: frames,
    }
}

/// Checks whether any two non-hidden mobile rectangles overlap.
pub fn has_overlap(rects: &[MobileRect]) -> bool {
    for (i, a) in rects.iter().enumerate() {
        if a.hidden {
            continue;
        }
        for b in rects.iter().skip(i + 1) {
            if b.hidden {
                continue;
            }
            let x_overlap = a.x < b.x + b.width && a.x + a.width > b.x;
            let y_overlap = a.y < b.y + b.height && a.y + a.height > b.y;
            if x_overlap && y_overlap {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_vectors() {
        assert_eq!(cell_size(), (18.0, 20.0));
        assert_eq!(round_origin(26.0, 18.0), 18.0);
        assert_eq!(round_origin(28.0, 18.0), 36.0);
        assert_eq!(round_length(5.0, 18.0), 18.0);
        assert_eq!(round_length(100.0, 18.0), 108.0);
        let d = drop_rect(162.0, 200.0, false);
        assert_eq!((d.x, d.y, d.width, d.height), (108.0, 140.0, 108.0, 120.0));
    }

    #[test]
    fn auto_layout_places_everything_in_canvas() {
        let mut page = Page {
            name: "ReportSection1".to_owned(),
            display_name: "Overview".to_owned(),
            width: 1280.0,
            height: 720.0,
            ..Page::default()
        };
        page.visuals = vec![
            Visual {
                name: "card1".to_owned(),
                visual_type: "card".to_owned(),
                position: Position {
                    x: 20.0,
                    y: 48.0,
                    width: 220.0,
                    height: 110.0,
                    z: 1.0,
                    ..Position::default()
                },
                ..Visual::default()
            },
            Visual {
                name: "chart1".to_owned(),
                visual_type: "clusteredColumnChart".to_owned(),
                position: Position {
                    x: 260.0,
                    y: 48.0,
                    width: 600.0,
                    height: 320.0,
                    z: 2.0,
                    ..Position::default()
                },
                ..Visual::default()
            },
            // Full-width top-band shape should be filtered out as decoration.
            Visual {
                name: "c9d8e0f1a2".to_owned(),
                visual_type: "shape".to_owned(),
                position: Position {
                    x: 0.0,
                    y: 0.0,
                    width: 960.0,
                    height: 36.0,
                    z: 0.0,
                    ..Position::default()
                },
                ..Visual::default()
            },
        ];

        let out = auto_layout(
            &page,
            &AutoOptions {
                stylable_header: true,
            },
        );
        assert!(!out.is_empty());
        for (_, p) in &out {
            assert!(p.x >= 0.0 && p.x + p.width <= PHONE_WIDTH + 0.01, "{p:?}");
        }
        assert!(!out.iter().any(|(n, _)| n == "c9d8e0f1a2"));
    }
}
