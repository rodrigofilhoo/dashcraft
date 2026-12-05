//! Name comparison and quoting helpers for DAX and TMDL, and "did you mean"
//! matching of misspelt names ([`closest_name`]).
//!
//! Power BI object names are case-insensitive, so every lookup in this crate
//! goes through [`names_eq`].

use std::borrow::Cow;

use crate::ids::ObjectId;
use crate::semantic::{ColumnRef, Model, Table};

/// Maximum length of a model object name in UTF-16 code units (`NameValidator.MaximumNameLength`).
pub const MAX_NAME_LEN_UTF16: usize = 512;

/// Kind of object being named, used for scope-specific rules (such as the
/// reserved `"Measures"` table name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Table,
    Column,
    Measure,
    Hierarchy,
    Function,
    Other,
}

/// Why an object name is invalid according to Power BI / TOM naming rules.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("object name cannot be empty or whitespace")]
    Empty,
    #[error("object name cannot contain control characters")]
    ControlChars,
    #[error("object name length {len} exceeds maximum of {max} UTF-16 code units")]
    TooLong { len: usize, max: usize },
    #[error("table name \"Measures\" is reserved")]
    ReservedMeasuresTable,
}

/// Validates an object name against Power BI Desktop's `NameValidator.validateNameText` rules:
/// non-empty after trim, no control characters, at most 512 UTF-16 code units,
/// and `"Measures"` (exact, case-sensitive) reserved for tables.
pub fn validate_name_text(kind: NameKind, name: &str) -> Result<(), NameError> {
    if name.trim().is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().any(char::is_control) {
        return Err(NameError::ControlChars);
    }
    let len = name.encode_utf16().count();
    if len > MAX_NAME_LEN_UTF16 {
        return Err(NameError::TooLong {
            len,
            max: MAX_NAME_LEN_UTF16,
        });
    }
    if kind == NameKind::Table && name == "Measures" {
        return Err(NameError::ReservedMeasuresTable);
    }
    Ok(())
}

fn is_combining_mark(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

fn fold_latin_base(c: char) -> char {
    match c {
        'À'..='Å' | 'à'..='å' | 'Ā'..='ą' => 'a',
        'Ç' | 'ç' | 'Ć'..='č' => 'c',
        'Ð' | 'ð' | 'Ď'..='đ' => 'd',
        'È'..='Ë' | 'è'..='ë' | 'Ē'..='ě' => 'e',
        'Ĝ'..='ģ' => 'g',
        'Ĥ'..='ħ' => 'h',
        'Ì'..='Ï' | 'ì'..='ï' | 'Ĩ'..='ı' => 'i',
        'Ĵ' | 'ĵ' => 'j',
        'Ķ'..='ĸ' => 'k',
        'Ĺ'..='ł' => 'l',
        'Ñ' | 'ñ' | 'Ń'..='ŋ' => 'n',
        'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' | 'Ō'..='ő' => 'o',
        'Ŕ'..='ř' => 'r',
        'Ś'..='š' => 's',
        'Ţ'..='ŧ' => 't',
        'Ù'..='Ü' | 'ù'..='ü' | 'Ũ'..='ų' => 'u',
        'Ŵ' | 'ŵ' => 'w',
        'Ý' | 'ý' | 'ÿ' | 'Ŷ'..='Ÿ' => 'y',
        'Ź'..='ž' => 'z',
        _ => c,
    }
}

fn folded_chars(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars()
        .filter(|&c| !is_combining_mark(c))
        .map(fold_latin_base)
        .flat_map(char::to_lowercase)
}

/// Case- and accent-insensitive name equality (`NameValidator` / TOM equivalence).
pub fn names_equivalent(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(b);
    }
    folded_chars(a).eq(folded_chars(b))
}

fn truncate_utf16(s: &str, max_units: usize) -> &str {
    let mut units = 0;
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        let ch_units = ch.len_utf16();
        if units + ch_units > max_units {
            break;
        }
        units += ch_units;
        end = idx + ch.len_utf8();
    }
    &s[..end]
}

