//! Google Sheets connector (independent implementation).
//!
//! Reference behaviour recovered from the original extension source
//! GoogleSheets.pq `[Version = "1.0.6"]` (docs/SPEC.md §5, EVIDENCE E-GS-*):
//!
//! | aspect | original | here |
//! |---|---|---|
//! | URL check | must start with `https://docs.google.com/spreadsheets/d/`; id = `Text.Split(url,"/"){5}` | same rule |
//! | metadata | `GET v4/spreadsheets/{id}?fields=sheets/properties,namedRanges` | same |
//! | navigation | sheets (ItemKind "Table") + named ranges ("DefinedName"), key {name, ItemKind} | same |
//! | sheet data | ONE request per sheet: `ranges={title}!A1:{lastCol}{rowCount}` with `fields=sheets/data/rowData/values/effectiveFormat/numberFormat,sheets/data/rowData/values/effectiveValue` | `Faithful` mode does the same; `Chunked` mode splits rows into bounded ranges |
//! | named range defaults | missing indexes -> sheetId 0, cols 0..18278, rows 0..5,000,000 | same |
//! | cell typing | numberFormat.type DATE/TIME/DATE_TIME -> Date.From/Time.From/DateTime.From(serial), other -> number; stringValue -> text; boolValue -> logical; errorValue -> cell error DataFormat.Error | same |
//! | empty cells | `""` (empty text, not null); short rows padded with empty cells to the widest row | same (`empty_as_null` option to use null) |
//! | errors | ManualStatusHandling {400,403,404,500,503} -> DataSource.Error(error.message) (so 503 is NOT retried); others go through the engine retry policy (429 retried up to 6 times) | same in Faithful mode; Chunked mode also retries 503 |
//! | headers / types | not done by the connector (Power Query UI adds Promote Headers / Changed Type) | done by `types::promote_headers` / `apply_detected_types` in the engine |
//! | folding / DirectQuery | none: full grid downloaded even for previews | no folding of filters; previews and `Take` bound the requested range (improvement) |

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::query::Step;
use crate::connect::sdk::*;
use crate::connect::types::{serial_to_date, serial_to_datetime, serial_to_time};
use crate::connect::value::{CellError, Schema, Table, Value};
use serde::Deserialize;
use std::sync::Arc;

pub const KIND: &str = "GoogleSheets";
pub const URL_PREFIX: &str = "https://docs.google.com/spreadsheets/d/";
pub const API_BASE: &str = "https://sheets.googleapis.com/v4/spreadsheets/";
pub const META_FIELDS: &str = "sheets/properties,namedRanges";
pub const DATA_FIELDS: &str = "sheets/data/rowData/values/effectiveFormat/numberFormat,sheets/data/rowData/values/effectiveValue";
pub const MANUAL_STATUS: [u16; 5] = [400, 403, 404, 500, 503];
pub const NAMED_RANGE_DEFAULT_END_COL: u32 = 18278;
pub const NAMED_RANGE_DEFAULT_END_ROW: u32 = 5_000_000;
pub const DEFAULT_CHUNK_ROWS: u32 = 25_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FetchMode {
    Faithful,
    Chunked { rows: u32 },
}

pub struct GoogleSheetsConnector {
    pub transport: Arc<dyn Transport>,
    pub api_base: String,
    pub mode: FetchMode,
    pub empty_as_null: bool,
    pub retry: RetryPolicy,
}

impl std::fmt::Debug for GoogleSheetsConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleSheetsConnector")
            .field("api_base", &self.api_base)
            .field("mode", &self.mode)
            .finish_non_exhaustive()
    }
}

impl GoogleSheetsConnector {
    pub fn new(transport: Arc<dyn Transport>) -> Self {
        GoogleSheetsConnector {
            transport,
            api_base: API_BASE.into(),
            mode: FetchMode::Chunked {
                rows: DEFAULT_CHUNK_ROWS,
            },
            empty_as_null: false,
            retry: RetryPolicy::default(),
        }
    }
}

