//! Type conversion system: culture-aware text parsing, OLE-automation serial
//! dates (what M's `Date.From(number)` uses, and what the Google Sheets connector
//! relies on for DATE / TIME / DATE_TIME number formats), header promotion and
//! automatic type detection.

use crate::connect::value::{CellError, Column, DataType, Schema, Table, Value};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// Culture used to read text values. Only the two cultures the request calls out
/// are built in; others can be added by extending this enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Culture {
    EnUs,
    PtBr,
}

impl Culture {
    pub fn decimal_sep(&self) -> char {
        match self {
            Culture::EnUs => '.',
            Culture::PtBr => ',',
        }
    }
    pub fn group_sep(&self) -> char {
        match self {
            Culture::EnUs => ',',
            Culture::PtBr => '.',
        }
    }
    pub fn from_name(s: &str) -> Culture {
        match s.to_ascii_lowercase().as_str() {
            "pt-br" | "pt_br" | "pt" => Culture::PtBr,
            _ => Culture::EnUs,
        }
    }
}

fn ole_epoch() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(1899, 12, 30)
        .unwrap_or(NaiveDate::MIN)
        .and_hms_opt(0, 0, 0)
        .unwrap_or_default()
}

/// OLE automation date (days since 1899-12-30, fraction = time of day) -> datetime.
pub fn serial_to_datetime(serial: f64) -> Option<NaiveDateTime> {
    if !serial.is_finite() || serial.abs() > 2_958_465.0 {
        return None;
    }
    let ms = (serial * 86_400_000.0).round() as i64;
    ole_epoch().checked_add_signed(Duration::milliseconds(ms))
}
pub fn serial_to_date(serial: f64) -> Option<NaiveDate> {
    serial_to_datetime(serial.floor()).map(|d| d.date())
}
pub fn serial_to_time(serial: f64) -> Option<NaiveTime> {
    let frac = serial - serial.floor();
    let secs = (frac * 86_400.0).round() as u32 % 86_400;
    NaiveTime::from_num_seconds_from_midnight_opt(secs, 0)
}
pub fn datetime_to_serial(dt: NaiveDateTime) -> f64 {
    let d = dt - ole_epoch();
    d.num_milliseconds() as f64 / 86_400_000.0
}

/// Parse a number written in the given culture, accepting group separators,
/// percentages ("12,5%" -> 0.125) and a leading currency symbol.
pub fn parse_number(s: &str, culture: Culture) -> Option<f64> {
    let mut t = s.trim().to_string();
    if t.is_empty() {
        return None;
    }
    let mut pct = false;
    if t.ends_with('%') {
        pct = true;
        t.pop();
    }
    for sym in ["R$", "US$", "$", "€", "£"] {
        if let Some(rest) = t.strip_prefix(sym) {
            t = rest.trim().to_string();
        }
    }
    let neg_paren = t.starts_with('(') && t.ends_with(')');
    if neg_paren {
        t = t[1..t.len() - 1].to_string();
    }
    let g = culture.group_sep();
    let d = culture.decimal_sep();
    // Reject strings whose group separators are not in 3-digit groups (e.g. "1.2" in pt-BR is 1,2? no: "1.2" is invalid grouping).
    let int_part = t.split(d).next().unwrap_or("");
    if int_part.contains(g) {
        let groups: Vec<&str> = int_part.trim_start_matches(['-', '+']).split(g).collect();
        if groups.len() > 1
            && (groups[0].is_empty()
                || groups[0].len() > 3
                || groups[1..].iter().any(|x| x.len() != 3))
        {
            return None;
        }
    }
    let normalized: String = t
        .chars()
        .filter(|c| *c != g && *c != ' ' && *c != '\u{a0}')
        .map(|c| if c == d { '.' } else { c })
        .collect();
    if !normalized
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
    {
        return None;
    }
    let mut v: f64 = normalized.parse().ok()?;
    if neg_paren {
        v = -v;
    }
    if pct {
        v /= 100.0;
    }
    Some(v)
}

