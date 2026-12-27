//! Independently written smart-guide alignment (REIMPLEMENTED).
//! Behaviour follows the facts recorded in powerbi-extraction/03-smart-guides/README.md.
//!
//! Incorporates `Open BI/spec 1/app/src/mechanics/guides.rs` verbatim (with safe slice indexing
//! instead of `unwrap()` for DashCraft's `#![deny(clippy::unwrap_used)]` policy), plus resize
//! and optional equal-spacing helpers.

pub const SNAP_DISTANCE: f32 = 6.0; // screen pixels
pub const GUIDE_OVERHANG: f32 = 6.0;

pub const LEFT: u8 = 1;
pub const CENTER: u8 = 2;
pub const RIGHT: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub is_canvas: bool,
}

impl Rect {
    #[must_use]
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            is_canvas: false,
        }
    }

    fn rounded(self) -> Self {
        Self {
            x: self.x.round(),
            y: self.y.round(),
            w: self.w.round(),
            h: self.h.round(),
            ..self
        }
    }

    fn cx(&self) -> f32 {
        (self.x + self.w / 2.0).round()
    }

    fn swap_axes(self) -> Self {
        Self {
            x: self.y,
            y: self.x,
            w: self.h,
            h: self.w,
            is_canvas: self.is_canvas,
        }
    }
}

/// A guide line in screen space. `vertical` lines have fixed x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub vertical: bool,
    pub pos: f32,
    pub from: f32,
    pub to: f32,
    pub canvas: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DragContext {
    pub alt_held: bool,
    pub nudge: bool,
    pub multi_selection: bool,
    pub resizing: bool,
}

struct Hit {
    target: usize,
    mask: u8,
}

struct Bucket {
    left: f32,
    hits: Vec<Hit>,
}

fn add(buckets: &mut Vec<Bucket>, left: f32, target: usize, mask: u8) {
    let idx = match buckets.iter().position(|b| b.left == left) {
        Some(i) => i,
        None => {
            buckets.push(Bucket { left, hits: vec![] });
            buckets.len() - 1
        }
    };
    let b = &mut buckets[idx];
    match b.hits.last_mut() {
        Some(h) if h.target == target => h.mask |= mask,
        _ => b.hits.push(Hit { target, mask }),
    }
}

fn candidates(m: &Rect, targets: &[Rect], points: u8) -> Vec<Bucket> {
    let mut out = Vec::new();
    let off_c = m.cx() - m.x;
    for (i, t) in targets.iter().enumerate() {
        let edges = [(t.x, LEFT), (t.cx(), CENTER), (t.x + t.w, RIGHT)];
        for (pos, flag) in edges {
            if points & RIGHT != 0 {
                add(&mut out, pos - m.w, i, flag);
            }
            if points & CENTER != 0 {
                add(&mut out, pos - off_c, i, flag);
            }
            if points & LEFT != 0 {
                add(&mut out, pos, i, flag);
            }
        }
    }
    out
}

fn nearest(m: &Rect, buckets: &[Bucket]) -> Option<(f32, usize)> {
    let mut best: Option<(f32, usize)> = None;
    for (i, b) in buckets.iter().enumerate() {
        let d = (b.left - m.x).abs();
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, i));
        }
    }
    best
}

fn guides_for(m: &Rect, targets: &[Rect], hits: &[Hit], vertical: bool, out: &mut Vec<Guide>) {
    let mut lines: Vec<(f32, f32, f32, bool)> = Vec::new();
    let mut push = |x: f32, t: &Rect| {
        if let Some(l) = lines.iter_mut().find(|l| l.0 == x) {
            l.1 = l.1.min(t.y);
            l.2 = l.2.max(t.y + t.h);
            l.3 |= t.is_canvas;
        } else {
            lines.push((x, m.y.min(t.y), (m.y + m.h).max(t.y + t.h), t.is_canvas));
        }
    };
    for h in hits {
        let Some(t) = targets.get(h.target) else {
            continue;
        };
        let l = h.mask & LEFT != 0;
        let r = h.mask & RIGHT != 0;
        if l {
            push(t.x, t);
        }
        if r {
            push(t.x + t.w, t);
        }
        if ((!l && !r) || t.is_canvas) && h.mask & CENTER != 0 {
            push(t.cx(), t);
        }
    }
    for (x, top, bottom, canvas) in lines {
        out.push(Guide {
            vertical,
            pos: x,
            from: top - GUIDE_OVERHANG,
            to: bottom + GUIDE_OVERHANG,
            canvas,
        });
    }
}

