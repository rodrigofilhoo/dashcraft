//! `export.table`, `export.visualData`, `export.model`, `convert.pbip`,
//! `convert.pbit`.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::render::LayoutMode;
use pbi_core::{pbip_files, pbit_bytes};
use pbi_model::{Model, names_eq};
use pbi_render::export::{
    ExportPage, PdfOptions, PptxOptions, export_pdf, export_pptx, select_pages,
};
use pbi_render::layout::{FrameOptions, RenderMode};
use pbi_render::query::{InteractionState, QueryEnv, QueryLimits, VisualTable};
use pbi_render::scene::Scene;
use pbi_render::visuals::{PageRenderOptions, render_report_page};
use pbi_session::{
    CsvExportOptions, MarkdownOptions, ModelDocOptions, ParquetCompression, ParquetExportOptions,
    TableStatus, model_doc, model_to_markdown, value_to_json,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{BASE, doc, loaded_doc};
use crate::canvas::{self, Target};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::files::{OutDirTarget, check_out_dir_target, check_output};
use crate::resolve;
use crate::workspace::Workspace;

/// Largest inline model documentation (bytes); pass `path` beyond.
pub const MAX_INLINE_DOC_BYTES: usize = 16 * 1024 * 1024;

/// The output folder of a project write, after the path policy: a folder
/// (created later if missing) that must be empty unless `overwrite`.
pub(crate) fn check_out_dir(
    ws: &Workspace,
    out_dir: &Path,
    overwrite: bool,
) -> Result<OutDirTarget, OpError> {
    check_out_dir_target(ws.policy(), out_dir, overwrite)
}

/// Table export format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TableFormat {
    Csv,
    Parquet,
}

/// Parquet compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum CompressionParam {
    #[default]
    Zstd,
    Snappy,
    None,
}

/// `export.table`.
#[derive(Debug)]
pub struct ExportTable;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportTableParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Table name (case-insensitive).
    pub table: String,
    pub format: TableFormat,
    /// The output file.
    pub path: PathBuf,
    /// CSV: values formatted with each column's format string (as Power BI
    /// shows them) instead of raw values.
    #[serde(default)]
    pub formatted: bool,
    /// CSV: prefix text cells starting with `=`, `+`, `-`, `@`, TAB or CR
    /// with `'` (spreadsheet formula-injection guard).
    #[serde(default)]
    pub excel_safe: bool,
    /// CSV: start with a UTF-8 BOM.
    #[serde(default)]
    pub bom: bool,
    /// CSV: field delimiter (default `,`).
    #[serde(default)]
    pub delimiter: Option<char>,
    /// Parquet: compression (default `zstd`).
    #[serde(default)]
    pub compression: CompressionParam,
    /// Replace an existing file.
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportTableOut {
    /// Table name (model spelling).
    pub table: String,
    pub format: TableFormat,
    pub path: String,
    /// Data rows (without a CSV header).
    pub rows: usize,
    pub columns: usize,
    /// File size.
    pub bytes: u64,
}

impl Command for ExportTable {
    type Params = ExportTableParams;
    type Output = ExportTableOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "export.table",
            title: "Export a table",
            summary: "Writes one table's data as CSV or Parquet (with model metadata); loads the data on first use.",
            category: Category::Export,
            long_running: true,
            writes_files: true,
            examples: &[
                (
                    "CSV for Excel",
                    r#"{"docId": "d1", "table": "Orders", "format": "csv", "path": "target/tmp/orders.csv", "formatted": true, "excelSafe": true, "bom": true}"#,
                ),
                (
                    "Parquet",
                    r#"{"docId": "d1", "table": "Returns", "format": "parquet", "path": "target/tmp/returns.parquet", "overwrite": true}"#,
                ),
            ],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let target = check_output(ws.policy(), &p.path, p.overwrite)?;
        let entry = loaded_doc(ws, &p.doc_id, ctx).await?;
        resolve::require_model(&entry)?;
        let session = entry.session().clone();
        let table = resolve::table_name(&session.model(), &p.table)?;
        if let Some(TableStatus::Error { message, .. }) =
            session.table_status(&table).map(|t| t.status)
        {
            return Err(OpError::query(format!(
                "table '{table}' failed to load, nothing was written: {message}"
            )));
        }
        let format = p.format;
        let path = target.path().to_string_lossy().into_owned();
        let t = table.clone();
        let (summary, bytes) = tokio::task::spawn_blocking(move || {
            target.write_atomic(p.overwrite, |w| match format {
                TableFormat::Csv => {
                    let options = CsvExportOptions {
                        delimiter: p.delimiter.unwrap_or(','),
                        formatted: p.formatted,
                        bom: p.bom,
                        escape_formulas: p.excel_safe,
                        ..CsvExportOptions::default()
                    };
                    Ok(session.export_csv(&t, w, &options)?)
                }
                TableFormat::Parquet => {
                    let options = ParquetExportOptions {
                        compression: match p.compression {
                            CompressionParam::Zstd => ParquetCompression::Zstd,
                            CompressionParam::Snappy => ParquetCompression::Snappy,
                            CompressionParam::None => ParquetCompression::None,
                        },
                    };
                    Ok(session.export_parquet(&t, w, &options)?)
                }
            })
        })
        .await??;
        Ok(ExportTableOut {
            table,
            format,
            path,
            rows: summary.rows,
            columns: summary.columns,
            bytes,
        })
    }
}

