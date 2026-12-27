//! Relative date and time conditions: `RelativeDate` / `RelativeTime`
//! filter cards and relative slicers ("Last 3 months", "This year",
//! "Next 2 hours").
//!
//! # Semantic-query encoding
//!
//! A relative condition is a `Between` (or comparison) whose bounds are
//! date expressions instead of literals:
//!
//! - `Now: {}`: the current local date and time (the session clock,
//!   `--now` in the CLI);
//! - `DateAdd: {Expression, Amount, TimeUnit}`: a moment plus `Amount`
//!   units (clamping month-end days on `Month`/`Year`/`Decade`);
//! - `DateSpan: {Expression, TimeUnit}`: the whole unit (day, Sunday-based
//!   week, month, year, …) containing a moment;
//! - `ScopedEval: {Expression, Scope}`: `Min` / `Max` anchor over a column
//!   in the model snapshot.
//!
//! `TimeUnit` codes: 0 day, 1 week, 2 month, 3 year, 4 decade, 5 second,
//! 6 minute, 7 hour. A span used as a lower bound starts at the span's
//! start and as an upper bound ends (exclusive) at its end, so
//! `Between(Date, DateSpan(Day, Now - 9 days), DateSpan(Day, Now))` keeps
//! the last ten days including all of today. [`resolve`] rewrites such
//! bounds into `datetime'…'` literals for a given "now".

use chrono::{Datelike, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use pbi_engine::{EngineSnapshot, Value};
use pbi_model::{ComparisonKind, Condition, FieldExpr, Literal, LiteralValue, Model};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

/// Semantic-query `TimeUnit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimeUnit {
    Day,
    Week,
    Month,
    Year,
    Decade,
    Second,
    Minute,
    Hour,
}

impl TimeUnit {
    /// The unit of a `TimeUnit` code.
    #[must_use]
    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            0 => Self::Day,
            1 => Self::Week,
            2 => Self::Month,
            3 => Self::Year,
            4 => Self::Decade,
            5 => Self::Second,
            6 => Self::Minute,
            7 => Self::Hour,
            _ => return None,
        })
    }

    /// The `TimeUnit` code.
    #[must_use]
    pub fn code(self) -> i64 {
        match self {
            Self::Day => 0,
            Self::Week => 1,
            Self::Month => 2,
            Self::Year => 3,
            Self::Decade => 4,
            Self::Second => 5,
            Self::Minute => 6,
            Self::Hour => 7,
        }
    }
}

/// Last, next or this period (`data.relativeRange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RelativeAnchor {
    #[default]
    Last,
    Next,
    This,
}

impl RelativeAnchor {
    /// From the slicer's `relativeRange` text (`Last`, `Next`, `This`).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "last" => Some(Self::Last),
            "next" => Some(Self::Next),
            "this" => Some(Self::This),
            _ => None,
        }
    }

    /// `Last`, `Next`, `This`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Last => "Last",
            Self::Next => "Next",
            Self::This => "This",
        }
    }
}

/// The period of a relative setting (`data.relativePeriod`, or
/// `relativeTimePeriod` for minutes and hours).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RelativePeriod {
    Minutes,
    Hours,
    #[default]
    Days,
    Weeks,
    CalendarWeeks,
    Months,
    CalendarMonths,
    Years,
    CalendarYears,
}

impl RelativePeriod {
    /// Every period, in the order of Desktop's list (time periods first).
    pub const ALL: [RelativePeriod; 9] = [
        Self::Minutes,
        Self::Hours,
        Self::Days,
        Self::Weeks,
        Self::CalendarWeeks,
        Self::Months,
        Self::CalendarMonths,
        Self::Years,
        Self::CalendarYears,
    ];

    /// From the slicer's `relativePeriod` text (`Days`, `CalendarWeeks`, …;
    /// `Weeks (Calendar)` is accepted too).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let key: String = text
            .chars()
            .filter(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_lowercase();
        Some(match key.as_str() {
            "minutes" | "minute" => Self::Minutes,
            "hours" | "hour" => Self::Hours,
            "days" | "day" => Self::Days,
            "weeks" | "week" => Self::Weeks,
            "calendarweeks" | "weekscalendar" => Self::CalendarWeeks,
            "months" | "month" => Self::Months,
            "calendarmonths" | "monthscalendar" => Self::CalendarMonths,
            "years" | "year" => Self::Years,
            "calendaryears" | "yearscalendar" => Self::CalendarYears,
            _ => return None,
        })
    }