pub fn parse_date(s: &str, culture: Culture) -> Option<NaiveDate> {
    let s = s.trim();
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    let fmts: &[&str] = match culture {
        Culture::PtBr => &["%d/%m/%Y", "%d/%m/%y", "%d-%m-%Y", "%d.%m.%Y"],
        Culture::EnUs => &["%m/%d/%Y", "%m/%d/%y", "%m-%d-%Y"],
    };
    fmts.iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

pub fn parse_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim();
    [
        "%H:%M:%S%.f",
        "%H:%M:%S",
        "%H:%M",
        "%I:%M:%S %p",
        "%I:%M %p",
    ]
    .iter()
    .find_map(|f| NaiveTime::parse_from_str(s, f).ok())
}

pub fn parse_datetime(s: &str, culture: Culture) -> Option<NaiveDateTime> {
    let s = s.trim();
    for f in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(d) = NaiveDateTime::parse_from_str(s, f) {
            return Some(d);
        }
    }
    let (dpart, tpart) = s.split_once(' ')?;
    Some(parse_date(dpart, culture)?.and_time(parse_time(tpart)?))
}

pub fn parse_logical(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "verdadeiro" => Some(true),
        "false" | "falso" => Some(false),
        _ => None,
    }
}

fn conv_error(v: &Value, t: DataType) -> Value {
    Value::Error(Box::new(CellError {
        reason: "DataFormat.Error".into(),
        message: format!("We couldn't convert to {}: {}", t.name(), v),
    }))
}

/// Convert one value to a target type (Table.TransformColumnTypes semantics:
/// null stays null, failures become cell errors rather than table failures).
pub fn convert(v: &Value, t: DataType, culture: Culture) -> Value {
    if v.is_null() || matches!(v, Value::Error(_)) || t == DataType::Any {
        return v.clone();
    }
    let out = match (v, t) {
        (Value::Text(s), _) if s.is_empty() && t != DataType::Text => Some(Value::Null),
        (_, DataType::Text) => Some(Value::Text(match v {
            Value::Number(n) => {
                let s = format!("{}", Value::Number(*n));
                if culture == Culture::PtBr {
                    s.replace('.', ",")
                } else {
                    s
                }
            }
            other => other.to_string(),
        })),
        (Value::Text(s), DataType::Number) => parse_number(s, culture).map(Value::Number),
        (Value::Text(s), DataType::Decimal) => {
            parse_number(s, culture).map(|n| Value::Decimal(format!("{n}")))
        }
        (Value::Text(s), DataType::Int64) => parse_number(s, culture)
            .filter(|n| n.fract() == 0.0)
            .map(|n| Value::Int64(n as i64)),
        (Value::Text(s), DataType::Logical) => parse_logical(s).map(Value::Logical),
        (Value::Text(s), DataType::Date) => parse_date(s, culture)
            .or_else(|| parse_datetime(s, culture).map(|d| d.date()))
            .map(Value::Date),
        (Value::Text(s), DataType::Time) => parse_time(s).map(Value::Time),
        (Value::Text(s), DataType::DateTime) => parse_datetime(s, culture)
            .or_else(|| parse_date(s, culture).and_then(|d| d.and_hms_opt(0, 0, 0)))
            .map(Value::DateTime),
        (Value::Int64(i), DataType::Number) => Some(Value::Number(*i as f64)),
        (Value::Int64(i), DataType::Decimal) => Some(Value::Decimal(i.to_string())),
        (Value::Number(n), DataType::Int64) => Some(Value::Int64(n.round() as i64)),
        (Value::Number(n), DataType::Decimal) => Some(Value::Decimal(format!("{n}"))),
        (Value::Decimal(d), DataType::Number) => d.parse().ok().map(Value::Number),
        (Value::Decimal(d), DataType::Int64) => d
            .parse::<f64>()
            .ok()
            .map(|n| Value::Int64(n.round() as i64)),
        (Value::Number(n), DataType::Date) => serial_to_date(*n).map(Value::Date),
        (Value::Number(n), DataType::DateTime) => serial_to_datetime(*n).map(Value::DateTime),
        (Value::Number(n), DataType::Time) => serial_to_time(*n).map(Value::Time),
        (Value::Number(n), DataType::Logical) => Some(Value::Logical(*n != 0.0)),
        (Value::Logical(b), DataType::Number) => Some(Value::Number(if *b { 1.0 } else { 0.0 })),
        (Value::DateTime(d), DataType::Date) => Some(Value::Date(d.date())),
        (Value::DateTime(d), DataType::Time) => Some(Value::Time(d.time())),
        (Value::Date(d), DataType::DateTime) => d.and_hms_opt(0, 0, 0).map(Value::DateTime),
        (Value::DateTime(d), DataType::Number) => Some(Value::Number(datetime_to_serial(*d))),
        (a, b) if a.data_type() == b => Some(a.clone()),
        _ => None,
    };
    out.unwrap_or_else(|| conv_error(v, t))
}