/// Generates a unique name starting from `base` using `separator` (`" "` for
/// tables/columns/measures, `"_"` for functions), first suffix `2`, and
/// trimming one character per overflow step if the candidate exceeds 512 UTF-16
/// code units.
pub fn make_name_with(
    base: &str,
    separator: &str,
    mut is_taken: impl FnMut(&str) -> bool,
) -> String {
    let mut stem = truncate_utf16(base.trim(), MAX_NAME_LEN_UTF16).to_owned();
    if stem.is_empty() {
        stem = "Name".to_owned();
    }
    if !is_taken(&stem) {
        return stem;
    }
    let mut counter: usize = 2;
    loop {
        let suffix = format!("{separator}{counter}");
        let candidate = format!("{stem}{suffix}");
        if candidate.encode_utf16().count() > MAX_NAME_LEN_UTF16 {
            if let Some((last_idx, _)) = stem.char_indices().next_back()
                && last_idx > 0
            {
                stem.truncate(last_idx);
                counter = 2;
                continue;
            }
            // Fallback if even a single char + suffix overflows (practically unreachable).
            return truncate_utf16(&candidate, MAX_NAME_LEN_UTF16).to_owned();
        }
        if !is_taken(&candidate) {
            return candidate;
        }
        counter += 1;
    }
}

/// Returns `true` if `name` is already taken by a table or named expression in `model`.
pub fn table_name_taken(model: &Model, name: &str, exclude_id: Option<ObjectId>) -> bool {
    model
        .tables
        .iter()
        .any(|t| Some(t.id) != exclude_id && names_equivalent(&t.name, name))
        || model
            .expressions
            .iter()
            .any(|e| Some(e.id) != exclude_id && names_equivalent(&e.name, name))
}

/// Returns `true` if `name` is already taken by a column, measure, or hierarchy in `table`.
pub fn column_name_taken(table: &Table, name: &str, exclude_id: Option<ObjectId>) -> bool {
    table
        .columns
        .iter()
        .any(|c| Some(c.id) != exclude_id && names_equivalent(&c.name, name))
        || table
            .measures
            .iter()
            .any(|m| Some(m.id) != exclude_id && names_equivalent(&m.name, name))
        || table
            .hierarchies
            .iter()
            .any(|h| Some(h.id) != exclude_id && names_equivalent(&h.name, name))
}

/// Returns `true` if `name` is already taken by a column in `home_table` or any measure in `model`.
pub fn measure_name_taken(
    model: &Model,
    home_table: &Table,
    name: &str,
    exclude_id: Option<ObjectId>,
) -> bool {
    home_table
        .columns
        .iter()
        .any(|c| Some(c.id) != exclude_id && names_equivalent(&c.name, name))
        || model.tables.iter().any(|t| {
            t.measures
                .iter()
                .any(|m| Some(m.id) != exclude_id && names_equivalent(&m.name, name))
        })
}

/// Case-insensitive name equality (Unicode lowercase folding).
pub fn names_eq(a: &str, b: &str) -> bool {
    if a.len() == b.len() && a.eq_ignore_ascii_case(b) {
        return true;
    }
    a.chars()
        .flat_map(char::to_lowercase)
        .eq(b.chars().flat_map(char::to_lowercase))
}

/// Case-folded key for hash maps keyed by object name.
pub fn name_key(name: &str) -> String {
    name.chars().flat_map(char::to_lowercase).collect()
}

/// `true` if `name` can be used as an object name: not blank and free of
/// control characters (line breaks, tabs, NUL...).
pub fn is_valid_object_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.chars().any(char::is_control)
}