    /// The label in Desktop's list (`Weeks (Calendar)`, …).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Minutes => "Minutes",
            Self::Hours => "Hours",
            Self::Days => "Days",
            Self::Weeks => "Weeks",
            Self::CalendarWeeks => "Weeks (Calendar)",
            Self::Months => "Months",
            Self::CalendarMonths => "Months (Calendar)",
            Self::Years => "Years",
            Self::CalendarYears => "Years (Calendar)",
        }
    }

    /// The unit and whether whole calendar units are meant.
    #[must_use]
    pub fn unit(self) -> (TimeUnit, bool) {
        match self {
            Self::Minutes => (TimeUnit::Minute, false),
            Self::Hours => (TimeUnit::Hour, false),
            Self::Days => (TimeUnit::Day, false),
            Self::Weeks => (TimeUnit::Week, false),
            Self::CalendarWeeks => (TimeUnit::Week, true),
            Self::Months => (TimeUnit::Month, false),
            Self::CalendarMonths => (TimeUnit::Month, true),
            Self::Years => (TimeUnit::Year, false),
            Self::CalendarYears => (TimeUnit::Year, true),
        }
    }

    /// Minutes and hours (relative time, not date).
    #[must_use]
    pub fn is_time(self) -> bool {
        matches!(self, Self::Minutes | Self::Hours)
    }

    fn of(unit: TimeUnit, calendar: bool) -> Option<Self> {
        Some(match (unit, calendar) {
            (TimeUnit::Minute, _) => Self::Minutes,
            (TimeUnit::Hour, _) => Self::Hours,
            (TimeUnit::Day, _) => Self::Days,
            (TimeUnit::Week, false) => Self::Weeks,
            (TimeUnit::Week, true) => Self::CalendarWeeks,
            (TimeUnit::Month, false) => Self::Months,
            (TimeUnit::Month, true) => Self::CalendarMonths,
            (TimeUnit::Year, false) => Self::Years,
            (TimeUnit::Year, true) => Self::CalendarYears,
            _ => return None,
        })
    }
}

/// A relative slicer or filter card setting: "Last 3 Months", "This Year", …
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelativeDateSpec {
    pub anchor: RelativeAnchor,
    /// Number of periods (ignored for `This`).
    pub duration: u32,
    pub period: RelativePeriod,
    /// Count today as one of the days (non-calendar periods only).
    pub include_today: bool,
}

impl Default for RelativeDateSpec {
    fn default() -> Self {
        Self {
            anchor: RelativeAnchor::Last,
            duration: 1,
            period: RelativePeriod::Days,
            include_today: true,
        }
    }
}

fn now_expr() -> Json {
    json!({ "Now": {} })
}

fn add(expr: Json, amount: i64, unit: TimeUnit) -> Json {
    json!({ "DateAdd": { "Expression": expr, "Amount": amount, "TimeUnit": unit.code() } })
}

fn span(expr: Json, unit: TimeUnit) -> Json {
    json!({ "DateSpan": { "Expression": expr, "TimeUnit": unit.code() } })
}

impl RelativeDateSpec {
    /// The same setting with the fields it ignores reset: `include_today`
    /// only matters for non-calendar date periods; `This` has no duration
    /// and no calendar variant.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        let (_, calendar) = self.period.unit();
        if calendar || self.period.is_time() || self.anchor == RelativeAnchor::This {
            self.include_today = true;
        }
        if self.anchor == RelativeAnchor::This {
            self.duration = 1;
            let (unit, _) = self.period.unit();
            self.period = RelativePeriod::of(unit, false).unwrap_or(self.period);
        }
        self.duration = self.duration.max(1);
        self
    }

    /// The `Between` (or `Equal` for `This`) condition Desktop writes for
    /// this setting on `field`.
    #[must_use]
    pub fn condition(&self, field: &FieldExpr) -> Condition {
        let n = i64::from(self.duration.max(1));
        let (unit, calendar) = self.period.unit();
        let day = TimeUnit::Day;
        let now = now_expr;
        let (lower, upper) = if self.period.is_time() {
            match self.anchor {
                RelativeAnchor::This => (span(now(), unit), span(now(), unit)),
                RelativeAnchor::Last => (add(now(), -n, unit), now()),
                RelativeAnchor::Next => (now(), add(now(), n, unit)),
            }
        } else {
            match (self.anchor, calendar, self.include_today) {
                (RelativeAnchor::This, ..) => (span(now(), unit), span(now(), unit)),
                (RelativeAnchor::Last, true, _) => (
                    span(add(now(), -n, unit), unit),
                    span(add(now(), -1, unit), unit),
                ),
                (RelativeAnchor::Last, false, true) => (
                    span(add(add(now(), 1, day), -n, unit), day),
                    span(now(), day),
                ),
                (RelativeAnchor::Last, false, false) => (
                    span(add(add(add(now(), -1, day), 1, day), -n, unit), day),
                    span(add(now(), -1, day), day),
                ),
                (RelativeAnchor::Next, true, _) => (
                    span(add(now(), 1, unit), unit),
                    span(add(now(), n, unit), unit),
                ),
                (RelativeAnchor::Next, false, true) => (
                    span(now(), day),
                    span(add(add(now(), -1, day), n, unit), day),
                ),
                (RelativeAnchor::Next, false, false) => (
                    span(add(now(), 1, day), day),
                    span(add(now(), n, unit), day),
                ),
            }
        };
        Condition::Between {
            expr: field.clone(),
            lower: FieldExpr::Unknown(lower),
            upper: FieldExpr::Unknown(upper),
        }
    }
}