/// Number of leading rows inspected by automatic type detection. Power BI's
/// default "detect types based on first 200 rows" is a documented Options
/// setting; the exact UI algorithm is an open question (see MECHANICS.md).
pub const TYPE_DETECTION_SAMPLE_ROWS: usize = 200;

/// Infer the narrowest type that every non-empty sampled value converts to.
pub fn detect_column_type(values: &[&Value], culture: Culture) -> DataType {
    let sample: Vec<&&Value> = values
        .iter()
        .filter(|v| {
            !v.is_null()
                && !matches!(v, Value::Text(s) if s.trim().is_empty())
                && !matches!(v, Value::Error(_))
        })
        .take(TYPE_DETECTION_SAMPLE_ROWS)
        .collect();
    if sample.is_empty() {
        return DataType::Any;
    }
    let first_native = sample[0].data_type();
    if first_native != DataType::Text && sample.iter().all(|v| v.data_type() == first_native) {
        if first_native == DataType::Number
            && sample.iter().all(|v| {
                v.as_f64()
                    .map(|n| n.fract() == 0.0 && n.abs() < 9.0e15)
                    .unwrap_or(false)
            })
        {
            return DataType::Int64;
        }
        if first_native == DataType::DateTime
            && sample.iter().all(
                |v| matches!(v, Value::DateTime(d) if d.time().num_seconds_from_midnight() == 0),
            )
        {
            return DataType::Date;
        }
        return first_native;
    }
    let candidates = [
        DataType::Logical,
        DataType::Int64,
        DataType::Number,
        DataType::Date,
        DataType::DateTime,
        DataType::Time,
    ];
    for t in candidates {
        if sample
            .iter()
            .all(|v| !matches!(convert(v, t, culture), Value::Error(_)))
        {
            // Text that looks like an integer but has leading zeros (IDs, zip codes) stays text.
            if matches!(t, DataType::Int64 | DataType::Number)
                && sample.iter().any(|v| matches!(v, Value::Text(s) if s.len() > 1 && s.starts_with('0') && !s.starts_with("0,") && !s.starts_with("0.")))
            {
                return DataType::Text;
            }
            return t;
        }
    }
    if sample.iter().all(|v| v.data_type() == DataType::Text) {
        DataType::Text
    } else {
        DataType::Any
    }
}

/// `Table.PromoteHeaders`: first row becomes column names (deduplicated with
/// ".1", ".2" suffixes; empty names become "ColumnN").
pub fn promote_headers(t: &Table) -> Table {
    promote_headers_owned(t.clone())
}

pub fn promote_headers_owned(mut t: Table) -> Table {
    if t.rows.is_empty() {
        return t;
    }
    let mut used = std::collections::HashMap::<String, usize>::new();
    let columns: Vec<Column> = t.rows[0]
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut name = match v {
                Value::Null => String::new(),
                other => other.to_string(),
            };
            if name.trim().is_empty() {
                name = format!("Column{}", i + 1);
            }
            let n = used.entry(name.clone()).or_insert(0);
            let final_name = if *n == 0 {
                name.clone()
            } else {
                format!("{name}.{n}")
            };
            *n += 1;
            Column::new(final_name, DataType::Any)
        })
        .collect();
    t.rows.remove(0);
    Table::new(Schema::new(columns), t.rows)
}

/// Heuristic header detection: row 0 is a header when it is all text and some
/// column below it detects as a non-text type, or row 0 is unique text while the body repeats.
pub fn looks_like_header(t: &Table, culture: Culture) -> bool {
    if t.rows.len() < 2 {
        return false;
    }
    let first = &t.rows[0];
    if !first
        .iter()
        .all(|v| matches!(v, Value::Text(s) if !s.trim().is_empty()))
    {
        return false;
    }
    for c in 0..t.column_count() {
        let body: Vec<&Value> = t.rows[1..]
            .iter()
            .take(TYPE_DETECTION_SAMPLE_ROWS)
            .map(|r| &r[c])
            .collect();
        let dt = detect_column_type(&body, culture);
        if dt != DataType::Text && dt != DataType::Any {
            return true;
        }
    }
    false
}

