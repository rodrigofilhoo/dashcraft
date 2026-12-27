//! Local file and format connectors for Power Query M:
//! `File.Contents`, `Folder.Files`, `Folder.Contents`, `Excel.Workbook`,
//! `Xml.Tables`, `Xml.Document`, and `Parquet.Document`.
//!
//! All functions check `it.opts.local_files`; when `None` (the default
//! sandboxed `Engine::default()`), they return [`MError::Unsupported`] so
//! offline/unprivileged evaluations never touch the host filesystem.

use std::collections::HashMap;
use std::io::{Cursor, Read as _};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::connectors::{LocalFileEntry, LocalFileResolver};
use crate::eval::arrow::record_batch_to_table;
use crate::eval::interp::Interp;
use crate::merror::{DATA_ACCESS_HINT, MError};
use crate::stdlib::args::{arg, bool_arg};
use crate::value::{BinarySource, BinaryValue, Lazy, RecordValue, TableValue, Value};

const MAX_XLSX_ENTRY_BYTES: u64 = 128 * 1024 * 1024;
const MAX_XLSX_ENTRIES: usize = 2048;
const MAX_XML_NODES: usize = 500_000;

fn require_local_files<'a>(
    it: &'a Interp,
    fn_name: &str,
    hint: &str,
) -> Result<&'a Arc<dyn LocalFileResolver>, MError> {
    it.opts
        .local_files
        .as_ref()
        .ok_or_else(|| MError::Unsupported {
            function: fn_name.to_owned(),
            hint: hint.to_owned(),
            location: None,
        })
}

fn make_table(names: Vec<String>, rows: Vec<Vec<Value>>) -> Result<TableValue, MError> {
    let arc_names: Vec<Arc<str>> = names.into_iter().map(Arc::from).collect();
    let lazy_rows: Vec<Vec<Lazy>> = rows
        .into_iter()
        .map(|r| r.into_iter().map(Lazy::Value).collect())
        .collect();
    TableValue::from_rows(arc_names, lazy_rows)
}

fn req_text(args: &[Value], i: usize, fn_name: &str) -> Result<String, MError> {
    match arg(args, i) {
        Value::Text(s) => Ok(s.to_string()),
        Value::Null => Err(MError::expression(format!(
            "{fn_name}: required argument is null."
        ))),
        _ => Err(MError::expression(format!(
            "{fn_name}: expected text argument."
        ))),
    }
}

fn req_binary_or_text(it: &Interp, args: &[Value], fn_name: &str) -> Result<Vec<u8>, MError> {
    match arg(args, 0) {
        Value::Binary(b) => Ok(b.bytes(it.opts.limits.max_binary_bytes)?.to_vec()),
        Value::Text(s) => Ok(s.as_bytes().to_vec()),
        Value::Null => Err(MError::expression(format!(
            "{fn_name}: input cannot be null."
        ))),
        _ => Err(MError::expression(format!(
            "{fn_name}: expected binary or text."
        ))),
    }
}

#[derive(Debug)]
struct LocalFileSource {
    resolver: Arc<dyn LocalFileResolver>,
    path: String,
    size_hint: Option<u64>,
}

impl BinarySource for LocalFileSource {
    fn load(&self, max_bytes: u64) -> Result<Vec<u8>, MError> {
        self.resolver.read_file(&self.path, max_bytes)
    }

    fn size_hint(&self) -> Option<u64> {
        self.size_hint
    }

    fn path_hint(&self) -> Option<&str> {
        Some(&self.path)
    }
}

pub(crate) fn file_contents(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let resolver = require_local_files(it, "File.Contents", DATA_ACCESS_HINT)?;
    let path = req_text(args, 0, "File.Contents")?;
    let bytes = resolver.read_file(&path, it.opts.limits.max_binary_bytes)?;
    it.check_bytes(bytes.len())?;
    let _ = bytes;
    Ok(Value::Binary(BinaryValue::lazy(Arc::new(
        LocalFileSource {
            resolver: Arc::clone(resolver),
            path,
            size_hint: None,
        },
    ))))
}

pub(crate) fn folder_files(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    folder_impl(it, args, "Folder.Files", true)
}