// ---------------------------------------------------------------------------

/// What `export.visualData` exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum VisualDataMode {
    /// The data as the visual shows it (its fields, grouped and
    /// aggregated).
    #[default]
    Summarized,
    /// The rows behind it: the visual's columns plus the columns of its
    /// table.
    Underlying,
}

/// `export.visualData`.
#[derive(Debug)]
pub struct ExportVisualData;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportVisualDataParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report.
    #[serde(default)]
    pub report: Option<String>,
    /// Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page.
    #[serde(default)]
    pub page: Option<String>,
    /// The visual's name.
    pub visual: String,
    #[serde(default)]
    pub mode: VisualDataMode,
    /// The CSV file to write; absent: the CSV is returned inline.
    #[serde(default)]
    pub path: Option<PathBuf>,
    /// Values formatted as the visual shows them instead of raw values.
    #[serde(default)]
    pub formatted: bool,
    /// Prefix text cells starting with `=`, `+`, `-`, `@`, TAB or CR with
    /// `'` (spreadsheet formula-injection guard).
    #[serde(default)]
    pub excel_safe: bool,
    /// Replace an existing file.
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportVisualDataOut {
    pub mode: VisualDataMode,
    /// Column headers.
    pub columns: Vec<String>,
    /// Data rows (without the header).
    pub rows: usize,
    /// The rows were cut at the row limit (30 000).
    pub truncated: bool,
    /// Filters not applied, columns left out.
    pub warnings: Vec<String>,
    /// The written file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The CSV, when no `path` was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csv: Option<String>,
}

impl Command for ExportVisualData {
    type Params = ExportVisualDataParams;
    type Output = ExportVisualDataOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "export.visualData",
            title: "Export a visual's data",
            summary: "Exports a visual's summarized data or its underlying rows as CSV, with the page's filters, slicers and selections applied.",
            category: Category::Export,
            long_running: true,
            writes_files: true,
            examples: &[
                (
                    "Summarized data, inline",
                    r#"{"docId": "d1", "visual": "9a5c3f0e1b"}"#,
                ),
                (
                    "Underlying rows to a file",
                    r#"{"docId": "d1", "visual": "9a5c3f0e1b", "mode": "underlying", "path": "target/tmp/rows.csv", "excelSafe": true}"#,
                ),
            ],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let target = p
            .path
            .as_deref()
            .map(|path| check_output(ws.policy(), path, p.overwrite))
            .transpose()?;
        let entry = loaded_doc(ws, &p.doc_id, ctx).await?;
        resolve::require_model(&entry)?;
        let target_page = Target::resolve(entry, p.report.as_deref(), p.page.as_deref())?;
        let underlying = p.mode == VisualDataMode::Underlying;
        let table = canvas::visual_data(
            &target_page,
            &p.visual,
            underlying,
            ctx.cancel_token().clone(),
        )
        .await?;
        let csv = visual_csv(&table, p.formatted, p.excel_safe);
        let mut out = ExportVisualDataOut {
            mode: p.mode,
            columns: table.headers,
            rows: table.rows.len(),
            truncated: table.truncated,
            warnings: table.warnings,
            path: None,
            csv: None,
        };
        match target {
            Some(target) => {
                let shown = target.path().to_string_lossy().into_owned();
                let overwrite = p.overwrite;
                tokio::task::spawn_blocking(move || target.write_bytes(overwrite, csv.as_bytes()))
                    .await??;
                out.path = Some(shown);
            }
            None => out.csv = Some(csv),
        }
        Ok(out)
    }
}