/// Apply detected types to every column (the "Changed Type" step).
pub fn apply_detected_types(t: &Table, culture: Culture) -> Table {
    apply_detected_types_owned(t.clone(), culture)
}

/// In-place variant (no copy of the table; only the 200-row sample is inspected).
pub fn apply_detected_types_owned(mut out: Table, culture: Culture) -> Table {
    for c in 0..out.column_count() {
        let col: Vec<&Value> = out
            .rows
            .iter()
            .map(|r| &r[c])
            .filter(|v| !v.is_null() && !matches!(v, Value::Text(s) if s.trim().is_empty()))
            .take(TYPE_DETECTION_SAMPLE_ROWS)
            .collect();
        let dt = detect_column_type(&col, culture);
        out.schema.columns[c].data_type = dt;
        if dt != DataType::Any {
            for r in out.rows.iter_mut() {
                r[c] = convert(&r[c], dt, culture);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ole_serial_dates() {
        assert_eq!(serial_to_date(45292.0), NaiveDate::from_ymd_opt(2024, 1, 1));
        assert_eq!(serial_to_time(0.5), NaiveTime::from_hms_opt(12, 0, 0));
        let dt = serial_to_datetime(45292.75).unwrap();
        assert_eq!(dt.to_string(), "2024-01-01 18:00:00");
        assert!((datetime_to_serial(dt) - 45292.75).abs() < 1e-9);
    }

    #[test]
    fn numbers_in_both_cultures() {
        assert_eq!(parse_number("1.234,56", Culture::PtBr), Some(1234.56));
        assert_eq!(parse_number("1,234.56", Culture::EnUs), Some(1234.56));
        assert_eq!(parse_number("12,5%", Culture::PtBr), Some(0.125));
        assert_eq!(parse_number("R$ 10,00", Culture::PtBr), Some(10.0));
        assert_eq!(parse_number("(5)", Culture::EnUs), Some(-5.0));
        assert_eq!(parse_number("abc", Culture::EnUs), None);
        assert_eq!(parse_number("1,2,3", Culture::EnUs), None);
    }

    #[test]
    fn dates_in_both_cultures() {
        assert_eq!(
            parse_date("31/12/2024", Culture::PtBr),
            NaiveDate::from_ymd_opt(2024, 12, 31)
        );
        assert_eq!(
            parse_date("12/31/2024", Culture::EnUs),
            NaiveDate::from_ymd_opt(2024, 12, 31)
        );
        assert_eq!(parse_date("31/12/2024", Culture::EnUs), None);
        assert!(matches!(
            convert(&Value::text("2024-02-30"), DataType::Date, Culture::EnUs),
            Value::Error(_)
        ));
    }

    #[test]
    fn detection_and_headers() {
        let t = Table::from_rows(vec![
            vec![
                Value::text("id"),
                Value::text("price"),
                Value::text("zip"),
                Value::text("when"),
            ],
            vec![
                Value::text("1"),
                Value::text("10,5"),
                Value::text("01234"),
                Value::text("01/02/2024"),
            ],
            vec![
                Value::text("2"),
                Value::text("3"),
                Value::text("04567"),
                Value::text("15/02/2024"),
            ],
        ]);
        assert!(looks_like_header(&t, Culture::PtBr));
        let p = promote_headers(&t);
        let typed = apply_detected_types(&p, Culture::PtBr);
        let types: Vec<DataType> = typed.schema.columns.iter().map(|c| c.data_type).collect();
        assert_eq!(
            types,
            vec![
                DataType::Int64,
                DataType::Number,
                DataType::Text,
                DataType::Date
            ]
        );
        assert_eq!(typed.rows[0][1], Value::Number(10.5));
    }

    #[test]
    fn duplicate_headers() {
        let t = Table::from_rows(vec![
            vec![Value::text("a"), Value::text("a"), Value::Null],
            vec![Value::Int64(1), Value::Int64(2), Value::Int64(3)],
        ]);
        assert_eq!(
            promote_headers(&t).schema.names(),
            vec!["a", "a.1", "Column3"]
        );
    }
}