/// Nesting cap for date expressions read from files.
const MAX_DEPTH: usize = 32;

fn amount(add: &Json) -> Option<i64> {
    let a = add.get("Amount")?;
    a.as_i64().or_else(|| {
        a.as_f64()
            .filter(|f| f.is_finite() && f.abs() < 1e12)
            .map(|f| f.trunc() as i64)
    })
}

/// `true` if the expression is a relative date expression (`Now`,
/// `DateAdd`, `DateSpan`, or `ScopedEval`).
#[must_use]
pub fn is_relative_expr(f: &FieldExpr) -> bool {
    matches!(
        f,
        FieldExpr::Unknown(j)
            if ["Now", "DateAdd", "DateSpan", "ScopedEval"]
                .iter()
                .any(|k| j.get(k).is_some())
    )
}

/// `true` if the condition has a relative bound.
#[must_use]
pub fn is_relative(condition: &Condition) -> bool {
    let mut found = false;
    condition.visit_fields(&mut |f| found |= is_relative_expr(f));
    found
}

/// A moment or a whole unit of time.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moment {
    Point(NaiveDateTime),
    /// `[start, end)`.
    Span(NaiveDateTime, NaiveDateTime),
}

impl Moment {
    fn start(self) -> NaiveDateTime {
        match self {
            Moment::Point(t) | Moment::Span(t, _) => t,
        }
    }
}

const OUT_OF_RANGE: &str = "the relative date is out of range";

/// Optional model + snapshot context for resolving `ScopedEval(Min/Max)`
/// anchors.
#[derive(Clone, Copy)]
struct AnchorContext<'a> {
    model: &'a Model,
    snapshot: &'a EngineSnapshot,
}

fn eval_scoped_anchor(se: &Json, ctx: Option<AnchorContext<'_>>) -> Result<NaiveDateTime, String> {
    let ctx = ctx.ok_or_else(|| {
        "ScopedEval relative date anchor requires an active data snapshot".to_owned()
    })?;
    let expr = se.get("Expression").unwrap_or(&Json::Null);
    let col = expr
        .get("Column")
        .ok_or_else(|| "ScopedEval anchor must reference a column".to_owned())?;
    let prop = col
        .get("Property")
        .and_then(Json::as_str)
        .ok_or_else(|| "ScopedEval column has no Property".to_owned())?;
    let source_ref = col
        .get("Expression")
        .and_then(|e| e.get("SourceRef"))
        .ok_or_else(|| "ScopedEval column has no SourceRef".to_owned())?;
    let entity = source_ref
        .get("Entity")
        .or_else(|| source_ref.get("Source"))
        .and_then(Json::as_str)
        .ok_or_else(|| "ScopedEval column has no Entity".to_owned())?;
    let table = ctx
        .model
        .table(entity)
        .ok_or_else(|| format!("table '{entity}' is not in the model"))?;
    let column = table
        .column(prop)
        .ok_or_else(|| format!("column '{entity}.{prop}' is not in the model"))?;
    let stats = ctx
        .snapshot
        .column_stats(&table.name, &column.name)
        .map_err(|e| e.to_string())?;
    let is_min = se
        .get("Scope")
        .and_then(Json::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("min"))
        || se.get("Scope").and_then(Json::as_i64) == Some(0);
    let val = if is_min { &stats.min } else { &stats.max };
    match val {
        Value::DateTime(us) => chrono::DateTime::from_timestamp_micros(*us)
            .map(|dt| dt.naive_utc())
            .ok_or_else(|| OUT_OF_RANGE.to_owned()),
        _ => Err(format!(
            "ScopedEval anchor column '{entity}.{prop}' has no date values"
        )),
    }
}