/// Spreadsheet id from a URL, with the original's acceptance rule.
pub fn spreadsheet_id(url: &str) -> Result<String> {
    let url = url.trim();
    if !url.starts_with(URL_PREFIX) {
        return Err(ConnectorError::Expression("We couldn't find a spreadsheet at this URL. Use a URL that starts with https://docs.google.com/spreadsheets/d/".into()));
    }
    let id = url.split('/').nth(5).unwrap_or("");
    let id = id.split(['?', '#']).next().unwrap_or("");
    if id.is_empty() {
        return Err(ConnectorError::Expression(
            "The URL does not contain a spreadsheet id".into(),
        ));
    }
    Ok(id.to_string())
}

/// 1-based column index -> A1 letters (`CalculateColumn` in the original).
pub fn column_letters(mut index: u32) -> String {
    let mut s = Vec::new();
    while index > 0 {
        let rem = (index - 1) % 26;
        s.push((b'A' + rem as u8) as char);
        index = (index - rem - 1) / 26;
    }
    s.iter().rev().collect()
}

fn a1_sheet(title: &str) -> String {
    format!("'{}'", title.replace('\'', "''"))
}

// ---------------------------------------------------------------- API shapes

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GridProperties {
    #[serde(default)]
    pub row_count: u32,
    #[serde(default)]
    pub column_count: u32,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SheetProperties {
    #[serde(default)]
    pub sheet_id: i64,
    pub title: String,
    #[serde(default)]
    pub sheet_type: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    pub grid_properties: Option<GridProperties>,
}

#[derive(Debug, Deserialize)]
struct SheetMeta {
    properties: SheetProperties,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct GridRange {
    pub sheet_id: Option<i64>,
    pub start_row_index: Option<u32>,
    pub end_row_index: Option<u32>,
    pub start_column_index: Option<u32>,
    pub end_column_index: Option<u32>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NamedRange {
    pub named_range_id: String,
    pub name: String,
    #[serde(default)]
    pub range: GridRange,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpreadsheetMeta {
    #[serde(default)]
    sheets: Vec<SheetMeta>,
    #[serde(default)]
    named_ranges: Vec<NamedRange>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ExtendedValue {
    number_value: Option<f64>,
    string_value: Option<String>,
    bool_value: Option<bool>,
    error_value: Option<ErrorValue>,
}
#[derive(Debug, Deserialize)]
struct ErrorValue {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    message: String,
}
#[derive(Debug, Deserialize)]
struct NumberFormat {
    #[serde(rename = "type", default)]
    kind: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CellFormat {
    number_format: Option<NumberFormat>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CellData {
    effective_value: Option<ExtendedValue>,
    effective_format: Option<CellFormat>,
}
#[derive(Debug, Deserialize)]
struct RowData {
    #[serde(default)]
    values: Vec<CellData>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GridData {
    #[serde(default)]
    row_data: Vec<RowData>,
}
#[derive(Debug, Deserialize)]
struct DataSheet {
    #[serde(default)]
    data: Vec<GridData>,
}
#[derive(Debug, Deserialize)]
struct DataResponse {
    #[serde(default)]
    sheets: Vec<DataSheet>,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    error: ApiErrorBody,
}
#[derive(Debug, Deserialize)]
struct ApiErrorBody {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    status: String,
}

fn convert_cell(c: &CellData, empty_as_null: bool) -> Value {
    let empty = || {
        if empty_as_null {
            Value::Null
        } else {
            Value::Text(String::new())
        }
    };
    let Some(v) = &c.effective_value else {
        return empty();
    };
    let fmt = c
        .effective_format
        .as_ref()
        .and_then(|f| f.number_format.as_ref())
        .map(|n| n.kind.as_str())
        .unwrap_or("");
    if let Some(n) = v.number_value {
        return match fmt {
            "DATE" => serial_to_date(n).map(Value::Date),
            "TIME" => serial_to_time(n).map(Value::Time),
            "DATE_TIME" => serial_to_datetime(n).map(Value::DateTime),
            _ => Some(Value::Number(n)),
        }
        .unwrap_or_else(|| {
            Value::Error(Box::new(CellError {
                reason: "DataFormat.Error".into(),
                message: format!("invalid serial date {n}"),
            }))
        });
    }
    if let Some(s) = &v.string_value {
        return Value::Text(s.clone());
    }
    if let Some(b) = v.bool_value {
        return Value::Logical(b);
    }
    if let Some(e) = &v.error_value {
        return Value::Error(Box::new(CellError {
            reason: "DataFormat.Error".into(),
            message: format!("{}: {}", e.kind, e.message),
        }));
    }
    Value::Error(Box::new(CellError {
        reason: "Expression.Error".into(),
        message: "Invalid effective value".into(),
    }))
}

impl GoogleSheetsConnector {
    fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        url: &str,
        ctx: &Context,
        retry_503: bool,
    ) -> Result<(T, usize)> {
        let token = match &ctx.credential {
            Some(Credential::OAuth { access_token, .. }) => access_token.clone(),
            Some(Credential::Key { key }) => {
                // API key access works for link-shared/public sheets.
                return self.get_json_inner(
                    &format!(
                        "{url}{}key={}",
                        if url.contains('?') { "&" } else { "?" },
                        key
                    ),
                    None,
                    ctx,
                    retry_503,
                );
            }
            _ => {
                return Err(ConnectorError::Credential(format!(
                    "{KIND}: sign in with a Google account"
                )));
            }
        };
        self.get_json_inner(url, Some(&token), ctx, retry_503)
    }

    fn get_json_inner<T: for<'de> Deserialize<'de>>(
        &self,
        url: &str,
        token: Option<&str>,
        ctx: &Context,
        retry_503: bool,
    ) -> Result<(T, usize)> {
        let mut req = HttpRequest::get(url).header("Accept", "application/json");
        if let Some(t) = token {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
        req.manual_status = MANUAL_STATUS
            .iter()
            .copied()
            .filter(|s| !(retry_503 && *s == 503))
            .collect();
        let resp = send_with_retry(
            self.transport.as_ref(),
            &req,
            &self.retry,
            &ctx.cancel,
            ctx.diagnostics,
        )?;
        if resp.status != 200 {
            let msg = serde_json::from_slice::<ApiError>(&resp.body)
                .map(|e| format!("{} ({} {})", e.error.message, e.error.code, e.error.status))
                .unwrap_or_else(|_| format!("HTTP {}", resp.status));
            return Err(match resp.status {
                401 | 403 => ConnectorError::Credential(format!("{KIND}: {msg}")),
                _ => ConnectorError::DataSource(msg),
            });
        }
        let n = resp.body.len();
        let v = serde_json::from_slice::<T>(&resp.body).map_err(|e| {
            ConnectorError::DataFormat(format!("unexpected Google Sheets response: {e}"))
        })?;
        Ok((v, n))
    }

    fn metadata(&self, id: &str, ctx: &Context) -> Result<SpreadsheetMeta> {
        let url = format!("{}{}?fields={}", self.api_base, id, META_FIELDS);
        Ok(self.get_json::<SpreadsheetMeta>(&url, ctx, false)?.0)
    }

    fn fetch_range(&self, id: &str, range: &str, ctx: &Context) -> Result<(Vec<RowData>, usize)> {
        let url = format!(
            "{}{}?ranges={}&fields={}",
            self.api_base,
            id,
            percent_encoding::utf8_percent_encode(range, percent_encoding::NON_ALPHANUMERIC),
            DATA_FIELDS
        );
        let retry_503 = !matches!(self.mode, FetchMode::Faithful);
        let (resp, n) = self.get_json::<DataResponse>(&url, ctx, retry_503)?;
        let rows = resp
            .sheets
            .into_iter()
            .next()
            .and_then(|s| s.data.into_iter().next())
            .map(|g| g.row_data)
            .unwrap_or_default();
        Ok((rows, n))
    }

    /// Fetch a rectangular block (0-based start row inclusive, end row exclusive).
    #[allow(clippy::too_many_arguments)]
    fn fetch_block(
        &self,
        id: &str,
        title: &str,
        start_row: u32,
        end_row: u32,
        start_col: u32,
        end_col: u32,
        ctx: &Context,
    ) -> Result<(Vec<Vec<Value>>, usize, usize)> {
        let sheet = a1_sheet(title);
        let mut ranges = vec![];
        match self.mode {
            FetchMode::Faithful => ranges.push((start_row, end_row)),
            FetchMode::Chunked { rows } => {
                let mut s = start_row;
                while s < end_row {
                    let e = (s + rows.max(1)).min(end_row);
                    ranges.push((s, e));
                    s = e;
                }
            }
        }
        let mut out: Vec<Vec<Value>> = Vec::new();
        let (mut requests, mut bytes) = (0, 0);
        for (s, e) in ranges {
            ctx.cancel.check()?;
            let range = format!(
                "{sheet}!{}{}:{}{}",
                column_letters(start_col + 1),
                s + 1,
                column_letters(end_col),
                e
            );
            let (rows, n) = self.fetch_range(id, &range, ctx)?;
            requests += 1;
            bytes += n;
            ctx.diagnostics.trace(
                "GoogleSheets/Range",
                format!("{range} rows={} bytes={n}", rows.len()),
            );
            let got = rows.len();
            out.extend(rows.into_iter().map(|r| {
                r.values
                    .iter()
                    .map(|c| convert_cell(c, self.empty_as_null))
                    .collect::<Vec<_>>()
            }));
            // The API omits trailing empty rows; once a chunk comes back short, later chunks are empty too
            // unless there are blank rows in the middle, so keep going only if this chunk was full.
            if got < (e - s) as usize && matches!(self.mode, FetchMode::Chunked { .. }) {
                // pad the gap so row positions stay aligned if later data exists
                let probe_more = e < end_row;
                if !probe_more {
                    break;
                }
                out.resize(out.len() + ((e - s) as usize - got), vec![]);
            }
        }
        // Trim trailing all-empty padding rows introduced above.
        while out.last().map(|r| r.is_empty()).unwrap_or(false) {
            out.pop();
        }
        // Pad every row to the widest (GetPaddedRowsData).
        let width = out.iter().map(|r| r.len()).max().unwrap_or(0);
        let pad = if self.empty_as_null {
            Value::Null
        } else {
            Value::Text(String::new())
        };
        for r in out.iter_mut() {
            r.resize(width, pad.clone());
        }
        Ok((out, requests, bytes))
    }
}

impl Connector for GoogleSheetsConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND.into(),
            version: "1.0.6-compatible".into(),
            publish: PublishInfo {
                name: "Google Sheets".into(),
                category: "Online Services".into(),
                description: "Import worksheets and named ranges from a Google Sheets spreadsheet"
                    .into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::OAuth, AuthKind::Key],
            capabilities: Capabilities {
                folding: false,
                direct_query: false,
                native_query: false,
                schema_discovery: true,
                relationships: false,
                parallel_partitions: false,
            },
            params: vec![ParamSpec {
                key: "url".into(),
                caption: "URL".into(),
                required: true,
                advanced: false,
                sample: "https://docs.google.com/spreadsheets/d/<id>".into(),
            }],
        }
    }

    /// Credential scope = the URL as typed (`MakeResourcePath = (url) => url` in the original).
    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let url = params
            .get("url")
            .ok_or_else(|| ConnectorError::Expression("url is required".into()))?;
        spreadsheet_id(url)?;
        Ok(DataSourceRef::new(KIND, url.trim()))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context) -> Result<()> {
        let id = spreadsheet_id(params.get("url").map(|s| s.as_str()).unwrap_or(""))?;
        self.metadata(&id, ctx).map(|_| ())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context) -> Result<NavNode> {
        let id = spreadsheet_id(params.get("url").map(|s| s.as_str()).unwrap_or(""))?;
        let meta = self.metadata(&id, ctx)?;
        let mut children: Vec<NavNode> = meta
            .sheets
            .iter()
            .filter(|s| s.properties.sheet_type.as_deref().unwrap_or("GRID") == "GRID")
            .map(|s| {
                NavNode::leaf(
                    &s.properties.title,
                    vec!["Table".into(), s.properties.title.clone()],
                    ItemKind::Sheet,
                )
            })
            .collect();
        children.extend(meta.named_ranges.iter().map(|r| {
            NavNode::leaf(
                &r.name,
                vec!["DefinedName".into(), r.name.clone()],
                ItemKind::DefinedName,
            )
        }));
        Ok(NavNode::folder(&id, vec![], ItemKind::Folder, children))
    }

    fn schema(&self, params: &ConnectionParams, item: &[String], ctx: &Context) -> Result<Schema> {
        let req = ExecRequest {
            item: item.to_vec(),
            plan: Default::default(),
            row_limit: Some(1),
        };
        Ok(self.execute(params, &req, ctx)?.table.schema)
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context,
    ) -> Result<ExecOutcome> {
        let id = spreadsheet_id(params.get("url").map(|s| s.as_str()).unwrap_or(""))?;
        let meta = self.metadata(&id, ctx)?;
        let (kind, name) = match req.item.as_slice() {
            [k, n] => (k.as_str(), n.as_str()),
            [n] => ("Table", n.as_str()),
            _ => {
                return Err(ConnectorError::Expression(
                    "expected [ItemKind, name]".into(),
                ));
            }
        };
        // The only "folding" available: a leading Take bounds the requested rows.
        let mut folded = 0;
        let mut limit = req.row_limit;
        if let Some(Step::Take(n)) = req.plan.steps.first()
            && !matches!(self.mode, FetchMode::Faithful)
        {
            limit = Some(limit.map_or(*n, |l| l.min(*n)));
            folded = 1;
        }
        let (title, sr, er, sc, ec) = if kind == "DefinedName" {
            let r = meta
                .named_ranges
                .iter()
                .find(|r| r.name == name)
                .ok_or_else(|| {
                    ConnectorError::Expression(format!(
                        "The key didn't match any rows in the table: {name}"
                    ))
                })?;
            let sheet_id = r.range.sheet_id.unwrap_or(0);
            let s = meta
                .sheets
                .iter()
                .find(|s| s.properties.sheet_id == sheet_id)
                .ok_or_else(|| {
                    ConnectorError::DataSource("named range points to a missing sheet".into())
                })?;
            (
                s.properties.title.clone(),
                r.range.start_row_index.unwrap_or(0),
                r.range.end_row_index.unwrap_or(NAMED_RANGE_DEFAULT_END_ROW),
                r.range.start_column_index.unwrap_or(0),
                r.range
                    .end_column_index
                    .unwrap_or(NAMED_RANGE_DEFAULT_END_COL),
            )
        } else {
            let s = meta
                .sheets
                .iter()
                .find(|s| s.properties.title == name)
                .ok_or_else(|| {
                    ConnectorError::Expression(format!(
                        "The key didn't match any rows in the table: {name}"
                    ))
                })?;
            let g = s
                .properties
                .grid_properties
                .clone()
                .unwrap_or(GridProperties {
                    row_count: 0,
                    column_count: 0,
                });
            (
                s.properties.title.clone(),
                0,
                g.row_count,
                0,
                g.column_count,
            )
        };
        let er = match (limit, self.mode) {
            (Some(l), FetchMode::Chunked { .. }) => er.min(sr + l as u32),
            _ => er,
        };
        if er <= sr || ec <= sc {
            return Ok(ExecOutcome {
                table: Table::from_rows(vec![]),
                folded_steps: folded,
                native_query: None,
                requests: 1,
                bytes: 0,
            });
        }
        let (rows, requests, bytes) = self.fetch_block(&id, &title, sr, er, sc, ec, ctx)?;
        let mut table = Table::from_rows(rows);
        if let Some(l) = limit {
            table.rows.truncate(l);
        }
        Ok(ExecOutcome {
            table,
            folded_steps: folded,
            native_query: None,
            requests: requests + 1,
            bytes,
        })
    }
}

/// Build a synthetic `spreadsheets.get` data response (tests / benchmark / demo).
pub fn synthetic_data_response(rows: &[Vec<serde_json::Value>]) -> serde_json::Value {
    let row_data: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| serde_json::json!({ "values": r }))
        .collect();
    serde_json::json!({ "sheets": [ { "data": [ { "rowData": row_data } ] } ] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{MockTransport, json_response};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const URL: &str = "https://docs.google.com/spreadsheets/d/abc123/edit#gid=0";

    fn mock(log: Arc<AtomicUsize>) -> Arc<dyn Transport> {
        Arc::new(MockTransport {
            handler: Box::new(move |req| {
                log.fetch_add(1, Ordering::SeqCst);
                assert_eq!(
                    req.headers.get("Authorization").map(|s| s.as_str()),
                    Some("Bearer tok")
                );
                if req.url.contains("fields=sheets/properties") {
                    return Ok(json_response(
                        200,
                        &serde_json::json!({
                            "sheets": [
                              {"properties": {"sheetId": 0, "title": "Vendas", "gridProperties": {"rowCount": 1000, "columnCount": 4}}},
                              {"properties": {"sheetId": 7, "title": "Chart", "sheetType": "OBJECT"}}
                            ],
                            "namedRanges": [ {"namedRangeId": "n1", "name": "Header", "range": {"sheetId": 0, "endRowIndex": 1, "endColumnIndex": 2}} ]
                        }),
                    ));
                }
                let decoded = percent_encoding::percent_decode_str(&req.url)
                    .decode_utf8_lossy()
                    .to_string();
                assert!(decoded.contains("fields=sheets/data/rowData/values/effectiveFormat/numberFormat,sheets/data/rowData/values/effectiveValue"));
                let rows = vec![
                    vec![
                        serde_json::json!({"effectiveValue": {"stringValue": "Data"}}),
                        serde_json::json!({"effectiveValue": {"stringValue": "Valor"}}),
                        serde_json::json!({"effectiveValue": {"stringValue": "Ok"}}),
                        serde_json::json!({"effectiveValue": {"stringValue": "Pct"}}),
                    ],
                    vec![
                        serde_json::json!({"effectiveValue": {"numberValue": 45292.0}, "effectiveFormat": {"numberFormat": {"type": "DATE"}}}),
                        serde_json::json!({"effectiveValue": {"numberValue": 1234.5}, "effectiveFormat": {"numberFormat": {"type": "CURRENCY"}}}),
                        serde_json::json!({"effectiveValue": {"boolValue": true}}),
                        serde_json::json!({"effectiveValue": {"numberValue": 0.125}, "effectiveFormat": {"numberFormat": {"type": "PERCENT"}}}),
                    ],
                    vec![
                        serde_json::json!({"effectiveValue": {"errorValue": {"type": "DIVIDE_BY_ZERO", "message": "div"}}}),
                    ],
                ];
                if decoded.contains("!A1:B1") {
                    return Ok(json_response(200, &synthetic_data_response(&rows[..1])));
                }
                Ok(json_response(200, &synthetic_data_response(&rows)))
            }),
        })
    }

    fn ctx(d: &Diagnostics) -> Context<'_> {
        Context {
            credential: Some(Credential::OAuth {
                access_token: "tok".into(),
                refresh_token: None,
                expires_at_unix: None,
            }),
            cancel: CancellationToken::new(),
            diagnostics: d,
        }
    }

    fn params() -> ConnectionParams {
        [("url".to_string(), URL.to_string())].into_iter().collect()
    }

    #[test]
    fn url_rules_and_columns() {
        assert_eq!(spreadsheet_id(URL).unwrap(), "abc123");
        assert!(spreadsheet_id("https://example.com/spreadsheets/d/x").is_err());
        assert_eq!(column_letters(1), "A");
        assert_eq!(column_letters(26), "Z");
        assert_eq!(column_letters(27), "AA");
        assert_eq!(column_letters(18278), "ZZZ");
    }

    #[test]
    fn navigation_lists_grid_sheets_and_named_ranges() {
        let d = Diagnostics::default();
        let c = GoogleSheetsConnector::new(mock(Arc::new(AtomicUsize::new(0))));
        let nav = c.navigate(&params(), &ctx(&d)).unwrap();
        let names: Vec<_> = nav
            .children
            .iter()
            .map(|n| (n.name.as_str(), n.kind))
            .collect();
        assert_eq!(
            names,
            vec![
                ("Vendas", ItemKind::Sheet),
                ("Header", ItemKind::DefinedName)
            ]
        );
    }

    #[test]
    fn cell_typing_padding_and_errors() {
        let d = Diagnostics::default();
        let c = GoogleSheetsConnector {
            mode: FetchMode::Faithful,
            ..GoogleSheetsConnector::new(mock(Arc::new(AtomicUsize::new(0))))
        };
        let out = c
            .execute(
                &params(),
                &ExecRequest {
                    item: vec!["Table".into(), "Vendas".into()],
                    plan: Default::default(),
                    row_limit: None,
                },
                &ctx(&d),
            )
            .unwrap();
        let t = out.table;
        assert_eq!(t.column_count(), 4);
        assert_eq!(
            t.rows[1][0],
            Value::Date(chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap())
        );
        assert_eq!(t.rows[1][1], Value::Number(1234.5));
        assert_eq!(t.rows[1][2], Value::Logical(true));
        assert_eq!(t.rows[1][3], Value::Number(0.125));
        assert!(matches!(&t.rows[2][0], Value::Error(e) if e.reason == "DataFormat.Error"));
        assert_eq!(
            t.rows[2][3],
            Value::Text(String::new()),
            "padded with empty text like the original"
        );
        assert_eq!(out.requests, 2, "metadata + one full-grid request");
    }

    #[test]
    fn named_range_bounds() {
        let d = Diagnostics::default();
        let c = GoogleSheetsConnector::new(mock(Arc::new(AtomicUsize::new(0))));
        let out = c
            .execute(
                &params(),
                &ExecRequest {
                    item: vec!["DefinedName".into(), "Header".into()],
                    plan: Default::default(),
                    row_limit: None,
                },
                &ctx(&d),
            )
            .unwrap();
        assert_eq!(out.table.row_count(), 1);
    }

    #[test]
    fn chunked_mode_splits_requests() {
        let d = Diagnostics::default();
        let log = Arc::new(AtomicUsize::new(0));
        let c = GoogleSheetsConnector {
            mode: FetchMode::Chunked { rows: 3 },
            ..GoogleSheetsConnector::new(mock(log.clone()))
        };
        // mock returns 3 rows for every range -> a full chunk, so chunking continues to the grid end
        let out = c
            .execute(
                &params(),
                &ExecRequest {
                    item: vec!["Table".into(), "Vendas".into()],
                    plan: Default::default(),
                    row_limit: Some(9),
                },
                &ctx(&d),
            )
            .unwrap();
        assert_eq!(out.requests, 1 + 3);
        assert_eq!(out.table.row_count(), 9);
    }

    #[test]
    fn missing_credentials() {
        let d = Diagnostics::default();
        let c = GoogleSheetsConnector::new(mock(Arc::new(AtomicUsize::new(0))));
        let cx = Context {
            credential: None,
            cancel: CancellationToken::new(),
            diagnostics: &d,
        };
        assert!(matches!(
            c.navigate(&params(), &cx),
            Err(ConnectorError::Credential(_))
        ));
    }

    #[test]
    fn api_error_is_normalized() {
        let t: Arc<dyn Transport> = Arc::new(MockTransport {
            handler: Box::new(|_| {
                Ok(json_response(
                    404,
                    &serde_json::json!({"error": {"code": 404, "message": "Requested entity was not found.", "status": "NOT_FOUND"}}),
                ))
            }),
        });
        let d = Diagnostics::default();
        let c = GoogleSheetsConnector::new(t);
        let e = c.navigate(&params(), &ctx(&d)).unwrap_err();
        assert!(
            matches!(&e, ConnectorError::DataSource(m) if m.contains("Requested entity was not found"))
        );
    }
}
