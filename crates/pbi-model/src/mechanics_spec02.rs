//! Independent re-implementation of rules recovered from Power BI Desktop 2.157.1354.0.
//! Each rule cites the evidence id in spec-02-extraction/evidence-index.json.

/// EX-ARCH-002: undo and redo stacks are CircularStack(10).
pub const UNDO_DEPTH: usize = 10;
/// EX-SEL-006: list ordering constants.
pub const ORDER_STEP: f64 = 1000.0;
pub const ORDER_MIN_GAP: f64 = 5.0;
pub const ORDER_RANGE: f64 = 1e7;
/// EX-SEL-007 TabOrderService.orderByPosition: tabOrder = i * 5.
pub const TAB_ORDER_STEP: f64 = 5.0;
/// EX-SYNC-009 paste routine (desktop.min.js @3517483): shift +10/+10 while overlapping.
pub const CLONE_OFFSET: f32 = 10.0;

/// Where each tab's rules were read (file @ byte offset in minerva/scripts).
pub fn sources(tab: &str) -> &'static str {
    match tab {
        "Layers" => {
            "CanvasListOrderingService desktop.ExploreUIAuthoring.min.js @1164455 · order constants desktop.min.js @2954299 · TabOrderService ExploreUIAuthoring @1202749 · UndoRedoStack desktop.min.js @8254708"
        }
        "Sync" => {
            "SyncGroupPaneViewModel ExploreUIAuthoring @1127820 · handlers @1139205 · paste/copy routine desktop.min.js @3517483 · VisualSyncService desktop.min.js @10562593"
        }
        "Bookmarks" => {
            "BookmarkService.applyBookmarkState desktop.min.js @10068227 · ExplorationStateService.apply @2977185 · BookmarkAuthoringService ExploreUIAuthoring @1159399"
        }
        "Relative" => {
            "RelativeDateRangeHelper desktop.min.js @5059344 · relative filter builder @5140089"
        }
        _ => {
            "Main program PBIDesktop.exe: IL-only .NET, 0 native functions; the pane rules are in the WebView2 scripts"
        }
    }
}

/// Tab order by position: sort by y then x, tabOrder = i * 5 (EX-SEL-007).
pub fn order_by_position(pos: &[(f32, f32)]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..pos.len()).collect();
    idx.sort_by(|&a, &b| {
        pos[a]
            .1
            .total_cmp(&pos[b].1)
            .then(pos[a].0.total_cmp(&pos[b].0))
    });
    let mut out = vec![0.0; pos.len()];
    for (i, &k) in idx.iter().enumerate() {
        out[k] = i as f64 * TAB_ORDER_STEP;
    }
    out
}

/// Position of a slicer copied onto another page (EX-SYNC-009): keep the source position,
/// move +10/+10 while it overlaps an item already there, and keep it inside the page.
pub fn clone_position(src: [f32; 4], others: &[[f32; 4]], page: (f32, f32)) -> [f32; 4] {
    let mut r = src;
    let overl = |a: &[f32; 4], b: &[f32; 4]| a[0] == b[0] && a[1] == b[1];
    let clamp = |r: &mut [f32; 4]| -> u32 {
        let mut n = 0;
        if r[0] + r[2] > page.0 {
            r[0] = (page.0 - r[2]).max(0.0);
            n += 1;
        }
        if r[1] + r[3] > page.1 {
            r[1] = (page.1 - r[3]).max(0.0);
            n += 1;
        }
        n
    };
    while clamp(&mut r) != 2 && others.iter().any(|o| overl(&r, o)) {
        r[0] += CLONE_OFFSET;
        r[1] += CLONE_OFFSET;
    }
    r
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub z: f64,
    pub hidden: bool,
    pub parent_hidden: bool,
}

/// Layer list, top layer first (highest z first).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layers {
    pub items: Vec<Item>,
}