fn eval(
    j: &Json,
    now: NaiveDateTime,
    ctx: Option<AnchorContext<'_>>,
    depth: usize,
) -> Result<Moment, String> {
    if depth > MAX_DEPTH {
        return Err("the relative date expression is nested too deeply".into());
    }
    if j.get("Now").is_some() {
        return Ok(Moment::Point(now));
    }
    if let Some(se) = j.get("ScopedEval") {
        return eval_scoped_anchor(se, ctx).map(Moment::Point);
    }
    if let Some(a) = j.get("DateAdd") {
        let inner = eval(
            a.get("Expression").unwrap_or(&Json::Null),
            now,
            ctx,
            depth + 1,
        )?;
        let n = amount(a).ok_or("DateAdd has no amount")?;
        let unit = unit_of(a)?;
        return add_units(inner.start(), n, unit)
            .map(Moment::Point)
            .ok_or_else(|| OUT_OF_RANGE.into());
    }
    if let Some(s) = j.get("DateSpan") {
        let inner = eval(
            s.get("Expression").unwrap_or(&Json::Null),
            now,
            ctx,
            depth + 1,
        )?;
        let unit = unit_of(s)?;
        let start = truncate(inner.start(), unit).ok_or(OUT_OF_RANGE)?;
        let end = add_units(start, 1, unit).ok_or(OUT_OF_RANGE)?;
        return Ok(Moment::Span(start, end));
    }
    if let Some(value) = j
        .get("Literal")
        .and_then(|l| l.get("Value"))
        .and_then(Json::as_str)
        && let Ok(LiteralValue::DateTime(iso)) = LiteralValue::parse(value)
        && let Some(t) = parse_iso(&iso)
    {
        return Ok(Moment::Point(t));
    }
    Err("unsupported date expression in a relative filter".into())
}

fn unit_of(j: &Json) -> Result<TimeUnit, String> {
    j.get("TimeUnit")
        .and_then(Json::as_i64)
        .and_then(TimeUnit::from_code)
        .ok_or_else(|| "unknown TimeUnit in a relative filter".into())
}

fn parse_iso(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim().trim_end_matches(['Z', 'z']);
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_time(NaiveTime::MIN).into())
        })
}

fn add_months(t: NaiveDateTime, months: i64) -> Option<NaiveDateTime> {
    let m = Months::new(u32::try_from(months.unsigned_abs()).ok()?);
    if months >= 0 {
        t.checked_add_months(m)
    } else {
        t.checked_sub_months(m)
    }
}

fn add_units(t: NaiveDateTime, n: i64, unit: TimeUnit) -> Option<NaiveDateTime> {
    let delta = |d: Option<TimeDelta>| d.and_then(|d| t.checked_add_signed(d));
    match unit {
        TimeUnit::Day => delta(TimeDelta::try_days(n)),
        TimeUnit::Week => delta(TimeDelta::try_weeks(n)),
        TimeUnit::Month => add_months(t, n),
        TimeUnit::Year => add_months(t, n.checked_mul(12)?),
        TimeUnit::Decade => add_months(t, n.checked_mul(120)?),
        TimeUnit::Second => delta(TimeDelta::try_seconds(n)),
        TimeUnit::Minute => delta(TimeDelta::try_minutes(n)),
        TimeUnit::Hour => delta(TimeDelta::try_hours(n)),
    }
}

/// The start of the unit containing `t` (weeks start on Sunday).
fn truncate(t: NaiveDateTime, unit: TimeUnit) -> Option<NaiveDateTime> {
    let d = t.date();
    let midnight = |d: NaiveDate| d.and_time(NaiveTime::MIN);
    Some(match unit {
        TimeUnit::Day => midnight(d),
        TimeUnit::Week => midnight(d.checked_sub_signed(TimeDelta::try_days(i64::from(
            d.weekday().num_days_from_sunday(),
        ))?)?),
        TimeUnit::Month => midnight(d.with_day(1)?),
        TimeUnit::Year => midnight(NaiveDate::from_ymd_opt(d.year(), 1, 1)?),
        TimeUnit::Decade => midnight(NaiveDate::from_ymd_opt(
            d.year() - d.year().rem_euclid(10),
            1,
            1,
        )?),
        TimeUnit::Hour => d.and_hms_opt(t.hour(), 0, 0)?,
        TimeUnit::Minute => d.and_hms_opt(t.hour(), t.minute(), 0)?,
        TimeUnit::Second => d.and_hms_opt(t.hour(), t.minute(), t.second())?,
    })
}