pub(crate) fn folder_contents(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    folder_impl(it, args, "Folder.Contents", false)
}

fn folder_impl(
    it: &Interp,
    args: &[Value],
    fn_name: &str,
    recursive: bool,
) -> Result<Value, MError> {
    let resolver = require_local_files(it, fn_name, DATA_ACCESS_HINT)?;
    let path = req_text(args, 0, fn_name)?;
    let entries = resolver.list_folder(&path, recursive)?;
    it.check_rows(entries.len())?;

    let columns = vec![
        "Content".to_owned(),
        "Name".to_owned(),
        "Extension".to_owned(),
        "Date accessed".to_owned(),
        "Date modified".to_owned(),
        "Date created".to_owned(),
        "Attributes".to_owned(),
        "Folder Path".to_owned(),
    ];

    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        rows.push(folder_entry_row(Arc::clone(resolver), entry)?);
    }
    Ok(Value::Table(make_table(columns, rows)?))
}

fn dt_val(dt: Option<DateTime<Utc>>) -> Value {
    match dt {
        Some(d) => Value::DateTime(d.naive_utc()),
        None => Value::Null,
    }
}

fn folder_entry_row(
    resolver: Arc<dyn LocalFileResolver>,
    entry: LocalFileEntry,
) -> Result<Vec<Value>, MError> {
    let content = Value::Binary(BinaryValue::lazy(Arc::new(LocalFileSource {
        resolver,
        path: entry.full_path,
        size_hint: entry.size,
    })));
    let attrs = RecordValue::from_pairs([
        (
            "Size",
            entry.size.map_or(Value::Null, |s| Value::Number(s as f64)),
        ),
        ("Hidden", Value::Logical(entry.hidden)),
    ])?;
    Ok(vec![
        content,
        Value::text(entry.name),
        Value::text(entry.extension),
        dt_val(entry.date_accessed),
        dt_val(entry.date_modified),
        dt_val(entry.date_created),
        Value::Record(attrs),
        Value::text(entry.folder_path),
    ])
}

// ---------------------------------------------------------------------------
// Excel.Workbook (.xlsx)
// ---------------------------------------------------------------------------