/// DAX keywords that must be quoted when used as a table name.
const DAX_KEYWORDS: &[&str] = &[
    "AND", "ASC", "AT", "BY", "COLUMN", "DEFINE", "DESC", "EVALUATE", "FALSE", "IN", "MEASURE",
    "NOT", "OR", "ORDER", "RETURN", "START", "TABLE", "TRUE", "VAR",
];

fn is_plain_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// DAX table reference: `Orders`, `'Web Sessions'`, `'O''Brien'`.
///
/// Names made of `[A-Za-z0-9_]` that do not start with a digit (and are not a
/// DAX keyword such as `VAR`) are left unquoted; everything else is wrapped in
/// single quotes with `'` doubled.
pub fn dax_table_ref(name: &str) -> String {
    if is_plain_identifier(name) && !DAX_KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(name)) {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

/// DAX column reference: `'Web Sessions'[Session ID]` (`]` is escaped as `]]`).
pub fn dax_column_ref(table: &str, column: &str) -> String {
    format!("{}{}", dax_table_ref(table), dax_measure_ref(column))
}

/// DAX measure reference: `[Total Sales]`.
pub fn dax_measure_ref(name: &str) -> String {
    format!("[{}]", name.replace(']', "]]"))
}

/// DAX string literal: `"say ""hi"""`.
pub fn dax_string_literal(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// TMDL object name, quoted when it contains `.`, `=`, `:`, `'` or
/// whitespace (or is empty): `Orders`, `'Web Sessions'`.
pub fn tmdl_name(name: &str) -> Cow<'_, str> {
    let needs_quotes = name.is_empty()
        || name
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '.' | '=' | ':' | '\''));
    if needs_quotes {
        Cow::Owned(format!("'{}'", name.replace('\'', "''")))
    } else {
        Cow::Borrowed(name)
    }
}

/// Removes TMDL single-quote quoting (`'It''s'` → `It's`). Unquoted input is
/// returned trimmed.
pub fn tmdl_unquote(text: &str) -> Cow<'_, str> {
    let t = text.trim();
    if t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') {
        Cow::Owned(t[1..t.len() - 1].replace("''", "'"))
    } else {
        Cow::Borrowed(t)
    }
}

/// TMDL `table.column` reference as used by `fromColumn`/`toColumn`:
/// `Orders.'Store ID'`.
pub fn tmdl_column_ref(column: &ColumnRef) -> String {
    format!("{}.{}", tmdl_name(&column.table), tmdl_name(&column.column))
}

/// Parses a TMDL `table.column` reference (`'Web Sessions'.Device`,
/// `Orders.'Store ID'`). Returns `None` if malformed.
pub fn parse_tmdl_column_ref(text: &str) -> Option<ColumnRef> {
    let t = text.trim();
    let (table, rest) = if let Some(after) = t.strip_prefix('\'') {
        // Find the closing quote that is not part of a doubled `''`.
        let bytes = after.as_bytes();
        let mut i = 0;
        let close = loop {
            match bytes.get(i) {
                Some(b'\'') if bytes.get(i + 1) == Some(&b'\'') => i += 2,
                Some(b'\'') => break i,
                Some(_) => i += 1,
                None => return None,
            }
        };
        let table = after.get(..close)?.replace("''", "'");
        (table, after.get(close + 1..)?)
    } else {
        let dot = t.find('.')?;
        (t.get(..dot)?.trim().to_owned(), t.get(dot..)?)
    };
    let column = rest.trim_start().strip_prefix('.')?;
    let column = tmdl_unquote(column).into_owned();
    if table.is_empty() || column.is_empty() {
        return None;
    }
    Some(ColumnRef { table, column })
}

/// Names longer than this are not compared (bounds the DP table).
const MAX_LEN: usize = 256;