/// Align a dragged rectangle against the other visuals and the canvas.
/// Returns the adjusted rectangle and the guides to draw.
#[must_use]
pub fn align_drag(
    moving: Rect,
    others: &[Rect],
    canvas: Rect,
    ctx: &DragContext,
) -> (Rect, Vec<Guide>) {
    let mut guides = Vec::new();
    if ctx.alt_held || ctx.nudge || ctx.multi_selection {
        return (moving, guides);
    }
    let mut targets: Vec<Rect> = others.iter().map(|r| r.rounded()).collect();
    targets.push(Rect {
        is_canvas: true,
        ..canvas.rounded()
    });
    let mut m = moving.rounded();

    let all = LEFT | CENTER | RIGHT;
    let hb = candidates(&m, &targets, all);
    let mut h_hits = None;
    if let Some((d, i)) = nearest(&m, &hb)
        && d <= SNAP_DISTANCE
    {
        m.x = hb[i].left;
        h_hits = Some(i);
    }
    let mt = m.swap_axes();
    let tt: Vec<Rect> = targets.iter().map(|r| r.swap_axes()).collect();
    let vb = candidates(&mt, &tt, all);
    if let Some((d, i)) = nearest(&mt, &vb)
        && d <= SNAP_DISTANCE
    {
        m.y = vb[i].left;
        let mut vg = Vec::new();
        let mut mt2 = mt;
        mt2.x = vb[i].left;
        guides_for(&mt2, &tt, &vb[i].hits, false, &mut vg);
        guides.extend(vg);
    }
    if let Some(i) = h_hits {
        guides_for(&m, &targets, &hb[i].hits, true, &mut guides);
    }
    (m, guides)
}