pub(crate) fn excel_workbook(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let bytes = match arg(args, 0) {
        Value::Binary(b) => b.bytes(it.opts.limits.max_binary_bytes)?,
        Value::Null => {
            return Err(MError::expression(
                "Excel.Workbook: workbook cannot be null.",
            ));
        }
        _ => {
            return Err(MError::expression(
                "Excel.Workbook: expected binary workbook.",
            ));
        }
    };
    let use_headers = bool_arg(args, 1)?.unwrap_or(false);

    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        let nav = super::excel_legacy::parse_xls_biff8(
            bytes.as_ref(),
            use_headers,
            it.opts.limits.max_rows,
        )?;
        let columns = vec![
            "Name".to_owned(),
            "Data".to_owned(),
            "Item".to_owned(),
            "Kind".to_owned(),
            "Hidden".to_owned(),
        ];
        let rows = nav
            .into_iter()
            .map(|item| {
                vec![
                    Value::text(item.name),
                    Value::Table(item.table),
                    Value::text(item.item),
                    Value::text(item.kind),
                    Value::Logical(item.hidden),
                ]
            })
            .collect();
        return Ok(Value::Table(make_table(columns, rows)?));
    }

    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.as_ref())).map_err(|e| {
        MError::expression(format!("DataFormat.Error: invalid Excel workbook: {e}"))
    })?;
    if archive.len() > MAX_XLSX_ENTRIES {
        return Err(MError::expression(
            "DataFormat.Error: Excel workbook has too many entries.",
        ));
    }
    if archive.by_name("xl/workbook.bin").is_ok() {
        drop(archive);
        let nav = super::excel_legacy::parse_xlsb_biff12(
            bytes.as_ref(),
            use_headers,
            it.opts.limits.max_rows,
        )?;
        let columns = vec![
            "Name".to_owned(),
            "Data".to_owned(),
            "Item".to_owned(),
            "Kind".to_owned(),
            "Hidden".to_owned(),
        ];
        let rows = nav
            .into_iter()
            .map(|item| {
                vec![
                    Value::text(item.name),
                    Value::Table(item.table),
                    Value::text(item.item),
                    Value::text(item.kind),
                    Value::Logical(item.hidden),
                ]
            })
            .collect();
        return Ok(Value::Table(make_table(columns, rows)?));
    }

    let shared_strings = read_zip_text_opt(&mut archive, "xl/sharedStrings.xml")?
        .map(|xml| parse_shared_strings(&xml))
        .transpose()?
        .unwrap_or_default();

    let rels_xml = read_zip_text_opt(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let rels = rels_xml
        .as_deref()
        .map(parse_workbook_rels)
        .transpose()?
        .unwrap_or_default();

    let wb_xml = read_zip_text_opt(&mut archive, "xl/workbook.xml")?
        .ok_or_else(|| MError::expression("DataFormat.Error: missing xl/workbook.xml."))?;
    let sheets = parse_workbook_sheets(&wb_xml, &rels)?;

    let columns = vec![
        "Name".to_owned(),
        "Data".to_owned(),
        "Item".to_owned(),
        "Kind".to_owned(),
        "Hidden".to_owned(),
    ];
    let mut rows = Vec::with_capacity(sheets.len());
    let mut sheet_grids: HashMap<String, Vec<Vec<Value>>> = HashMap::new();

    for sheet in &sheets {
        let target = sheet.target.trim_start_matches('/');
        let entry_path = if target.starts_with("xl/") {
            target.to_owned()
        } else {
            format!("xl/{target}")
        };
        let raw_grid = match read_zip_text_opt(&mut archive, &entry_path)? {
            Some(ws_xml) => {
                parse_worksheet_grid(&ws_xml, &shared_strings, it.opts.limits.max_rows)?
            }
            None => Vec::new(),
        };
        let table = grid_to_table(raw_grid.clone(), use_headers, it.opts.limits.max_rows)?;
        sheet_grids.insert(sheet.name.clone(), raw_grid.clone());
        rows.push(vec![
            Value::text(sheet.name.clone()),
            Value::Table(table),
            Value::text(sheet.name.clone()),
            Value::text("Sheet"),
            Value::Logical(sheet.hidden),
        ]);

        // Structured tables (ListObjects) linked via worksheets/_rels/sheet*.xml.rels
        if let Some(ws_file) = entry_path.rsplit('/').next() {
            let ws_rels_path = format!("xl/worksheets/_rels/{ws_file}.rels");
            if let Some(ws_rels_xml) = read_zip_text_opt(&mut archive, &ws_rels_path)?
                && let Ok(ws_rels) = parse_workbook_rels(&ws_rels_xml)
            {
                for target_rel in ws_rels.values() {
                    if !target_rel.contains("tables/") {
                        continue;
                    }
                    let tbl_path = if let Some(rest) = target_rel.strip_prefix("../") {
                        format!("xl/{rest}")
                    } else if target_rel.starts_with("xl/") {
                        target_rel.clone()
                    } else {
                        format!("xl/{target_rel}")
                    };
                    if let Some(tbl_xml) = read_zip_text_opt(&mut archive, &tbl_path)?
                        && let Some((tbl_name, range_ref)) = parse_excel_table_xml(&tbl_xml)
                    {
                        let sliced = slice_grid_by_a1(&raw_grid, &range_ref);
                        let tbl_val = grid_to_table(sliced, true, it.opts.limits.max_rows)?;
                        rows.push(vec![
                            Value::text(tbl_name.clone()),
                            Value::Table(tbl_val),
                            Value::text(tbl_name),
                            Value::text("Table"),
                            Value::Logical(false),
                        ]);
                    }
                }
            }
        }
    }

    // Defined names (<definedNames><definedName>)
    for (def_name, formula) in parse_defined_names(&wb_xml) {
        if let Some((sheet_name, a1_ref)) = split_sheet_range(&formula)
            && let Some(grid) = sheet_grids.get(&sheet_name)
        {
            let sliced = slice_grid_by_a1(grid, &a1_ref);
            let tbl_val = grid_to_table(sliced, use_headers, it.opts.limits.max_rows)?;
            rows.push(vec![
                Value::text(def_name.clone()),
                Value::Table(tbl_val),
                Value::text(def_name),
                Value::text("DefinedName"),
                Value::Logical(false),
            ]);
        }
    }
    Ok(Value::Table(make_table(columns, rows)?))
}