/// Case-insensitive Levenshtein distance over chars; `None` if either side
/// is longer than [`MAX_LEN`].
pub fn name_edit_distance(a: &str, b: &str) -> Option<usize> {
    let a: Vec<char> = a.chars().flat_map(char::to_lowercase).collect();
    let b: Vec<char> = b.chars().flat_map(char::to_lowercase).collect();
    if a.len() > MAX_LEN || b.len() > MAX_LEN {
        return None;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev.last().copied()
}

/// `long` starts or ends with `short` at a word boundary (case-insensitive),
/// e.g. `Category Name` / `Category`.
fn word_affix(short: &str, long: &str) -> bool {
    let short = short.to_lowercase();
    let long = long.to_lowercase();
    if short.chars().count() < 4 || short.len() >= long.len() {
        return false;
    }
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    if let Some(rest) = long.strip_prefix(&short) {
        return boundary(rest.chars().next());
    }
    if let Some(rest) = long.strip_suffix(&short) {
        return boundary(rest.chars().last());
    }
    false
}

/// Score of `candidate` as a correction for `name` (lower is better), or
/// `None` if it is not plausible: a small edit distance, or a word prefix or
/// suffix (`Category` / `Category Name`).
pub fn name_match_score(name: &str, candidate: &str) -> Option<usize> {
    let d = name_edit_distance(name, candidate)?;
    if d == 0 {
        return Some(0);
    }
    let len = name.chars().count().max(candidate.chars().count());
    let threshold = ((len + 2) / 4).max(1);
    if d <= threshold || word_affix(name, candidate) || word_affix(candidate, name) {
        Some(d)
    } else {
        None
    }
}

/// The most plausible correction for `name` among `candidates` ("did you
/// mean …"), ignoring an exact match.
pub fn closest_name<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    candidates
        .into_iter()
        .filter(|c| *c != name)
        .filter_map(|c| name_match_score(name, c).map(|s| (s, c)))
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)))
        .map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_compare_case_insensitively_including_unicode() {
        assert!(names_eq("Web Sessions", "web sessions"));
        assert!(names_eq("ÄPFEL", "äpfel"));
        assert!(!names_eq("Web Sessions", "Web Session"));
        assert_eq!(name_key("Store Name NAME"), "store name name");
    }

    #[test]
    fn dax_quoting_follows_identifier_rules() {
        assert_eq!(dax_table_ref("Orders"), "Orders");
        assert_eq!(dax_table_ref("Web_Sessions2"), "Web_Sessions2");
        assert_eq!(dax_table_ref("Web Sessions"), "'Web Sessions'");
        assert_eq!(dax_table_ref("2024Sales"), "'2024Sales'");
        assert_eq!(dax_table_ref("O'Brien"), "'O''Brien'");
        assert_eq!(dax_table_ref("Ventas€"), "'Ventas€'");
        assert_eq!(dax_table_ref("Var"), "'Var'");
        assert_eq!(
            dax_column_ref("Web Sessions", "Session ID"),
            "'Web Sessions'[Session ID]"
        );
        assert_eq!(dax_column_ref("T", "a]b"), "T[a]]b]");
        assert_eq!(dax_measure_ref("Margin %"), "[Margin %]");
        assert_eq!(dax_string_literal("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn tmdl_names_round_trip() {
        assert_eq!(tmdl_name("Orders"), "Orders");
        assert_eq!(tmdl_name("Web Sessions"), "'Web Sessions'");
        assert_eq!(tmdl_name("Sales (Scaled)"), "'Sales (Scaled)'");
        assert_eq!(tmdl_name("It's"), "'It''s'");
        assert_eq!(tmdl_name("a.b"), "'a.b'");
        for name in ["Orders", "Web Sessions", "It's", "a.b", ""] {
            assert_eq!(tmdl_unquote(&tmdl_name(name)), name);
        }
    }

    #[test]
    fn tmdl_column_refs_parse_and_format() {
        let r = parse_tmdl_column_ref("'Web Sessions'.Device").unwrap();
        assert_eq!(r, ColumnRef::new("Web Sessions", "Device"));
        assert_eq!(tmdl_column_ref(&r), "'Web Sessions'.Device");

        let r = parse_tmdl_column_ref("Orders.'Store ID'").unwrap();
        assert_eq!(r, ColumnRef::new("Orders", "Store ID"));

        let r = parse_tmdl_column_ref("'It''s.x'.'a.b'").unwrap();
        assert_eq!(r, ColumnRef::new("It's.x", "a.b"));
        assert_eq!(tmdl_column_ref(&r), "'It''s.x'.'a.b'");

        assert_eq!(parse_tmdl_column_ref("NoDot"), None);
        assert_eq!(parse_tmdl_column_ref("'unterminated.x"), None);
        assert_eq!(parse_tmdl_column_ref("Table."), None);
    }

    #[test]
    fn object_name_validation() {
        assert!(is_valid_object_name("Web Sessions"));
        assert!(!is_valid_object_name("   "));
        assert!(!is_valid_object_name("a\nb"));
    }

    #[test]
    fn name_validator_rules() {
        assert_eq!(validate_name_text(NameKind::Table, "Sales"), Ok(()));
        assert_eq!(validate_name_text(NameKind::Table, "measures"), Ok(()));
        assert_eq!(
            validate_name_text(NameKind::Table, "Measures"),
            Err(NameError::ReservedMeasuresTable)
        );
        assert_eq!(validate_name_text(NameKind::Measure, "Measures"), Ok(()));
        assert_eq!(
            validate_name_text(NameKind::Column, "  \t "),
            Err(NameError::Empty)
        );
        let max = "a".repeat(MAX_NAME_LEN_UTF16);
        assert_eq!(validate_name_text(NameKind::Column, &max), Ok(()));
        let over = "a".repeat(MAX_NAME_LEN_UTF16 + 1);
        assert_eq!(
            validate_name_text(NameKind::Column, &over),
            Err(NameError::TooLong { len: 513, max: 512 })
        );
    }

    #[test]
    fn equivalence_folds_case_and_accents() {
        assert!(names_equivalent("Café", "cafe"));
        assert!(names_equivalent("Ação", "ACAO"));
        assert!(names_equivalent("e\u{0301}", "É"));
        assert!(!names_equivalent("Sales", "Cost"));
    }

    #[test]
    fn make_name_with_suffix_and_trim() {
        let taken = ["Measure", "Measure 2"];
        let name = make_name_with("Measure", " ", |c| {
            taken.iter().any(|t| names_equivalent(t, c))
        });
        assert_eq!(name, "Measure 3");

        let fn_taken = ["Fn"];
        let fn_name = make_name_with("Fn", "_", |c| {
            fn_taken.iter().any(|t| names_equivalent(t, c))
        });
        assert_eq!(fn_name, "Fn_2");

        let long_base = "x".repeat(MAX_NAME_LEN_UTF16);
        let long_name = make_name_with(&long_base, " ", |c| names_equivalent(c, &long_base));
        assert!(long_name.encode_utf16().count() <= MAX_NAME_LEN_UTF16);
        assert!(long_name.ends_with(" 2"));
    }

    #[test]
    fn distances_are_case_insensitive() {
        assert_eq!(name_edit_distance("Category", "categry"), Some(1));
        assert_eq!(name_edit_distance("", "abc"), Some(3));
        assert_eq!(name_edit_distance(&"x".repeat(300), "x"), None);
    }

    #[test]
    fn closest_prefers_small_edits_and_word_prefixes() {
        let names = ["Category Name", "Brand", "SKU", "StoreKey"];
        assert_eq!(closest_name("Category", names), Some("Category Name"));
        assert_eq!(closest_name("Brnd", names), Some("Brand"));
        assert_eq!(closest_name("storekey", names), Some("StoreKey"));
        assert_eq!(closest_name("Supplier", names), None);
        assert_eq!(closest_name("Cat", ["Category Name"]), None);
        assert_eq!(
            closest_name("Returns count", ["Returns", "Net Returns"]),
            Some("Returns")
        );
    }
}