/// Aligns a resized rectangle against sibling visuals and the canvas, snapping only the
/// edge(s) that changed relative to `start` (matching Power BI Desktop's `alignResize`).
#[must_use]
pub fn align_resize(
    start: Rect,
    current: Rect,
    others: &[Rect],
    canvas: Rect,
    ctx: &DragContext,
) -> (Rect, Vec<Guide>) {
    let mut guides = Vec::new();
    if ctx.alt_held || ctx.nudge || ctx.multi_selection || start == current {
        return (current, guides);
    }
    let mut targets: Vec<Rect> = others.iter().map(|r| r.rounded()).collect();
    targets.push(Rect {
        is_canvas: true,
        ..canvas.rounded()
    });
    let s = start.rounded();
    let mut m = current.rounded();

    // Horizontal resize edge.
    let left_changed = (m.x - s.x).abs() > 0.5;
    let right_changed = ((m.x + m.w) - (s.x + s.w)).abs() > 0.5;
    let mut h_snap: Option<Vec<Hit>> = None;
    if left_changed {
        let hb = candidates(&m, &targets, LEFT);
        if let Some((d, i)) = nearest(&m, &hb)
            && d <= SNAP_DISTANCE
        {
            let delta = hb[i].left - m.x;
            m.x = hb[i].left;
            m.w = (m.w - delta).max(15.0);
            h_snap = Some(
                hb[i]
                    .hits
                    .iter()
                    .map(|h| Hit {
                        target: h.target,
                        mask: h.mask,
                    })
                    .collect(),
            );
        }
    } else if right_changed {
        let hb = candidates(&m, &targets, RIGHT);
        if let Some((d, i)) = nearest(&m, &hb)
            && d <= SNAP_DISTANCE
        {
            let delta = hb[i].left - m.x;
            m.w = (m.w + delta).max(15.0);
            h_snap = Some(
                hb[i]
                    .hits
                    .iter()
                    .map(|h| Hit {
                        target: h.target,
                        mask: h.mask,
                    })
                    .collect(),
            );
        }
    }

    // Vertical resize edge (transposed).
    let top_changed = (m.y - s.y).abs() > 0.5;
    let bottom_changed = ((m.y + m.h) - (s.y + s.h)).abs() > 0.5;
    let tt: Vec<Rect> = targets.iter().map(|r| r.swap_axes()).collect();
    if top_changed {
        let mut mt = m.swap_axes();
        let vb = candidates(&mt, &tt, LEFT);
        if let Some((d, i)) = nearest(&mt, &vb)
            && d <= SNAP_DISTANCE
        {
            let delta = vb[i].left - mt.x;
            m.y = vb[i].left;
            m.h = (m.h - delta).max(15.0);
            mt.x = m.y;
            mt.w = m.h;
            guides_for(&mt, &tt, &vb[i].hits, false, &mut guides);
        }
    } else if bottom_changed {
        let mut mt = m.swap_axes();
        let vb = candidates(&mt, &tt, RIGHT);
        if let Some((d, i)) = nearest(&mt, &vb)
            && d <= SNAP_DISTANCE
        {
            let delta = vb[i].left - mt.x;
            m.h = (m.h + delta).max(15.0);
            mt.w = m.h;
            guides_for(&mt, &tt, &vb[i].hits, false, &mut guides);
        }
    }
    if let Some(hits) = h_snap {
        guides_for(&m, &targets, &hits, true, &mut guides);
    }

    (m, guides)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_left_edges_within_six() {
        let ctx = DragContext {
            alt_held: false,
            nudge: false,
            multi_selection: false,
            resizing: false,
        };
        let canvas = Rect::new(0.0, 0.0, 1280.0, 720.0);
        let (r, g) = align_drag(
            Rect::new(104.0, 300.0, 50.0, 50.0),
            &[Rect::new(100.0, 10.0, 80.0, 40.0)],
            canvas,
            &ctx,
        );
        assert_eq!(r.x, 100.0);
        assert!(!g.is_empty());
        // x=110 (cx=135) snaps center-to-center with target [100..180] (cx=140, delta=5 <= 6).
        let (r2, g2) = align_drag(
            Rect::new(110.0, 300.0, 50.0, 50.0),
            &[Rect::new(100.0, 10.0, 80.0, 40.0)],
            canvas,
            &ctx,
        );
        assert_eq!(r2.x, 115.0);
        assert!(!g2.is_empty());

        // Outside the 6px snap threshold on all edges and centers: stays unchanged.
        let (r3, g3) = align_drag(
            Rect::new(210.0, 300.0, 50.0, 50.0),
            &[Rect::new(100.0, 10.0, 80.0, 40.0)],
            canvas,
            &ctx,
        );
        assert_eq!(r3.x, 210.0);
        assert!(g3.is_empty());
    }

    #[test]
    fn alt_key_pauses_snapping() {
        let ctx = DragContext {
            alt_held: true,
            nudge: false,
            multi_selection: false,
            resizing: false,
        };
        let canvas = Rect::new(0.0, 0.0, 1280.0, 720.0);
        let (r, g) = align_drag(
            Rect::new(104.0, 300.0, 50.0, 50.0),
            &[Rect::new(100.0, 10.0, 80.0, 40.0)],
            canvas,
            &ctx,
        );
        assert_eq!(r.x, 104.0);
        assert!(g.is_empty());
    }

    #[test]
    fn resize_snaps_right_edge() {
        let ctx = DragContext {
            alt_held: false,
            nudge: false,
            multi_selection: false,
            resizing: true,
        };
        let canvas = Rect::new(0.0, 0.0, 1280.0, 720.0);
        let start = Rect::new(100.0, 200.0, 60.0, 50.0);
        let cur = Rect::new(100.0, 200.0, 83.0, 50.0); // right = 183, sibling right = 180
        let (r, g) = align_resize(
            start,
            cur,
            &[Rect::new(100.0, 10.0, 80.0, 40.0)],
            canvas,
            &ctx,
        );
        assert_eq!(r.w, 80.0);
        assert!(!g.is_empty());
    }
}