struct SheetMeta {
    name: String,
    target: String,
    hidden: bool,
}

fn read_zip_text_opt<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<String>, MError> {
    let mut file = match archive.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(MError::expression(format!("DataFormat.Error: {e}"))),
    };
    if file.size() > MAX_XLSX_ENTRY_BYTES {
        return Err(MError::expression(
            "DataFormat.Error: workbook entry exceeds size limit.",
        ));
    }
    let mut buf = Vec::new();
    let mut limited = (&mut file).take(MAX_XLSX_ENTRY_BYTES + 1);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| MError::expression(format!("DataFormat.Error: {e}")))?;
    if u64::try_from(buf.len()).unwrap_or(u64::MAX) > MAX_XLSX_ENTRY_BYTES {
        return Err(MError::expression(
            "DataFormat.Error: workbook entry exceeds size limit.",
        ));
    }
    String::from_utf8(buf)
        .map(Some)
        .map_err(|_| MError::expression("DataFormat.Error: workbook XML is not valid UTF-8."))
}

fn parse_shared_strings(xml: &str) -> Result<Vec<String>, MError> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| MError::expression(format!("DataFormat.Error: sharedStrings XML: {e}")))?;
    let mut out = Vec::new();
    for node in doc.descendants() {
        if node.has_tag_name("si") {
            let mut text = String::new();
            for sub in node.descendants() {
                if sub.has_tag_name("t")
                    && let Some(t) = sub.text()
                {
                    text.push_str(t);
                }
            }
            out.push(text);
        }
    }
    Ok(out)
}

fn parse_workbook_rels(xml: &str) -> Result<HashMap<String, String>, MError> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| MError::expression(format!("DataFormat.Error: workbook rels XML: {e}")))?;
    let mut map = HashMap::new();
    for node in doc.descendants() {
        if node.has_tag_name("Relationship")
            && let (Some(id), Some(target)) = (node.attribute("Id"), node.attribute("Target"))
        {
            map.insert(id.to_owned(), target.to_owned());
        }
    }
    Ok(map)
}

fn parse_workbook_sheets(
    xml: &str,
    rels: &HashMap<String, String>,
) -> Result<Vec<SheetMeta>, MError> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| MError::expression(format!("DataFormat.Error: workbook XML: {e}")))?;
    let mut out = Vec::new();
    for (idx, node) in doc
        .descendants()
        .filter(|n| n.has_tag_name("sheet"))
        .enumerate()
    {
        let name = node.attribute("name").unwrap_or("Sheet").to_owned();
        let rid = node
            .attributes()
            .find(|a| a.name() == "id" || a.name().ends_with(":id"))
            .map(|a| a.value());
        let target = rid
            .and_then(|id| rels.get(id))
            .cloned()
            .unwrap_or_else(|| format!("worksheets/sheet{}.xml", idx + 1));
        let hidden = matches!(node.attribute("state"), Some("hidden" | "veryHidden"));
        out.push(SheetMeta {
            name,
            target,
            hidden,
        });
    }
    Ok(out)
}

fn col_ref_to_index(cell_ref: &str) -> Option<usize> {
    let letters: String = cell_ref
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if letters.is_empty() {
        return None;
    }
    let mut col = 0usize;
    for b in letters.bytes() {
        let upper = b.to_ascii_uppercase();
        if !upper.is_ascii_uppercase() {
            return None;
        }
        col = col
            .checked_mul(26)?
            .checked_add(usize::from(upper - b'A' + 1))?;
    }
    col.checked_sub(1)
}

