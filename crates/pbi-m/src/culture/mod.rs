//! Multi-language culture support for number, currency, date and time parsing/formatting.

mod tables;

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

use crate::merror::MError;
pub use tables::{CULTURES, CultureInfo, DateOrder, INVARIANT};

/// Looks up a culture by BCP-47 tag (case-insensitive). `None` or `""` returns invariant.
pub fn lookup_culture(tag: Option<&str>) -> Result<&'static CultureInfo, MError> {
    let Some(raw) = tag else {
        return Ok(&INVARIANT);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("iv") {
        return Ok(&INVARIANT);
    }
    let norm = trimmed.replace('_', "-");
    if let Some(c) = CULTURES.iter().find(|c| c.tag.eq_ignore_ascii_case(&norm)) {
        return Ok(c);
    }
    let primary = match norm.to_ascii_lowercase().as_str() {
        "en" => Some("en-US"),
        "pt" => Some("pt-BR"),
        "es" => Some("es-ES"),
        "fr" => Some("fr-FR"),
        "de" => Some("de-DE"),
        "it" => Some("it-IT"),
        "nl" => Some("nl-NL"),
        "sv" => Some("sv-SE"),
        "da" => Some("da-DK"),
        "nb" | "no" => Some("nb-NO"),
        "fi" => Some("fi-FI"),
        "pl" => Some("pl-PL"),
        "ru" => Some("ru-RU"),
        "tr" => Some("tr-TR"),
        "ja" => Some("ja-JP"),
        "zh" => Some("zh-CN"),
        "ko" => Some("ko-KR"),
        _ => None,
    };
    if let Some(target) = primary
        && let Some(c) = CULTURES.iter().find(|c| c.tag.eq_ignore_ascii_case(target))
    {
        return Ok(c);
    }
    Err(MError::expression(format!(
        "Culture '{trimmed}' is not supported."
    )))
}

/// Parses a number (or currency/percentage) string according to `culture`.
#[must_use]
pub fn parse_number_with_culture(text: &str, culture: &CultureInfo) -> Option<f64> {
    let mut s = text.trim();
    if s.is_empty() {
        return None;
    }
    let mut negative = false;
    if let Some(inner) = s.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        negative = true;
        s = inner.trim();
    }
    let mut is_percent = false;
    if let Some(rest) = s.strip_suffix('%') {
        is_percent = true;
        s = rest.trim();
    }
    if !culture.currency_symbol.is_empty() {
        s = s.trim_start_matches(culture.currency_symbol).trim();
        s = s.trim_end_matches(culture.currency_symbol).trim();
    }
    for sym in ["R$", "$", "€", "£", "¥", "¤"] {
        s = s.trim_start_matches(sym).trim();
        s = s.trim_end_matches(sym).trim();
    }
    if let Some(rest) = s.strip_prefix('-') {
        negative = !negative;
        s = rest.trim();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.trim();
    }

    // Remove culture thousands separators (and NBSP / thin space).
    let mut clean = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == culture.decimal_sep {
            clean.push('.');
        } else if culture.thousands_sep.contains(ch)
            || ch == '\u{00a0}'
            || ch == '\u{202f}'
            || (ch == ' ' && clean.chars().all(|c| c.is_ascii_digit() || c == '.'))
        {
            continue;
        } else {
            clean.push(ch);
        }
    }
    let mut val: f64 = clean.parse().ok()?;
    if negative {
        val = -val;
    }
    if is_percent {
        val /= 100.0;
    }
    Some(val)
}

/// Formats a finite number using `culture`'s decimal and thousands separators.
#[must_use]
pub fn format_number_with_culture(
    n: f64,
    culture: &CultureInfo,
    decimals: Option<usize>,
) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let raw = match decimals {
        Some(d) => format!("{n:.d$}"),
        None => crate::value::format::number_to_text(n),
    };
    if culture.decimal_sep == '.' {
        return raw;
    }
    raw.replace('.', &culture.decimal_sep.to_string())
}