/// `table` as RFC 4180 CSV (CRLF line ends).
fn visual_csv(table: &VisualTable, formatted: bool, excel_safe: bool) -> String {
    let field = |text: &str, is_text: bool| {
        let mut text = text.to_owned();
        if excel_safe && is_text && text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            text.insert(0, '\'');
        }
        if text.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text
        }
    };
    let mut out = String::new();
    let header: Vec<String> = table.headers.iter().map(|h| field(h, true)).collect();
    out.push_str(&header.join(","));
    out.push_str("\r\n");
    for row in &table.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|c| {
                let json = value_to_json(&c.raw);
                let text = if formatted {
                    c.formatted.clone()
                } else {
                    match &json {
                        Value::Null => String::new(),
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    }
                };
                field(&text, json.is_string())
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    }
    out
}

/// `export.model`.
#[derive(Debug)]
pub struct ExportModel;

/// Model documentation format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ModelFormat {
    /// The model doc JSON (`schemaVersion` 1).
    Json,
    /// A Markdown data dictionary.
    #[serde(alias = "md")]
    Markdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportModelParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    pub format: ModelFormat,
    /// Write to this file; without it the documentation is returned inline.
    #[serde(default)]
    pub path: Option<PathBuf>,
    /// Include DAX and M (default `true`).
    #[serde(default)]
    pub include_expressions: Option<bool>,
    /// Include hidden objects (default `true`).
    #[serde(default)]
    pub include_hidden: Option<bool>,
    /// Markdown title (default: the file or project name).
    #[serde(default)]
    pub title: Option<String>,
    /// Replace an existing file.
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportModelOut {
    pub format: ModelFormat,
    /// The written file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Size of the documentation.
    pub bytes: usize,
    /// The model doc (inline JSON; shape in docs/CLI.md, `export --model`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json: Option<Value>,
    /// The data dictionary (inline Markdown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markdown: Option<String>,
}

/// The file or project name, else the model name.
fn default_title(path: &Path, model: &Model) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && !s.starts_with('.')
                && !["model", "definition", "datamodelschema"]
                    .iter()
                    .any(|generic| s.eq_ignore_ascii_case(generic))
        })
        .map_or_else(|| model.name.clone(), str::to_owned)
}

impl Command for ExportModel {
    type Params = ExportModelParams;
    type Output = ExportModelOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "export.model",
            title: "Document the model",
            summary: "The model documentation as JSON (model doc) or a Markdown data dictionary, inline or to a file; no data needed.",
            category: Category::Export,
            writes_files: true,
            examples: &[
                (
                    "Inline Markdown",
                    r#"{"docId": "d1", "format": "markdown"}"#,
                ),
                (
                    "JSON to a file, no DAX/M",
                    r#"{"docId": "d1", "format": "json", "path": "target/tmp/model.json", "includeExpressions": false, "overwrite": true}"#,
                ),
            ],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let target = p
            .path
            .as_deref()
            .map(|path| check_output(ws.policy(), path, p.overwrite))
            .transpose()?;
        let entry = doc(ws, &p.doc_id)?;
        resolve::require_model(&entry)?;
        let model = entry.session().base_model();
        let include_expressions = p.include_expressions.unwrap_or(true);
        let include_hidden = p.include_hidden.unwrap_or(true);
        let (text, json, markdown) = match p.format {
            ModelFormat::Json => {
                let doc = model_doc(
                    &model,
                    &ModelDocOptions {
                        include_expressions,
                        include_hidden,
                    },
                );
                let value = serde_json::to_value(&doc).map_err(|e| {
                    OpError::internal(format!("cannot serialize the model doc: {e}"))
                })?;
                let mut text = serde_json::to_string_pretty(&value).map_err(|e| {
                    OpError::internal(format!("cannot serialize the model doc: {e}"))
                })?;
                text.push('\n');
                (text, Some(value), None)
            }
            ModelFormat::Markdown => {
                let title = p
                    .title
                    .clone()
                    .unwrap_or_else(|| default_title(&entry.path(), &model));
                let text = model_to_markdown(
                    &model,
                    &MarkdownOptions {
                        include_expressions,
                        include_hidden,
                        title: Some(title),
                    },
                );
                (text.clone(), None, Some(text))
            }
        };
        let bytes = text.len();
        match target {
            Some(target) => {
                let overwrite = p.overwrite;
                let shown = target.path().to_string_lossy().into_owned();
                tokio::task::spawn_blocking(move || target.write_bytes(overwrite, text.as_bytes()))
                    .await??;
                Ok(ExportModelOut {
                    format: p.format,
                    path: Some(shown),
                    bytes,
                    json: None,
                    markdown: None,
                })
            }
            None if bytes > MAX_INLINE_DOC_BYTES => Err(OpError::invalid_params(format!(
                "the documentation is {bytes} bytes; pass path to write it to a file"
            ))),
            None => Ok(ExportModelOut {
                format: p.format,
                path: None,
                bytes,
                json,
                markdown,
            }),
        }
    }
}