fn parse_worksheet_grid(
    xml: &str,
    shared: &[String],
    max_rows: usize,
) -> Result<Vec<Vec<Value>>, MError> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| MError::expression(format!("DataFormat.Error: worksheet XML: {e}")))?;
    let mut raw_rows: Vec<Vec<Value>> = Vec::new();
    let mut max_cols = 0usize;

    for row_node in doc.descendants().filter(|n| n.has_tag_name("row")) {
        if raw_rows.len() >= max_rows {
            break;
        }
        let mut row: Vec<Value> = Vec::new();
        for cell in row_node.children().filter(|n| n.has_tag_name("c")) {
            let col_idx = cell
                .attribute("r")
                .and_then(col_ref_to_index)
                .unwrap_or(row.len());
            if col_idx > 16_384 {
                continue;
            }
            if row.len() <= col_idx {
                row.resize(col_idx + 1, Value::Null);
            }
            let cell_type = cell.attribute("t").unwrap_or("");
            let val = match cell_type {
                "s" => {
                    let idx = cell
                        .children()
                        .find(|n| n.has_tag_name("v"))
                        .and_then(|n| n.text())
                        .and_then(|t| t.trim().parse::<usize>().ok());
                    idx.and_then(|i| shared.get(i))
                        .map_or(Value::Null, |s| Value::text(s.clone()))
                }
                "inlineStr" => {
                    let mut s = String::new();
                    for t in cell.descendants().filter(|n| n.has_tag_name("t")) {
                        if let Some(txt) = t.text() {
                            s.push_str(txt);
                        }
                    }
                    Value::text(s)
                }
                "b" => {
                    let v = cell
                        .children()
                        .find(|n| n.has_tag_name("v"))
                        .and_then(|n| n.text())
                        .unwrap_or("0")
                        .trim();
                    Value::Logical(v == "1" || v.eq_ignore_ascii_case("true"))
                }
                "str" | "e" => cell
                    .children()
                    .find(|n| n.has_tag_name("v"))
                    .and_then(|n| n.text())
                    .map_or(Value::Null, |s| Value::text(s.to_owned())),
                _ => {
                    let v_txt = cell
                        .children()
                        .find(|n| n.has_tag_name("v"))
                        .and_then(|n| n.text());
                    match v_txt {
                        Some(s) => s
                            .trim()
                            .parse::<f64>()
                            .map_or_else(|_| Value::text(s.to_owned()), Value::Number),
                        None => Value::Null,
                    }
                }
            };
            row[col_idx] = val;
        }
        max_cols = max_cols.max(row.len());
        raw_rows.push(row);
    }

    for row in &mut raw_rows {
        row.resize(max_cols, Value::Null);
    }
    Ok(raw_rows)
}

fn grid_to_table(
    mut raw_rows: Vec<Vec<Value>>,
    use_headers: bool,
    max_rows: usize,
) -> Result<TableValue, MError> {
    raw_rows.truncate(max_rows);
    let max_cols = raw_rows.iter().map(Vec::len).max().unwrap_or(0);
    if max_cols == 0 {
        return make_table(Vec::new(), Vec::new());
    }
    for row in &mut raw_rows {
        row.resize(max_cols, Value::Null);
    }

    if use_headers && !raw_rows.is_empty() {
        let header_row = raw_rows.remove(0);
        let mut columns = Vec::with_capacity(max_cols);
        for (i, v) in header_row.into_iter().enumerate() {
            let name = match v {
                Value::Text(s) if !s.trim().is_empty() => s.to_string(),
                Value::Number(n) => format!("{n}"),
                Value::Logical(b) => format!("{b}"),
                _ => format!("Column{}", i + 1),
            };
            columns.push(name);
        }
        make_table(columns, raw_rows)
    } else {
        let columns = (1..=max_cols).map(|i| format!("Column{i}")).collect();
        make_table(columns, raw_rows)
    }
}

fn parse_excel_table_xml(xml: &str) -> Option<(String, String)> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("table") {
        return None;
    }
    let name = root
        .attribute("displayName")
        .or_else(|| root.attribute("name"))?
        .to_owned();
    let range_ref = root.attribute("ref")?.to_owned();
    Some((name, range_ref))
}

fn parse_defined_names(wb_xml: &str) -> Vec<(String, String)> {
    let Ok(doc) = roxmltree::Document::parse(wb_xml) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("definedName")) {
        let Some(name) = node.attribute("name") else {
            continue;
        };
        if name.starts_with("_xlnm.") {
            continue;
        }
        if let Some(formula) = node.text().map(str::trim).filter(|s| !s.is_empty()) {
            out.push((name.to_owned(), formula.to_owned()));
        }
    }
    out
}