impl Layers {
    pub fn sample() -> Self {
        let names = [
            "Title textbox",
            "Region slicer",
            "Sales by month",
            "Map",
            "Card: Total sales",
        ];
        let items = names
            .iter()
            .enumerate()
            .map(|(i, n)| Item {
                name: n.to_string(),
                z: (names.len() - i) as f64 * ORDER_STEP,
                hidden: false,
                parent_hidden: i == 3,
            })
            .collect();
        Self { items }
    }

    fn sorted(&mut self) {
        self.items.sort_by(|a, b| b.z.total_cmp(&a.z));
    }

    /// Re-space all values: step = min(range / n, 1000) (EX-SEL-006).
    pub fn normalize(&mut self) {
        let n = self.items.len().max(1) as f64;
        let step = (ORDER_RANGE / n).min(ORDER_STEP);
        let count = self.items.len();
        for (i, it) in self.items.iter_mut().enumerate() {
            it.z = (count - i) as f64 * step;
        }
    }

    /// Move item `idx` one place up (towards the top layer): it takes the midpoint between
    /// its new neighbours; a gap under 5 normalizes the list first (EX-SEL-005/006).
    pub fn bring_forward(&mut self, idx: usize) -> usize {
        if idx == 0 || idx >= self.items.len() {
            return idx;
        }
        let above = self.items[idx - 1].z;
        let above2 = if idx >= 2 {
            Some(self.items[idx - 2].z)
        } else {
            None
        };
        let target = match above2 {
            Some(a2) => {
                if (a2 - above).abs() < ORDER_MIN_GAP {
                    self.normalize();
                    return self.bring_forward(idx);
                }
                (a2 + above) / 2.0
            }
            None => above + ORDER_STEP,
        };
        self.items[idx].z = target;
        self.sorted();
        idx - 1
    }

    pub fn send_backward(&mut self, idx: usize) -> usize {
        if idx + 1 >= self.items.len() {
            return idx;
        }
        let below = self.items[idx + 1].z;
        let below2 = self.items.get(idx + 2).map(|i| i.z);
        let target = match below2 {
            Some(b2) => {
                if (below - b2).abs() < ORDER_MIN_GAP {
                    self.normalize();
                    return self.send_backward(idx);
                }
                (below + b2) / 2.0
            }
            None => below - ORDER_STEP,
        };
        self.items[idx].z = target;
        self.sorted();
        idx + 1
    }

    /// EX-SEL-001: effectively hidden when hidden itself or through a parent group.
    pub fn effectively_hidden(&self, idx: usize) -> bool {
        let it = &self.items[idx];
        it.hidden || it.parent_hidden
    }
}

/// Whole-document snapshots, depth 10 (EX-ARCH-001..003).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Undo<T: Clone> {
    pub undo: Vec<T>,
    pub redo: Vec<T>,
}

impl<T: Clone> Undo<T> {
    pub fn record(&mut self, before: &T) {
        self.undo.push(before.clone());
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn undo(&mut self, current: &T) -> Option<T> {
        let s = self.undo.pop()?;
        self.redo.push(current.clone());
        Some(s)
    }
}

// ---------- Sync slicers (EX-SYNC-001..004) ----------

#[derive(Clone, Debug, PartialEq)]
pub struct SyncRow {
    pub page: String,
    pub has_slicer: bool,
    pub synced: bool,
    pub visible: bool,
    pub is_source: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncMatrix {
    pub group_name: String,
    pub field_changes: bool,
    pub filter_changes: bool,
    pub rows: Vec<SyncRow>,
    pub log: Vec<String>,
}

impl SyncMatrix {
    pub fn sample() -> Self {
        let mut rows: Vec<SyncRow> = ["Overview", "Sales", "Customers", "Details"]
            .iter()
            .map(|p| SyncRow {
                page: p.to_string(),
                has_slicer: false,
                synced: false,
                visible: false,
                is_source: false,
            })
            .collect();
        rows[0] = SyncRow {
            page: "Overview".into(),
            has_slicer: true,
            synced: true,
            visible: true,
            is_source: true,
        };
        Self {
            group_name: "Region1".into(),
            field_changes: true,
            filter_changes: true,
            rows,
            log: vec![],
        }
    }

