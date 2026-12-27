//! Pure-Rust `Pdf.Tables` reader.

use std::sync::Arc;

use crate::eval::interp::Interp;
use crate::merror::MError;
use crate::stdlib::args::arg;
use crate::stdlib::deflate::inflate_raw;
use crate::value::{Lazy, TableValue, Value};

const MAX_PDF_STREAMS: usize = 4_096;
const MAX_PDF_STREAM_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
struct TextSpan {
    x: f64,
    y: f64,
    text: String,
}

fn find_subslice(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() || start >= haystack.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| start + p)
}

fn decode_pdf_stream(dict: &[u8], raw: &[u8]) -> Vec<u8> {
    let dict_str = String::from_utf8_lossy(dict);
    if dict_str.contains("/FlateDecode") {
        // Zlib wrapper starts with CMF/FLG (typically 0x78 ...). Strip 2-byte header for inflate_raw.
        let payload = if raw.len() >= 2 && (raw[0] & 0x0F) == 8 {
            &raw[2..]
        } else {
            raw
        };
        if let Ok(decompressed) = inflate_raw(payload, MAX_PDF_STREAM_BYTES) {
            return decompressed;
        }
        if let Ok(decompressed) = inflate_raw(raw, MAX_PDF_STREAM_BYTES) {
            return decompressed;
        }
    }
    raw.to_vec()
}

fn parse_pdf_literal_string(bytes: &[u8], pos: &mut usize) -> String {
    let mut out = String::new();
    let mut depth = 1usize;
    while *pos < bytes.len() && depth > 0 {
        let b = bytes[*pos];
        *pos += 1;
        match b {
            b'(' => {
                depth += 1;
                out.push('(');
            }
            b')' => {
                depth -= 1;
                if depth > 0 {
                    out.push(')');
                }
            }
            b'\\' => {
                if *pos >= bytes.len() {
                    break;
                }
                let esc = bytes[*pos];
                *pos += 1;
                match esc {
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0C'),
                    b'(' | b')' | b'\\' => out.push(esc as char),
                    b'0'..=b'7' => {
                        let mut oct = u32::from(esc - b'0');
                        for _ in 0..2 {
                            if let Some(&nb) = bytes.get(*pos)
                                && (b'0'..=b'7').contains(&nb)
                            {
                                oct = (oct << 3) | u32::from(nb - b'0');
                                *pos += 1;
                            } else {
                                break;
                            }
                        }
                        if let Some(ch) = char::from_u32(oct) {
                            out.push(ch);
                        }
                    }
                    _ => out.push(esc as char),
                }
            }
            _ => out.push(b as char),
        }
    }
    out
}

fn parse_pdf_hex_string(bytes: &[u8], pos: &mut usize) -> String {
    let mut hex = String::new();
    while *pos < bytes.len() {
        let b = bytes[*pos];
        *pos += 1;
        if b == b'>' {
            break;
        }
        if (b as char).is_ascii_hexdigit() {
            hex.push(b as char);
        }
    }
    if hex.len() % 2 == 1 {
        hex.push('0');
    }
    let mut out = String::new();
    for pair in hex.as_bytes().as_chunks::<2>().0 {
        if let Ok(s) = std::str::from_utf8(pair)
            && let Ok(byte) = u8::from_str_radix(s, 16)
        {
            out.push(byte as char);
        }
    }
    out
}

fn extract_spans_from_content(content: &[u8]) -> Vec<TextSpan> {
    let mut spans = Vec::new();
    let mut in_text = false;
    let mut x = 0.0_f64;
    let mut y = 0.0_f64;
    let mut leading = 12.0_f64;
    let mut nums: Vec<f64> = Vec::new();
    let mut pending_strs: Vec<String> = Vec::new();

    let mut pos = 0usize;
    while pos < content.len() {
        let b = content[pos];
        if b.is_ascii_whitespace() {
            pos += 1;
            continue;
        }
        if b == b'(' {
            pos += 1;
            let s = parse_pdf_literal_string(content, &mut pos);
            pending_strs.push(s);
            continue;
        }
        if b == b'<' && content.get(pos + 1) != Some(&b'<') {
            pos += 1;
            let s = parse_pdf_hex_string(content, &mut pos);
            pending_strs.push(s);
            continue;
        }
        if b == b'[' || b == b']' {
            pos += 1;
            continue;
        }
        // Tokenize word / number / operator
        let start = pos;
        while pos < content.len()
            && !content[pos].is_ascii_whitespace()
            && !matches!(content[pos], b'(' | b')' | b'<' | b'>' | b'[' | b']')
        {
            pos += 1;
        }
        let tok = String::from_utf8_lossy(&content[start..pos]);
        if let Ok(n) = tok.parse::<f64>() {
            nums.push(n);
            continue;
        }
        match tok.as_ref() {
            "BT" => {
                in_text = true;
                x = 0.0;
                y = 0.0;
                nums.clear();
                pending_strs.clear();
            }
            "ET" => {
                in_text = false;
                nums.clear();
                pending_strs.clear();
            }
            "Tm" if in_text && nums.len() >= 6 => {
                let n = nums.len();
                x = nums[n - 2];
                y = nums[n - 1];
                nums.clear();
            }
            "Td" if in_text && nums.len() >= 2 => {
                let n = nums.len();
                x += nums[n - 2];
                y += nums[n - 1];
                nums.clear();
            }
            "TD" if in_text && nums.len() >= 2 => {
                let n = nums.len();
                x += nums[n - 2];
                let dy = nums[n - 1];
                y += dy;
                leading = -dy;
                nums.clear();
            }
            "TL" if in_text && !nums.is_empty() => {
                leading = nums[nums.len() - 1];
                nums.clear();
            }
            "T*" if in_text => {
                y -= leading;
                nums.clear();
            }
            "Tj" | "TJ" | "'" | "\"" if in_text => {
                if tok == "'" || tok == "\"" {
                    y -= leading;
                }
                let joined = pending_strs.concat();
                if !joined.trim().is_empty() {
                    spans.push(TextSpan { x, y, text: joined });
                }
                pending_strs.clear();
                nums.clear();
            }
            _ => {
                nums.clear();
                pending_strs.clear();
            }
        }
    }
    spans
}