/// Parses a date string using `culture`'s DMY/MDY/YMD order or localized month names.
#[must_use]
pub fn parse_date_with_culture(text: &str, culture: &CultureInfo) -> Option<NaiveDate> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    // ISO YYYY-MM-DD always succeeds first.
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    // Try numeric separated by '/', '-', '.'.
    let parts: Vec<&str> = s
        .split(['/', '-', '.'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() == 3
        && let (Ok(a), Ok(b), Ok(c)) = (
            parts[0].parse::<i32>(),
            parts[1].parse::<i32>(),
            parts[2].parse::<i32>(),
        )
    {
        let (y, m, d) = if a >= 1000 {
            (a, b, c)
        } else {
            match culture.date_order {
                DateOrder::Mdy => (c, a, b),
                DateOrder::Dmy => (c, b, a),
                DateOrder::Ymd => (a, b, c),
            }
        };
        if let (Ok(mu), Ok(du)) = (u32::try_from(m), u32::try_from(d))
            && let Some(date) = NaiveDate::from_ymd_opt(y, mu, du)
        {
            return Some(date);
        }
    }

    // Try localized month names: e.g. "17 de dezembro de 2026" or "December 17, 2026".
    let tokens: Vec<&str> = s
        .split(|c: char| {
            !c.is_alphanumeric()
                && c != 'ç'
                && c != 'ã'
                && c != 'á'
                && c != 'é'
                && c != 'ó'
                && c != 'ú'
                && c != 'ä'
                && c != 'ö'
                && c != 'ü'
                && c != 'ß'
        })
        .filter(|t| !t.is_empty())
        .collect();
    let mut found_month: Option<u32> = None;
    let mut nums: Vec<i32> = Vec::new();
    for tok in tokens {
        let lower = tok.to_lowercase();
        if found_month.is_none() {
            for (idx, (full, abbr)) in culture
                .months_full
                .iter()
                .zip(culture.months_abbr.iter())
                .enumerate()
            {
                let abbr_clean = abbr.trim_end_matches('.');
                if lower == full.to_lowercase() || lower == abbr_clean.to_lowercase() {
                    found_month = Some((idx + 1) as u32);
                    break;
                }
            }
        }
        if let Ok(n) = tok.parse::<i32>() {
            nums.push(n);
        }
    }
    if let (Some(m), [a, b]) = (found_month, nums.as_slice()) {
        let (y, d) = if *a >= 1000 { (*a, *b) } else { (*b, *a) };
        if let Ok(du) = u32::try_from(d) {
            return NaiveDate::from_ymd_opt(y, m, du);
        }
    }
    None
}

/// Parses a time string using `culture`'s AM/PM designators or 24-hour format.
#[must_use]
pub fn parse_time_with_culture(text: &str, culture: &CultureInfo) -> Option<NaiveTime> {
    let mut s = text.trim().to_owned();
    let mut is_pm = false;
    let mut is_am = false;
    let (am, pm) = culture.am_pm;
    for marker in [pm, "PM", "pm", "p.m.", "p. m."] {
        if let Some(stripped) = s.strip_suffix(marker) {
            is_pm = true;
            s = stripped.trim().to_owned();
            break;
        }
    }
    if !is_pm {
        for marker in [am, "AM", "am", "a.m.", "a. m."] {
            if let Some(stripped) = s.strip_suffix(marker) {
                is_am = true;
                s = stripped.trim().to_owned();
                break;
            }
        }
    }
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let mut h: u32 = parts[0].trim().parse().ok()?;
    let m: u32 = parts[1].trim().parse().ok()?;
    let sec: u32 = if parts.len() == 3 {
        parts[2].trim().split('.').next()?.parse().ok()?
    } else {
        0
    };
    if is_pm && h < 12 {
        h += 12;
    } else if is_am && h == 12 {
        h = 0;
    }
    NaiveTime::from_hms_opt(h, m, sec)
}

/// Parses a datetime string using `culture`.
#[must_use]
pub fn parse_datetime_with_culture(text: &str, culture: &CultureInfo) -> Option<NaiveDateTime> {
    let s = text.trim();
    if let Ok(dt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S") {
        return Some(dt);
    }
    if let Some((d_part, t_part)) = s.split_once(' ').or_else(|| s.split_once('T'))
        && let (Some(d), Some(t)) = (
            parse_date_with_culture(d_part, culture),
            parse_time_with_culture(t_part, culture),
        )
    {
        return Some(NaiveDateTime::new(d, t));
    }
    parse_date_with_culture(s, culture).map(|d| NaiveDateTime::new(d, NaiveTime::MIN))
}

/// Formats a date using `culture`'s date order and separator.
#[must_use]
pub fn format_date_with_culture(d: NaiveDate, culture: &CultureInfo) -> String {
    let sep = culture.date_sep;
    match culture.date_order {
        DateOrder::Mdy => format!("{}{sep}{}{sep}{}", d.month(), d.day(), d.year()),
        DateOrder::Dmy => format!("{:02}{sep}{:02}{sep}{}", d.day(), d.month(), d.year()),
        DateOrder::Ymd => format!("{}{sep}{:02}{sep}{:02}", d.year(), d.month(), d.day()),
    }
}

/// Formats a time using `culture`.
#[must_use]
pub fn format_time_with_culture(t: NaiveTime, culture: &CultureInfo) -> String {
    if culture.tag.is_empty() || culture.tag.eq_ignore_ascii_case("en-US") {
        let (pm, h12) = t.hour12();
        format!(
            "{}:{:02}:{:02} {}",
            h12,
            t.minute(),
            t.second(),
            if pm { culture.am_pm.1 } else { culture.am_pm.0 }
        )
    } else {
        format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
    }
}

/// Returns the localized month name (`1..=12`).
#[must_use]
pub fn month_name(month: u32, culture: &CultureInfo) -> Option<&'static str> {
    let idx = month.checked_sub(1)? as usize;
    culture.months_full.get(idx).copied()
}

/// Returns the localized day-of-week name (`0 = Sunday ..= 6 = Saturday`).
#[must_use]
pub fn day_name(weekday_sun0: u32, culture: &CultureInfo) -> Option<&'static str> {
    culture.days_full.get(weekday_sun0 as usize).copied()
}