    /// Sync checked: clone the source slicer if the page has none (+10/+10 when overlapping,
    /// EX-SYNC-009), assign the group (fieldChanges/filterChanges default true), copy filter state.
    /// Sync unchecked: clear the group AND un-hide the slicer.
    pub fn set_sync(&mut self, i: usize, on: bool) {
        let r = &mut self.rows[i];
        if on {
            if !r.has_slicer {
                r.has_slicer = true;
                r.visible = true;
                // Sample page: a card already sits at the slicer's spot on every other page.
                let p = clone_position(
                    [20.0, 20.0, 200.0, 80.0],
                    &[[20.0, 20.0, 300.0, 120.0], [30.0, 30.0, 300.0, 120.0]],
                    (1280.0, 720.0),
                );
                self.log.push(format!(
                    "{}: slicer copied from the source page to x={} y={}",
                    r.page, p[0], p[1]
                ));
            }
            r.synced = true;
            self.log.push(format!(
                "{}: joined group '{}', selection copied",
                r.page, self.group_name
            ));
        } else {
            r.synced = false;
            r.visible = r.has_slicer;
            self.log
                .push(format!("{}: left the group and was made visible", r.page));
        }
    }

    /// Visible: setVisibility(hidden = !checked); with no slicer, sync it first.
    pub fn set_visible(&mut self, i: usize, on: bool) {
        if !self.rows[i].has_slicer && on {
            self.set_sync(i, true);
        }
        let r = &mut self.rows[i];
        if r.has_slicer {
            r.visible = on;
            self.log.push(format!(
                "{}: slicer {}",
                r.page,
                if on { "shown" } else { "hidden" }
            ));
        }
    }
}

/// EX-SYNC-001 generateUniqueGroupName: field display name + 1, 2, ... until unused.
pub fn unique_group_name(field: &str, used: &[&str]) -> String {
    let base = if field.is_empty() { "Group" } else { field };
    let mut n = 1usize;
    loop {
        let candidate = format!("{base}{n}");
        if !used.contains(&candidate.as_str()) {
            return candidate;
        }
        n = n.saturating_add(1);
    }
}

// ---------- Relative dates (EX-FLT-010/011) ----------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Qualifier {
    Last,
    Current,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    CalendarWeek,
    Month,
    CalendarMonth,
    Year,
    CalendarYear,
}

pub const UNITS: [Unit; 9] = [
    Unit::Minute,
    Unit::Hour,
    Unit::Day,
    Unit::Week,
    Unit::CalendarWeek,
    Unit::Month,
    Unit::CalendarMonth,
    Unit::Year,
    Unit::CalendarYear,
];

pub fn duration_max(q: Qualifier, u: Unit) -> u32 {
    use Unit::*;
    if q == Qualifier::Current {
        return 1;
    }
    match u {
        Year | CalendarYear => 100,
        Month | CalendarMonth | Week | CalendarWeek => 1000,
        _ => 10000,
    }
}

fn time_unit(u: Unit) -> &'static str {
    use Unit::*;
    match u {
        Minute => "Minute",
        Hour => "Hour",
        Day => "Day",
        Week | CalendarWeek => "Week",
        Month | CalendarMonth => "Month",
        Year | CalendarYear => "Year",
    }
}