fn literal(t: NaiveDateTime) -> FieldExpr {
    FieldExpr::Literal(Literal::datetime(
        &t.format("%Y-%m-%dT%H:%M:%S").to_string(),
    ))
}

fn cmp(kind: ComparisonKind, left: &FieldExpr, t: NaiveDateTime) -> Condition {
    Condition::Comparison {
        kind,
        left: left.clone(),
        right: literal(t),
    }
}

fn and(a: Condition, b: Condition) -> Condition {
    Condition::And(Box::new(a), Box::new(b))
}

fn bound(
    f: &FieldExpr,
    now: NaiveDateTime,
    ctx: Option<AnchorContext<'_>>,
) -> Result<Option<Moment>, String> {
    match f {
        FieldExpr::Unknown(j) if is_relative_expr(f) => eval(j, now, ctx, 0).map(Some),
        _ => Ok(None),
    }
}

/// Rewrites the relative bounds of `condition` into literals for `now`
/// (see the module docs): a span lower bound becomes `>= start`, a span
/// upper bound `< end`.
///
/// # Errors
/// A user-facing reason for an unsupported or out-of-range expression.
pub fn resolve(condition: &Condition, now: NaiveDateTime) -> Result<Condition, String> {
    resolve_inner(condition, now, None)
}

/// Like [`resolve`], also resolving `ScopedEval(Min/Max)` anchors against
/// `model` and `snapshot`.
///
/// # Errors
/// A user-facing reason for an unsupported or out-of-range expression.
pub fn resolve_with_snapshot(
    condition: &Condition,
    now: NaiveDateTime,
    model: &Model,
    snapshot: &EngineSnapshot,
) -> Result<Condition, String> {
    resolve_inner(condition, now, Some(AnchorContext { model, snapshot }))
}

fn resolve_inner(
    condition: &Condition,
    now: NaiveDateTime,
    ctx: Option<AnchorContext<'_>>,
) -> Result<Condition, String> {
    use ComparisonKind::{
        Equal, GreaterThan, GreaterThanOrEqual as Ge, LessThan as Lt, LessThanOrEqual,
    };
    Ok(match condition {
        Condition::And(a, b) => and(resolve_inner(a, now, ctx)?, resolve_inner(b, now, ctx)?),
        Condition::Or(a, b) => Condition::Or(
            Box::new(resolve_inner(a, now, ctx)?),
            Box::new(resolve_inner(b, now, ctx)?),
        ),
        Condition::Not(c) => Condition::Not(Box::new(resolve_inner(c, now, ctx)?)),
        Condition::Between { expr, lower, upper } => {
            match (bound(lower, now, ctx)?, bound(upper, now, ctx)?) {
                (None, None) => condition.clone(),
                (lo, hi) => {
                    let lower = match lo {
                        Some(m) => cmp(Ge, expr, m.start()),
                        None => Condition::Comparison {
                            kind: Ge,
                            left: expr.clone(),
                            right: lower.clone(),
                        },
                    };
                    let upper = match hi {
                        Some(Moment::Span(_, end)) => cmp(Lt, expr, end),
                        Some(Moment::Point(t)) => cmp(LessThanOrEqual, expr, t),
                        None => Condition::Comparison {
                            kind: LessThanOrEqual,
                            left: expr.clone(),
                            right: upper.clone(),
                        },
                    };
                    and(lower, upper)
                }
            }
        }
        Condition::Comparison { kind, left, right } => match bound(right, now, ctx)? {
            None => condition.clone(),
            Some(Moment::Point(t)) => cmp(*kind, left, t),
            Some(Moment::Span(start, end)) => match kind {
                GreaterThan => cmp(Ge, left, end),
                Ge => cmp(Ge, left, start),
                Lt => cmp(Lt, left, start),
                LessThanOrEqual => cmp(Lt, left, end),
                Equal => and(cmp(Ge, left, start), cmp(Lt, left, end)),
            },
        },
        other => other.clone(),
    })
}