fn split_sheet_range(formula: &str) -> Option<(String, String)> {
    let (sheet_part, range_part) = formula.split_once('!')?;
    let sheet_name = sheet_part.trim().trim_matches('\'').to_owned();
    Some((sheet_name, range_part.trim().to_owned()))
}

fn parse_a1_coord(cell: &str) -> Option<(usize, usize)> {
    let clean: String = cell.chars().filter(|&c| c != '$').collect();
    let col = col_ref_to_index(&clean)?;
    let digits: String = clean
        .chars()
        .skip_while(|c| c.is_ascii_alphabetic())
        .collect();
    let row = digits.parse::<usize>().ok()?.checked_sub(1)?;
    Some((row, col))
}

fn slice_grid_by_a1(grid: &[Vec<Value>], a1_range: &str) -> Vec<Vec<Value>> {
    let (start_s, end_s) = a1_range.split_once(':').unwrap_or((a1_range, a1_range));
    let (Some((r0, c0)), Some((r1, c1))) = (parse_a1_coord(start_s), parse_a1_coord(end_s)) else {
        return Vec::new();
    };
    let (r_lo, r_hi) = (r0.min(r1), r0.max(r1));
    let (c_lo, c_hi) = (c0.min(c1), c0.max(c1));
    let mut out = Vec::new();
    for r in r_lo..=r_hi {
        let Some(src_row) = grid.get(r) else {
            break;
        };
        let mut row = Vec::with_capacity(c_hi - c_lo + 1);
        for c in c_lo..=c_hi {
            row.push(src_row.get(c).cloned().unwrap_or(Value::Null));
        }
        out.push(row);
    }
    out
}

// ---------------------------------------------------------------------------
// Xml.Tables / Xml.Document
// ---------------------------------------------------------------------------

pub(crate) fn xml_tables(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let bytes = req_binary_or_text(it, args, "Xml.Tables")?;
    let text = String::from_utf8_lossy(&bytes);
    let doc = roxmltree::Document::parse(&text)
        .map_err(|e| MError::expression(format!("DataFormat.Error: invalid XML: {e}")))?;
    if doc.descendants().count() > MAX_XML_NODES {
        return Err(MError::expression(
            "DataFormat.Error: XML exceeds node limit.",
        ));
    }
    let root = doc.root_element();
    let table = xml_element_to_table(root)?;
    let rows = vec![vec![
        Value::text(root.tag_name().name().to_owned()),
        Value::Table(table),
    ]];
    Ok(Value::Table(make_table(
        vec!["Name".to_owned(), "Table".to_owned()],
        rows,
    )?))
}

pub(crate) fn xml_document(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let bytes = req_binary_or_text(it, args, "Xml.Document")?;
    let text = String::from_utf8_lossy(&bytes);
    let doc = roxmltree::Document::parse(&text)
        .map_err(|e| MError::expression(format!("DataFormat.Error: invalid XML: {e}")))?;
    if doc.descendants().count() > MAX_XML_NODES {
        return Err(MError::expression(
            "DataFormat.Error: XML exceeds node limit.",
        ));
    }
    let root = doc.root_element();
    let table = xml_element_to_table(root)?;
    Ok(Value::Table(make_table(
        vec![
            "Name".to_owned(),
            "Namespace".to_owned(),
            "Value".to_owned(),
            "Attributes".to_owned(),
        ],
        vec![vec![
            Value::text(root.tag_name().name().to_owned()),
            Value::text(root.tag_name().namespace().unwrap_or("").to_owned()),
            Value::Table(table),
            Value::Null,
        ]],
    )?))
}