/// The semantic-query expression the filter compiles to (EX-FLT-011), as readable text.
pub fn relative_expression(q: Qualifier, u: Unit, n: i64, include_today: bool) -> String {
    use Unit::*;
    let t = time_unit(u);
    let a = "Now()";
    let calendar = matches!(u, CalendarWeek | CalendarMonth | CalendarYear);
    let time = matches!(u, Minute | Hour);
    match q {
        Qualifier::Current => format!("Compare(Equal, D, DateSpan({t}, {a}))"),
        Qualifier::Last if calendar => format!(
            "Between(D, DateSpan({t}, DateAdd({t}, -{n}, {a})), DateSpan({t}, DateAdd({t}, -1, {a})))"
        ),
        Qualifier::Next if calendar => format!(
            "Between(D, DateSpan({t}, DateAdd({t}, 1, {a})), DateSpan({t}, DateAdd({t}, {n}, {a})))"
        ),
        Qualifier::Last if time => format!("Between(D, DateAdd({t}, -{n}, {a}), {a})"),
        Qualifier::Next if time => format!("Between(D, {a}, DateAdd({t}, {n}, {a}))"),
        Qualifier::Last => {
            let e = if include_today {
                a.to_string()
            } else {
                format!("DateAdd(Day, -1, {a})")
            };
            format!(
                "Between(D, DateSpan(Day, DateAdd({t}, -{n}, DateAdd(Day, 1, {e}))), DateSpan(Day, {e}))"
            )
        }
        Qualifier::Next => {
            let e = if include_today {
                a.to_string()
            } else {
                format!("DateAdd(Day, 1, {a})")
            };
            format!(
                "Between(D, DateSpan(Day, {e}), DateSpan(Day, DateAdd({t}, {n}, DateAdd(Day, -1, {e}))))"
            )
        }
    }
}

/// Days since 1970-01-01 -> (y, m, d).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn fmt_day(days: i64) -> String {
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Displayed day range for rolling Day/Week, Last N (RelativeDateRangeHelper, EX-FLT-010).
pub fn last_days_range(today: i64, unit: Unit, n: i64, include_today: bool) -> (i64, i64) {
    let max = if include_today { today } else { today - 1 };
    let min = match unit {
        Unit::Week => max - 7 * n + 1,
        _ => max - (n - 1),
    };
    (min, max)
}

/// CalendarWeek starts on Sunday (EX-FLT-010). 1970-01-01 was a Thursday.
pub fn week_start(day: i64) -> i64 {
    let dow = (day + 4).rem_euclid(7); // 0 = Sunday
    day - dow
}

// ---------- Bookmark options (EX-BMK-006, bookmark 2.1.0) ----------

#[derive(Clone, Debug, PartialEq)]
pub struct BookmarkOptions {
    pub data: bool,
    pub display: bool,
    pub current_page: bool,
    pub selected_visuals_only: bool,
}

impl BookmarkOptions {
    pub fn to_json(&self, targets: &[&str]) -> serde_json::Value {
        let mut o = serde_json::Map::new();
        if !self.data {
            o.insert("suppressData".into(), true.into());
        }
        if !self.display {
            o.insert("suppressDisplay".into(), true.into());
        }
        if !self.current_page {
            o.insert("suppressActiveSection".into(), true.into());
        }
        if self.selected_visuals_only {
            o.insert("applyOnlyToTargetVisuals".into(), true.into());
            o.insert(
                "targetVisualNames".into(),
                targets
                    .iter()
                    .map(|t| serde_json::Value::from(*t))
                    .collect::<Vec<_>>()
                    .into(),
            );
        }
        serde_json::Value::Object(o)
    }