/// The `[start, end)` range a relative condition keeps for `now` (both
/// bounds needed); `None` when it is not a relative `Between`.
#[must_use]
pub fn range_of(
    condition: &Condition,
    now: NaiveDateTime,
) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let Condition::Between { lower, upper, .. } = condition else {
        return None;
    };
    let lo = bound(lower, now, None).ok()??;
    let hi = bound(upper, now, None).ok()??;
    let end = match hi {
        Moment::Span(_, end) => end,
        Moment::Point(t) => t,
    };
    Some((lo.start(), end))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn at(y: i32, m: u32, d: u32, h: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .and_then(|d| d.and_hms_opt(h, 30, 0))
            .unwrap()
    }

    #[test]
    fn resolves_last_days_with_and_without_today() {
        let field = FieldExpr::column("Date", "Date");
        let now = at(2026, 12, 6, 14); // Sunday 2026-12-06

        // F-02: Last 3 Days, includeToday=true
        let spec = RelativeDateSpec {
            anchor: RelativeAnchor::Last,
            duration: 3,
            period: RelativePeriod::Days,
            include_today: true,
        };
        let (lo, hi) = range_of(&spec.condition(&field), now).unwrap();
        assert_eq!(
            lo,
            NaiveDate::from_ymd_opt(2026, 12, 4)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );
        assert_eq!(
            hi,
            NaiveDate::from_ymd_opt(2026, 12, 7)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );

        // F-03 / F-06: Last 7 Days, includeToday=false -> 2026-11-29 .. 2026-12-06 (half-open)
        let spec = RelativeDateSpec {
            anchor: RelativeAnchor::Last,
            duration: 7,
            period: RelativePeriod::Days,
            include_today: false,
        };
        let (lo, hi) = range_of(&spec.condition(&field), now).unwrap();
        assert_eq!(
            lo,
            NaiveDate::from_ymd_opt(2026, 11, 29)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );
        assert_eq!(
            hi,
            NaiveDate::from_ymd_opt(2026, 12, 6)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );
    }

    #[test]
    fn resolves_calendar_weeks_months_and_month_end_clamping() {
        let field = FieldExpr::column("Date", "Date");
        // F-07: Wednesday 2026-12-09 -> Sunday week start is 2026-12-06
        let wed = at(2026, 12, 9, 10);
        let spec = RelativeDateSpec {
            anchor: RelativeAnchor::This,
            duration: 1,
            period: RelativePeriod::CalendarWeeks,
            include_today: true,
        };
        // This Week
        let this_week = RelativeDateSpec {
            period: RelativePeriod::Weeks,
            ..spec
        };
        let (lo, hi) = range_of(&this_week.condition(&field), wed).unwrap();
        assert_eq!(
            lo,
            NaiveDate::from_ymd_opt(2026, 12, 6)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );
        assert_eq!(
            hi,
            NaiveDate::from_ymd_opt(2026, 12, 13)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );

        // F-04: Last 2 CalendarMonths from Jan 31, 2026 -> Nov 1, 2025 .. Jan 1, 2026
        let jan31 = at(2026, 1, 31, 9);
        let cal_months = RelativeDateSpec {
            anchor: RelativeAnchor::Last,
            duration: 2,
            period: RelativePeriod::CalendarMonths,
            include_today: true,
        };
        let (lo, hi) = range_of(&cal_months.condition(&field), jan31).unwrap();
        assert_eq!(
            lo,
            NaiveDate::from_ymd_opt(2025, 11, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );
        assert_eq!(
            hi,
            NaiveDate::from_ymd_opt(2026, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        );

        // Non-calendar Last 1 Month from Mar 31 -> clamps Feb 28 (non-leap)
        let mar31 = at(2026, 3, 31, 9);
        let rolled = add_units(mar31, -1, TimeUnit::Month).unwrap();
        assert_eq!(rolled.date(), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }

    #[test]
    fn resolves_relative_time_minutes_and_hours() {
        let field = FieldExpr::column("Events", "At");
        let now = at(2026, 12, 6, 14);
        // F-05: Next 30 Minutes
        let spec = RelativeDateSpec {
            anchor: RelativeAnchor::Next,
            duration: 30,
            period: RelativePeriod::Minutes,
            include_today: true,
        };
        let (lo, hi) = range_of(&spec.condition(&field), now).unwrap();
        assert_eq!(lo, now);
        assert_eq!(
            hi,
            NaiveDate::from_ymd_opt(2026, 12, 6)
                .unwrap()
                .and_hms_opt(15, 0, 0)
                .unwrap()
        );
    }
}