fn xml_element_to_table(elem: roxmltree::Node<'_, '_>) -> Result<TableValue, MError> {
    let children: Vec<_> = elem.children().filter(|n| n.is_element()).collect();
    if children.is_empty() {
        let mut cols = Vec::new();
        let mut row = Vec::new();
        for attr in elem.attributes() {
            cols.push(format!("Attribute:{}", attr.name()));
            row.push(Value::text(attr.value().to_owned()));
        }
        if let Some(txt) = elem.text().map(str::trim).filter(|s| !s.is_empty()) {
            cols.push("Element:Text".to_owned());
            row.push(Value::text(txt.to_owned()));
        }
        if cols.is_empty() {
            return make_table(Vec::new(), Vec::new());
        }
        return make_table(cols, vec![row]);
    }

    let mut cols: Vec<String> = Vec::new();
    let mut col_idx: HashMap<String, usize> = HashMap::new();
    let mut rows: Vec<Vec<Value>> = Vec::with_capacity(children.len());

    for child in children {
        let mut row = vec![Value::Null; cols.len()];
        for sub in child.children().filter(|n| n.is_element()) {
            let name = sub.tag_name().name().to_owned();
            let idx = *col_idx.entry(name.clone()).or_insert_with(|| {
                let i = cols.len();
                cols.push(name);
                for r in &mut rows {
                    r.push(Value::Null);
                }
                row.push(Value::Null);
                i
            });
            let has_elem_children = sub.children().any(|n| n.is_element());
            row[idx] = if has_elem_children {
                Value::Table(xml_element_to_table(sub)?)
            } else {
                sub.text()
                    .map(|t| Value::text(t.trim().to_owned()))
                    .unwrap_or(Value::Null)
            };
        }
        for attr in child.attributes() {
            let name = format!("Attribute:{}", attr.name());
            let idx = *col_idx.entry(name.clone()).or_insert_with(|| {
                let i = cols.len();
                cols.push(name);
                for r in &mut rows {
                    r.push(Value::Null);
                }
                row.push(Value::Null);
                i
            });
            row[idx] = Value::text(attr.value().to_owned());
        }
        rows.push(row);
    }
    if cols.is_empty() {
        return make_table(Vec::new(), Vec::new());
    }
    make_table(cols, rows)
}

// ---------------------------------------------------------------------------
// Parquet.Document
// ---------------------------------------------------------------------------

pub(crate) fn parquet_document(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let bin = match arg(args, 0) {
        Value::Binary(b) => b,
        Value::Null => {
            return Err(MError::expression(
                "Parquet.Document: binary cannot be null.",
            ));
        }
        _ => return Err(MError::expression("Parquet.Document: expected binary.")),
    };
    if let (Some(resolver), Some(path)) = (it.opts.local_files.as_ref(), bin.path_hint()) {
        let file = resolver.open_file(path)?;
        return read_parquet_table(it, file);
    }
    let raw = bin.bytes(it.opts.limits.max_binary_bytes)?;
    read_parquet_table(it, bytes::Bytes::copy_from_slice(&raw))
}

fn read_parquet_table<R: parquet::file::reader::ChunkReader + 'static>(
    it: &Interp,
    source: R,
) -> Result<Value, MError> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(source)
        .map_err(|e| MError::expression(format!("DataFormat.Error: invalid Parquet: {e}")))?;
    let reader = builder
        .build()
        .map_err(|e| MError::expression(format!("DataFormat.Error: Parquet reader: {e}")))?;

    let mut columns: Option<Vec<Arc<str>>> = None;
    let mut rows: Vec<Vec<Lazy>> = Vec::new();
    for batch_res in reader {
        let batch = batch_res
            .map_err(|e| MError::expression(format!("DataFormat.Error: Parquet batch: {e}")))?;
        let t = record_batch_to_table(&batch)?;
        if columns.is_none() {
            columns = Some(t.column_names().to_vec());
        }
        for r_idx in 0..t.row_count() {
            it.check_rows(rows.len() + 1)?;
            let mut row = Vec::with_capacity(t.column_names().len());
            for c_idx in 0..t.column_names().len() {
                let cell = t
                    .cell(r_idx, c_idx)
                    .cloned()
                    .unwrap_or(Lazy::Value(Value::Null));
                row.push(cell);
            }
            rows.push(row);
        }
    }
    Ok(Value::Table(TableValue::from_rows(
        columns.unwrap_or_default(),
        rows,
    )?))
}