    /// What apply() touches, in order (EX-BMK-003..005).
    pub fn apply_steps(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if self.current_page {
            v.push("Go to the saved page");
        }
        if self.data && !self.selected_visuals_only {
            v.push("Report filters");
        }
        v.push("Report objects");
        if self.data {
            v.push("Page filters");
        }
        v.push(
            "Per visual: presentation, field parameters, sort, drill, filters, expansion, objects",
        );
        if self.display {
            v.push("Per visual: hidden state");
        }
        v.push("Highlights, then group visibility");
        v.push("Clear filters the bookmark doesn't know");
        v.push("Re-sync synced slicers");
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn z_midpoint_between_neighbours() {
        let mut l = Layers::sample();
        let mid = (l.items[0].z + l.items[1].z) / 2.0;
        let j = l.bring_forward(2);
        assert_eq!(j, 1);
        assert_eq!(l.items[1].z, mid);
    }

    #[test]
    fn z_normalize_when_gap_under_min() {
        let mut l = Layers {
            items: vec![
                Item {
                    name: "a".into(),
                    z: 1002.0,
                    hidden: false,
                    parent_hidden: false,
                },
                Item {
                    name: "b".into(),
                    z: 1000.0,
                    hidden: false,
                    parent_hidden: false,
                },
                Item {
                    name: "c".into(),
                    z: 500.0,
                    hidden: false,
                    parent_hidden: false,
                },
            ],
        };
        let j = l.bring_forward(2);
        assert_eq!(j, 1);
        assert!((l.items[0].z - 3000.0).abs() < f64::EPSILON);
        assert!((l.items[1].z - 2500.0).abs() < f64::EPSILON);
        assert!((l.items[2].z - 2000.0).abs() < f64::EPSILON);
    }

    #[test]
    fn undo_depth_10() {
        let mut u: Undo<i32> = Undo::default();
        for k in 0..11 {
            u.record(&k);
        }
        assert_eq!(u.undo.len(), 10);
        assert_eq!(u.undo[0], 1);
    }

    #[test]
    fn unsync_also_unhides() {
        let mut s = SyncMatrix::sample();
        s.set_sync(1, true);
        s.set_visible(1, false);
        s.set_sync(1, false);
        assert!(!s.rows[1].synced);
        assert!(s.rows[1].visible);
    }

    #[test]
    fn unique_group_name_increments() {
        assert_eq!(unique_group_name("Region", &["Region1"]), "Region2");
        assert_eq!(unique_group_name("", &["Group1"]), "Group2");
    }

    #[test]
    fn relative_dates_and_limits() {
        let today = days_from_civil(2026, 12, 6);
        let (a, b) = last_days_range(today, Unit::Day, 7, false);
        assert_eq!(fmt_day(a), "2026-11-29");
        assert_eq!(fmt_day(b), "2026-12-05");
        assert_eq!(fmt_day(week_start(today)), "2026-12-06");
        assert_eq!(duration_max(Qualifier::Current, Unit::Day), 1);
        assert_eq!(duration_max(Qualifier::Last, Unit::Year), 100);
        assert_eq!(duration_max(Qualifier::Last, Unit::Month), 1000);
        assert_eq!(duration_max(Qualifier::Last, Unit::Day), 10000);
        assert_eq!(
            relative_expression(Qualifier::Current, Unit::Month, 1, false),
            "Compare(Equal, D, DateSpan(Month, Now()))"
        );
    }

    #[test]
    fn bookmark_suppress_flags() {
        let bo = BookmarkOptions {
            data: false,
            display: true,
            current_page: false,
            selected_visuals_only: true,
        };
        let j = bo.to_json(&["v1"]);
        assert_eq!(j["suppressData"], true);
        assert_eq!(j["suppressActiveSection"], true);
        assert!(j.get("suppressDisplay").is_none());
        assert_eq!(j["targetVisualNames"][0], "v1");
        assert!(!bo.apply_steps().is_empty());
    }

    #[test]
    fn tab_order_by_position_step_5() {
        assert_eq!(
            order_by_position(&[(0.0, 100.0), (50.0, 0.0), (0.0, 0.0)]),
            vec![10.0, 5.0, 0.0]
        );
    }

    #[test]
    fn copied_slicer_shifts_past_overlapping() {
        let cp = clone_position(
            [20.0, 20.0, 200.0, 80.0],
            &[[20.0, 20.0, 1.0, 1.0], [30.0, 30.0, 1.0, 1.0]],
            (1280.0, 720.0),
        );
        assert_eq!(cp[0], 40.0);
        assert_eq!(cp[1], 40.0);
    }
}