fn spans_to_table(mut spans: Vec<TextSpan>, max_rows: usize) -> Result<TableValue, MError> {
    if spans.is_empty() {
        return TableValue::from_rows(Vec::new(), Vec::new());
    }
    // Sort top-to-bottom (y desc), then left-to-right (x asc).
    spans.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut rows: Vec<Vec<TextSpan>> = Vec::new();
    for sp in spans {
        if let Some(last_row) = rows.last_mut()
            && (last_row[0].y - sp.y).abs() <= 3.0
        {
            last_row.push(sp);
            continue;
        }
        rows.push(vec![sp]);
        if rows.len() >= max_rows {
            break;
        }
    }
    for r in &mut rows {
        r.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    }

    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let col_names: Vec<Arc<str>> = (1..=width)
        .map(|i| Arc::<str>::from(format!("Column{i}")))
        .collect();
    let lazy_rows: Vec<Vec<Lazy>> = rows
        .into_iter()
        .map(|r| {
            let mut cells: Vec<Lazy> = r
                .into_iter()
                .map(|sp| Lazy::Value(Value::text(sp.text.trim())))
                .collect();
            while cells.len() < width {
                cells.push(Lazy::Value(Value::Null));
            }
            cells
        })
        .collect();
    TableValue::from_rows(col_names, lazy_rows)
}

/// Parses a PDF binary into a Power Query navigation table (`Id`, `Name`, `Kind`, `Data`).
pub fn parse_pdf_tables(bytes: &[u8], max_rows: usize) -> Result<TableValue, MError> {
    if !bytes.starts_with(b"%PDF-") {
        return Err(MError::expression(
            "DataFormat.Error: input is not a valid PDF document.",
        ));
    }

    let mut page_tables: Vec<TableValue> = Vec::new();
    let mut pos = 0usize;
    let mut stream_count = 0usize;

    while stream_count < MAX_PDF_STREAMS {
        let Some(s_idx) = find_subslice(bytes, b"stream", pos) else {
            break;
        };
        let after_kw = s_idx + 6;
        let data_start = if bytes.get(after_kw..after_kw + 2) == Some(b"\r\n") {
            after_kw + 2
        } else if bytes.get(after_kw) == Some(&b'\n') || bytes.get(after_kw) == Some(&b'\r') {
            after_kw + 1
        } else {
            pos = after_kw;
            continue;
        };
        let Some(e_idx) = find_subslice(bytes, b"endstream", data_start) else {
            break;
        };
        stream_count += 1;

        let dict_start = s_idx.saturating_sub(512);
        let dict = &bytes[dict_start..s_idx];
        let raw_stream = &bytes[data_start..e_idx];
        let decoded = decode_pdf_stream(dict, raw_stream);
        let spans = extract_spans_from_content(&decoded);
        if !spans.is_empty() {
            page_tables.push(spans_to_table(spans, max_rows)?);
        }
        pos = e_idx + 9;
    }

    let mut nav_rows: Vec<Vec<Lazy>> = Vec::new();
    for (idx, tbl) in page_tables.into_iter().enumerate() {
        let num = idx + 1;
        let page_id = format!("Page{num:03}");
        let page_name = format!("Page {num}");
        nav_rows.push(vec![
            Lazy::Value(Value::text(page_id.as_str())),
            Lazy::Value(Value::text(page_name.as_str())),
            Lazy::Value(Value::text("Page")),
            Lazy::Value(Value::Table(tbl.clone())),
        ]);
        if tbl.column_count() >= 2 && tbl.row_count() >= 2 {
            let tbl_id = format!("Table{num:03}");
            let tbl_name = format!("Table {num} (Page {num})");
            nav_rows.push(vec![
                Lazy::Value(Value::text(tbl_id.as_str())),
                Lazy::Value(Value::text(tbl_name.as_str())),
                Lazy::Value(Value::text("Table")),
                Lazy::Value(Value::Table(tbl)),
            ]);
        }
    }

    let cols = vec![
        Arc::from("Id"),
        Arc::from("Name"),
        Arc::from("Kind"),
        Arc::from("Data"),
    ];
    TableValue::from_rows(cols, nav_rows)
}

pub(crate) fn pdf_tables(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let bytes = match arg(args, 0) {
        Value::Binary(b) => b.bytes(it.opts.limits.max_binary_bytes)?,
        Value::Null => {
            return Err(MError::expression("Pdf.Tables: pdf cannot be null."));
        }
        _ => {
            return Err(MError::expression("Pdf.Tables: expected binary PDF."));
        }
    };
    let table = parse_pdf_tables(&bytes, it.opts.limits.max_rows)?;
    Ok(Value::Table(table))
}