// ---------------------------------------------------------------------------

/// `convert.pbip`.
#[derive(Debug)]
pub struct ConvertPbip;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConvertPbipParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Output folder (created if missing; must be empty unless
    /// `overwrite`).
    pub out_dir: PathBuf,
    /// Write into a non-empty folder (files with the same paths are
    /// replaced).
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConvertPbipOut {
    pub out_dir: String,
    /// Files written, relative to `outDir`.
    pub files: Vec<String>,
    pub bytes: u64,
}

impl Command for ConvertPbip {
    type Params = ConvertPbipParams;
    type Output = ConvertPbipOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "convert.pbip",
            title: "Save as PBIP",
            summary: "Writes the document, unsaved edits included, as a PBIP project (TMDL + PBIR) into a folder; the open document keeps its source (doc.saveAs moves it).",
            category: Category::Convert,
            long_running: true,
            writes_files: true,
            examples: &[(
                "To a new folder",
                r#"{"docId": "d1", "outDir": "target/tmp/project"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let out_dir = check_out_dir(ws, &p.out_dir, p.overwrite)?;
        let shown = out_dir.path().to_string_lossy().into_owned();
        let entry = doc(ws, &p.doc_id)?;
        let opened = entry.session().edited_opened()?;
        let dir = out_dir;
        let (files, bytes) = tokio::task::spawn_blocking(move || {
            let files = pbip_files(&opened)?;
            let mut written = Vec::with_capacity(files.len());
            let mut bytes = 0u64;
            for (rel, data) in files {
                let rel_path = Path::new(&rel);
                if rel.is_empty()
                    || !rel_path
                        .components()
                        .all(|c| matches!(c, Component::Normal(_)))
                {
                    return Err(OpError::unsupported(format!(
                        "refusing to write unsafe path {rel:?}"
                    )));
                }
                dir.child(rel_path).write_bytes(p.overwrite, &data)?;
                bytes += data.len() as u64;
                written.push(rel);
            }
            Ok::<_, OpError>((written, bytes))
        })
        .await??;
        Ok(ConvertPbipOut {
            out_dir: shown,
            files,
            bytes,
        })
    }
}

// ---------------------------------------------------------------------------

/// `convert.pbit`.
#[derive(Debug)]
pub struct ConvertPbit;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConvertPbitParams {
    /// The document id from `doc.open` (`d1`, …).
    pub doc_id: String,
    /// Output `.pbit` file.
    pub out_path: PathBuf,
    /// The report to include (a PBIT holds one; exact name, default the
    /// first).
    #[serde(default)]
    pub report: Option<String>,
    /// Replace an existing file.
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConvertPbitOut {
    pub out_path: String,
    /// The report written.
    pub report: String,
    /// Reports left out (a PBIT holds one).
    pub omitted_reports: Vec<String>,
    pub bytes: u64,
}

impl Command for ConvertPbit {
    type Params = ConvertPbitParams;
    type Output = ConvertPbitOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "convert.pbit",
            title: "Export a PBIT template",
            summary: "Writes a PBIT template (model schema and one report, no data), unsaved edits included.",
            category: Category::Convert,
            long_running: true,
            writes_files: true,
            examples: &[(
                "One report",
                r#"{"docId": "d1", "outPath": "target/tmp/stores.pbit", "report": "Acme Outfitters - Stores", "overwrite": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let out = check_output(ws.policy(), &p.out_path, p.overwrite)?;
        let entry = doc(ws, &p.doc_id)?;
        let mut opened = entry.session().edited_opened()?;
        let names: Vec<String> = opened
            .document
            .reports
            .iter()
            .map(|r| r.name.clone())
            .collect();
        if names.is_empty() {
            return Err(OpError::no_document("the document has no report to export"));
        }
        if opened.document.reports.len() != opened.report_sources.len() {
            return Err(OpError::internal(
                "reports and report sources are not aligned",
            ));
        }
        let index = match &p.report {
            Some(name) => names
                .iter()
                .position(|r| names_eq(r, name))
                .ok_or_else(|| {
                    OpError::not_found(format!("no report named '{name}'"))
                        .with_data(serde_json::json!({ "reports": names }))
                })?,
            None => 0,
        };
        if index > 0 {
            let report = opened.document.reports.remove(index);
            opened.document.reports.insert(0, report);
            let source = opened.report_sources.remove(index);
            opened.report_sources.insert(0, source);
        }
        let overwrite = p.overwrite;
        let shown = out.path().to_string_lossy().into_owned();
        let bytes = tokio::task::spawn_blocking(move || {
            let bytes = pbit_bytes(&opened)?;
            out.write_bytes(overwrite, &bytes)?;
            Ok::<_, OpError>(bytes.len() as u64)
        })
        .await??;
        let report = names.get(index).cloned().unwrap_or_default();
        Ok(ConvertPbitOut {
            out_path: shown,
            omitted_reports: names.into_iter().filter(|n| *n != report).collect(),
            report,
            bytes,
        })
    }
}

// ---------------------------------------------------------------------------
// Report PDF and PowerPoint (.pptx) export
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ExportPdf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportPdfParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub output_path: PathBuf,
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub pages: Option<Vec<String>>,
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default = "default_true")]
    pub use_current_state: bool,
    /// Place the active page first before remaining visible pages (default `true`).
    #[serde(default = "default_true")]
    pub current_page_first: bool,
    /// Active page name or display name used when `currentPageFirst` is `true`.
    #[serde(default)]
    pub active_page: Option<String>,
    /// Optional fixed RFC3339 timestamp for deterministic `/CreationDate`.
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(default)]
    pub layout: LayoutMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportPdfOut {
    pub output_path: String,
    pub page_count: usize,
    pub bytes_written: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct ExportPptx;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportPptxParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    pub output_path: PathBuf,
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub pages: Option<Vec<String>>,
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default = "default_true")]
    pub use_current_state: bool,
    /// Place the active page first before remaining visible pages (default `true`).
    #[serde(default = "default_true")]
    pub current_page_first: bool,
    /// Active page name or display name used when `currentPageFirst` is `true`.
    #[serde(default)]
    pub active_page: Option<String>,
    /// Prepend a cover slide with report title and export timestamp.
    #[serde(default)]
    pub cover_slide: bool,
    /// Optional fixed RFC3339 timestamp for deterministic `docProps/core.xml` and cover slide.
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(default)]
    pub layout: LayoutMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportPptxOut {
    pub output_path: String,
    pub slide_count: usize,
    pub bytes_written: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// `export.print` — generates a multi-page PDF in a `print-job-<id>` folder
/// following Power BI Desktop's `PrintCommands.PrintReport` flow.
#[derive(Debug)]
pub struct ExportPrint;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportPrintParams {
    pub doc_id: String,
    #[serde(default)]
    pub report: Option<String>,
    /// Parent directory where `print-job-<id>/<report>.pdf` is written (defaults to `target/tmp`).
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    #[serde(default)]
    pub pages: Option<Vec<String>>,
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default = "default_true")]
    pub use_current_state: bool,
    /// Place the active page first before remaining visible pages (default `true`).
    #[serde(default = "default_true")]
    pub current_page_first: bool,
    /// Active page name or display name used when `currentPageFirst` is `true`.
    #[serde(default)]
    pub active_page: Option<String>,
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(default)]
    pub layout: LayoutMode,
    /// Open the generated PDF in the OS default viewer after 500 ms.
    #[serde(default)]
    pub open_after_export: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportPrintOut {
    pub output_path: String,
    pub print_job_dir: String,
    pub page_count: usize,
    pub bytes_written: u64,
    pub opened: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

static PRINT_JOB_SEQ: AtomicU64 = AtomicU64::new(1);

fn default_true() -> bool {
    true
}

fn select_export_pages(
    report: &pbi_model::Report,
    filter: Option<&[String]>,
    include_hidden: bool,
    current_page_first: bool,
    active_page: Option<&str>,
) -> Result<(Vec<usize>, Vec<String>), OpError> {
    if let Some(wanted) = filter {
        for target in wanted {
            let _ = resolve::page_index(report, Some(target.as_str()))?;
        }
    }
    let current_idx = match active_page {
        Some(target) => resolve::page_index(report, Some(target))?,
        None => 0,
    };
    let pages_filter = filter.unwrap_or(&[]);
    let (selected, warnings) = select_pages(
        report,
        current_idx,
        pages_filter,
        include_hidden,
        current_page_first,
    );
    let mut indices = Vec::with_capacity(selected.len());
    for page in selected {
        if let Some(idx) = report.pages.iter().position(|p| p.id == page.id) {
            indices.push(idx);
        }
    }
    if indices.is_empty() && filter.is_none() && !report.pages.is_empty() {
        indices.push(0);
    }
    Ok((indices, warnings))
}

struct RenderedScenes {
    title: String,
    scenes: Vec<(String, Scene)>,
    warnings: Vec<String>,
}

fn render_report_scenes(
    session: &pbi_session::Session,
    ri: usize,
    page_indices: &[usize],
    use_current_state: bool,
    layout: RenderMode,
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<RenderedScenes, OpError> {
    let revision = session.revision_snapshot();
    let report = resolve::report_in(&revision.document, ri)?;
    let theme = resolve::theme(session, ri);
    let env = QueryEnv::from_revision(&revision).for_report(&report, None);
    let mut scenes = Vec::with_capacity(page_indices.len());
    let mut warnings = Vec::new();

    for &pi in page_indices {
        if cancel.is_cancelled() {
            return Err(OpError::cancelled());
        }
        let page = report
            .pages
            .get(pi)
            .ok_or_else(|| OpError::not_found("no such page"))?;
        let state = if use_current_state {
            let (s, _) = InteractionState::from_page(page);
            s
        } else {
            InteractionState::default()
        };
        let opts = PageRenderOptions {
            frames: FrameOptions {
                mode: layout,
                ..FrameOptions::default()
            },
            limits: QueryLimits {
                cancel: cancel.clone(),
                ..QueryLimits::default()
            },
            ..PageRenderOptions::default()
        };
        let rendered = render_report_page(&env, &report, page, &theme, &state, &opts);
        if cancel.is_cancelled() {
            return Err(OpError::cancelled());
        }
        for v in &rendered.visuals {
            if let Some(err) = &v.error {
                warnings.push(format!("{} / {}: {}", page.display_name, v.name, err));
            }
        }
        scenes.push((page.display_name.clone(), rendered.scene));
    }

    Ok(RenderedScenes {
        title: report.name.clone(),
        scenes,
        warnings,
    })
}

impl Command for ExportPdf {
    type Params = ExportPdfParams;
    type Output = ExportPdfOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "export.pdf",
            title: "Export report to PDF",
            summary: "Renders report pages to a deterministic multi-page PDF document.",
            category: Category::Export,
            long_running: true,
            writes_files: true,
            examples: &[(
                "Export all visible pages",
                r#"{"docId": "d1", "outputPath": "target/tmp/report.pdf", "overwrite": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let out = check_output(ws.policy(), &p.output_path, p.overwrite)?;
        let entry = loaded_doc(ws, &p.doc_id, ctx).await?;
        let session = entry.session().clone();
        let ri = resolve::report_index(&session, p.report.as_deref())?;
        let (page_indices, mut warnings) = {
            let report = resolve::report_at(&session, ri)?;
            select_export_pages(
                &report,
                p.pages.as_deref(),
                p.include_hidden,
                p.current_page_first,
                p.active_page.as_deref(),
            )?
        };
        if page_indices.is_empty() {
            return Err(OpError::no_document("the report has no pages to export"));
        }
        let cancel = ctx.cancel_token().child_token();
        let dpi = p.dpi.unwrap_or(pbi_render::export::pdf::DEFAULT_PDF_DPI);
        let overwrite = p.overwrite;
        let use_current_state = p.use_current_state;
        let layout: RenderMode = p.layout.into();
        let now = p.now;
        let shown = out.path().to_string_lossy().into_owned();
        let page_count = page_indices.len();

        let (bytes_written, render_warnings) = tokio::task::spawn_blocking(move || {
            let RenderedScenes {
                title,
                scenes,
                warnings,
            } = render_report_scenes(
                &session,
                ri,
                &page_indices,
                use_current_state,
                layout,
                &cancel,
            )?;
            if cancel.is_cancelled() {
                return Err(OpError::cancelled());
            }
            let refs: Vec<ExportPage<'_>> = scenes
                .iter()
                .map(|(name, scene)| ExportPage {
                    name: name.as_str(),
                    scene,
                })
                .collect();
            let pdf_bytes = export_pdf(
                &refs,
                &PdfOptions {
                    dpi,
                    title: Some(title),
                    deterministic: true,
                    now,
                },
            )
            .map_err(|e| OpError::internal(format!("PDF export failed: {e}")))?;
            out.write_bytes(overwrite, &pdf_bytes)?;
            Ok::<_, OpError>((pdf_bytes.len() as u64, warnings))
        })
        .await??;
        warnings.extend(render_warnings);

        Ok(ExportPdfOut {
            output_path: shown,
            page_count,
            bytes_written,
            warnings,
        })
    }
}

impl Command for ExportPptx {
    type Params = ExportPptxParams;
    type Output = ExportPptxOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "export.pptx",
            title: "Export report to PowerPoint",
            summary: "Renders report pages into a deterministic OOXML PowerPoint (.pptx) deck.",
            category: Category::Export,
            long_running: true,
            writes_files: true,
            examples: &[(
                "Export all visible pages",
                r#"{"docId": "d1", "outputPath": "target/tmp/report.pptx", "overwrite": true}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let out = check_output(ws.policy(), &p.output_path, p.overwrite)?;
        let entry = loaded_doc(ws, &p.doc_id, ctx).await?;
        let session = entry.session().clone();
        let ri = resolve::report_index(&session, p.report.as_deref())?;
        let (page_indices, mut warnings) = {
            let report = resolve::report_at(&session, ri)?;
            select_export_pages(
                &report,
                p.pages.as_deref(),
                p.include_hidden,
                p.current_page_first,
                p.active_page.as_deref(),
            )?
        };
        if page_indices.is_empty() {
            return Err(OpError::no_document("the report has no pages to export"));
        }
        let cancel = ctx.cancel_token().child_token();
        let dpi = p.dpi.unwrap_or(pbi_render::export::pptx::DEFAULT_PPTX_DPI);
        let overwrite = p.overwrite;
        let use_current_state = p.use_current_state;
        let layout: RenderMode = p.layout.into();
        let cover_slide = p.cover_slide;
        let now = p.now;
        let shown = out.path().to_string_lossy().into_owned();
        let slide_count = if cover_slide {
            page_indices.len() + 1
        } else {
            page_indices.len()
        };

        let (bytes_written, render_warnings) = tokio::task::spawn_blocking(move || {
            let RenderedScenes {
                title,
                scenes,
                warnings,
            } = render_report_scenes(
                &session,
                ri,
                &page_indices,
                use_current_state,
                layout,
                &cancel,
            )?;
            if cancel.is_cancelled() {
                return Err(OpError::cancelled());
            }
            let refs: Vec<ExportPage<'_>> = scenes
                .iter()
                .map(|(name, scene)| ExportPage {
                    name: name.as_str(),
                    scene,
                })
                .collect();
            let pptx_bytes = export_pptx(
                &refs,
                &PptxOptions {
                    dpi,
                    title: Some(title),
                    cover_slide,
                    now,
                },
            )
            .map_err(|e| OpError::internal(format!("PPTX export failed: {e}")))?;
            out.write_bytes(overwrite, &pptx_bytes)?;
            Ok::<_, OpError>((pptx_bytes.len() as u64, warnings))
        })
        .await??;
        warnings.extend(render_warnings);

        Ok(ExportPptxOut {
            output_path: shown,
            slide_count,
            bytes_written,
            warnings,
        })
    }
}

fn safe_report_filename(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim().trim_matches('.');
    if trimmed.is_empty() {
        "report.pdf".to_owned()
    } else {
        format!("{trimmed}.pdf")
    }
}

fn open_pdf_in_viewer(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

impl Command for ExportPrint {
    type Params = ExportPrintParams;
    type Output = ExportPrintOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "export.print",
            title: "Print report (PDF)",
            summary: "Renders report pages to a print-job PDF and optionally opens it in the system viewer.",
            category: Category::Export,
            long_running: true,
            writes_files: true,
            examples: &[(
                "Generate print PDF",
                r#"{"docId": "d1", "outputDir": "target/tmp"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let base_dir = p.output_dir.unwrap_or_else(|| PathBuf::from("target/tmp"));
        let job_id = PRINT_JOB_SEQ.fetch_add(1, Ordering::Relaxed);
        let job_dir = base_dir.join(format!("print-job-{job_id}"));
        let out_dir = check_out_dir_target(ws.policy(), &job_dir, true)?;

        let entry = loaded_doc(ws, &p.doc_id, ctx).await?;
        let session = entry.session().clone();
        let ri = resolve::report_index(&session, p.report.as_deref())?;
        let (page_indices, report_name, mut warnings) = {
            let report = resolve::report_at(&session, ri)?;
            let (indices, warnings) = select_export_pages(
                &report,
                p.pages.as_deref(),
                p.include_hidden,
                p.current_page_first,
                p.active_page.as_deref(),
            )?;
            (indices, report.name.clone(), warnings)
        };
        if page_indices.is_empty() {
            return Err(OpError::no_document("the report has no pages to print"));
        }

        let pdf_filename = safe_report_filename(&report_name);
        let out_file = out_dir.child(Path::new(&pdf_filename));
        let print_job_dir = out_dir.path().to_string_lossy().into_owned();
        let output_path_buf = out_file.path().to_path_buf();
        let shown = output_path_buf.to_string_lossy().into_owned();

        let cancel = ctx.cancel_token().child_token();
        let dpi = p.dpi.unwrap_or(pbi_render::export::pdf::DEFAULT_PDF_DPI);
        let use_current_state = p.use_current_state;
        let layout: RenderMode = p.layout.into();
        let page_count = page_indices.len();

        let (bytes_written, render_warnings) = tokio::task::spawn_blocking(move || {
            let RenderedScenes {
                title,
                scenes,
                warnings,
            } = render_report_scenes(
                &session,
                ri,
                &page_indices,
                use_current_state,
                layout,
                &cancel,
            )?;
            if cancel.is_cancelled() {
                return Err(OpError::cancelled());
            }
            let refs: Vec<ExportPage<'_>> = scenes
                .iter()
                .map(|(name, scene)| ExportPage {
                    name: name.as_str(),
                    scene,
                })
                .collect();
            let pdf_bytes = export_pdf(
                &refs,
                &PdfOptions {
                    dpi,
                    title: Some(title),
                    deterministic: true,
                    now: None,
                },
            )
            .map_err(|e| OpError::internal(format!("Print PDF generation failed: {e}")))?;
            out_file.write_bytes(true, &pdf_bytes)?;
            Ok::<_, OpError>((pdf_bytes.len() as u64, warnings))
        })
        .await??;
        warnings.extend(render_warnings);

        let opened = if p.open_after_export {
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                open_pdf_in_viewer(&output_path_buf);
            });
            true
        } else {
            false
        };

        Ok(ExportPrintOut {
            output_path: shown,
            print_job_dir,
            page_count,
            bytes_written,
            opened,
            warnings,
        })
    }
}
