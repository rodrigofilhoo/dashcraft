//! REST / JSON API connector (`Web.Contents` + `Json.Document` equivalent).
//!
//! Shared pieces mirror Power Query's Web stack: one HTTP transport with the
//! recovered retry policy, credential kinds Anonymous / Basic / Key
//! (`ApiKeyName` sends the key as a query parameter — option name verified in
//! MashupEngine.dll) / OAuth bearer, `Headers`, `RelativePath`,
//! `ManualStatusHandling`. Pagination (next-link or offset) is generic here;
//! in Power Query each connector writes its own paging loop in M.

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};
use base64::Engine;
use std::sync::Arc;

pub const KIND: &str = "Web";
pub const MAX_PAGES: usize = 10_000;

pub struct RestConnector {
    pub transport: Arc<dyn Transport>,
    pub retry: RetryPolicy,
}

impl std::fmt::Debug for RestConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestConnector").finish_non_exhaustive()
    }
}

fn get_path<'a>(v: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    if path.is_empty() {
        return Some(v);
    }
    path.split('.').try_fold(v, |cur, k| cur.get(k))
}

pub fn json_to_value(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Logical(*b),
        serde_json::Value::Number(n) => n
            .as_i64()
            .map(Value::Int64)
            .unwrap_or_else(|| Value::Number(n.as_f64().unwrap_or(f64::NAN))),
        serde_json::Value::String(s) => Value::Text(s.clone()),
        other => Value::Text(other.to_string()),
    }
}

/// Records -> table; columns = union of keys in first-seen order (Table.FromRecords with MissingField.UseNull).
pub fn records_to_table(records: &[serde_json::Value]) -> Table {
    let mut names: Vec<String> = vec![];
    for r in records {
        if let Some(o) = r.as_object() {
            for k in o.keys() {
                if !names.contains(k) {
                    names.push(k.clone());
                }
            }
        }
    }
    if names.is_empty() {
        // array of scalars -> single column
        return Table::new(
            Schema::new(vec![Column::new("Value", DataType::Any)]),
            records.iter().map(|v| vec![json_to_value(v)]).collect(),
        );
    }
    let rows = records
        .iter()
        .map(|r| {
            names
                .iter()
                .map(|n| r.get(n).map(json_to_value).unwrap_or(Value::Null))
                .collect()
        })
        .collect();
    Table::new(
        Schema::new(
            names
                .into_iter()
                .map(|n| Column::new(n, DataType::Any))
                .collect(),
        ),
        rows,
    )
}

impl RestConnector {
    pub fn new(transport: Arc<dyn Transport>) -> Self {
        RestConnector {
            transport,
            retry: RetryPolicy::default(),
        }
    }

    fn build(&self, url: &str, params: &ConnectionParams, ctx: &Context) -> Result<HttpRequest> {
        let mut url = url.to_string();
        let mut req;
        match &ctx.credential {
            Some(Credential::Key { key }) => {
                if let Some(name) = params.get("ApiKeyName").filter(|n| !n.is_empty()) {
                    let sep = if url.contains('?') { '&' } else { '?' };
                    let enc = |s: &str| {
                        url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>()
                    };
                    url = format!("{url}{sep}{}={}", enc(name), enc(key));
                    req = HttpRequest::get(&url);
                } else {
                    req = HttpRequest::get(&url).header(
                        params
                            .get("ApiKeyHeader")
                            .map(|s| s.as_str())
                            .unwrap_or("X-API-Key"),
                        key,
                    );
                }
            }
            Some(Credential::UsernamePassword { username, password }) => {
                let b = base64::engine::general_purpose::STANDARD
                    .encode(format!("{username}:{password}"));
                req = HttpRequest::get(&url).header("Authorization", &format!("Basic {b}"));
            }
            Some(Credential::OAuth { access_token, .. }) => {
                req = HttpRequest::get(&url)
                    .header("Authorization", &format!("Bearer {access_token}"))
            }
            Some(Credential::Anonymous) | None => req = HttpRequest::get(&url),
            Some(Credential::Windows) => {
                return Err(ConnectorError::NotSupported(
                    "Windows authentication for Web sources".into(),
                ));
            }
        }
        req = req.header("Accept", "application/json");
        if let Some(h) = params.get("Headers") {
            // "Name: value; Other: value"
            for part in h.split(';') {
                if let Some((k, v)) = part.split_once(':') {
                    req = req.header(k.trim(), v.trim());
                }
            }
        }
        Ok(req)
    }

    fn fetch_all(
        &self,
        params: &ConnectionParams,
        ctx: &Context,
        limit: Option<usize>,
    ) -> Result<(Table, usize, usize)> {
        let base = params
            .get("url")
            .ok_or_else(|| ConnectorError::Expression("url is required".into()))?;
        let url = match params.get("RelativePath") {
            Some(rp) if !rp.is_empty() => format!(
                "{}/{}",
                base.trim_end_matches('/'),
                rp.trim_start_matches('/')
            ),
            _ => base.clone(),
        };
        let records_path = params.get("RecordsPath").cloned().unwrap_or_default();
        let next_path = params.get("NextLinkPath").cloned().unwrap_or_default();
        let page_size: Option<usize> = params.get("PageSize").and_then(|s| s.parse().ok());
        let offset_param = params
            .get("OffsetParam")
            .cloned()
            .unwrap_or_else(|| "offset".into());
        let mut all: Vec<serde_json::Value> = vec![];
        let (mut requests, mut bytes) = (0, 0);
        let mut next = Some(url.clone());
        let mut offset = 0usize;
        while let Some(u) = next.take() {
            ctx.cancel.check()?;
            if requests >= MAX_PAGES {
                return Err(ConnectorError::DataSource(format!(
                    "pagination exceeded {MAX_PAGES} pages"
                )));
            }
            let req = self.build(&u, params, ctx)?;
            let resp = send_with_retry(
                self.transport.as_ref(),
                &req,
                &self.retry,
                &ctx.cancel,
                ctx.diagnostics,
            )?;
            requests += 1;
            bytes += resp.body.len();
            let doc = resp.json()?;
            let page = get_path(&doc, &records_path)
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let items = match page {
                serde_json::Value::Array(a) => a,
                serde_json::Value::Null => vec![],
                other => vec![other],
            };
            let n = items.len();
            all.extend(items);
            if limit.map(|l| all.len() >= l).unwrap_or(false) {
                break;
            }
            if !next_path.is_empty() {
                next = get_path(&doc, &next_path)
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(String::from);
            } else if let Some(ps) = page_size
                && n == ps
            {
                offset += ps;
                let sep = if url.contains('?') { '&' } else { '?' };
                next = Some(format!("{url}{sep}{offset_param}={offset}"));
            }
        }
        if let Some(l) = limit {
            all.truncate(l);
        }
        Ok((records_to_table(&all), requests, bytes))
    }
}

impl Connector for RestConnector {
    fn info(&self) -> ConnectorInfo {
        let p = |k: &str, c: &str, req: bool, adv: bool, s: &str| ParamSpec {
            key: k.into(),
            caption: c.into(),
            required: req,
            advanced: adv,
            sample: s.into(),
        };
        ConnectorInfo {
            kind: KIND.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Web API (JSON)".into(),
                category: "Other".into(),
                description: "Read JSON records from a REST endpoint with paging".into(),
                beta: false,
            },
            auth_kinds: vec![
                AuthKind::Anonymous,
                AuthKind::UsernamePassword,
                AuthKind::Key,
                AuthKind::OAuth,
            ],
            capabilities: Capabilities {
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![
                p(
                    "url",
                    "URL",
                    true,
                    false,
                    "https://api.example.com/v1/items",
                ),
                p("RecordsPath", "Records path", false, true, "data"),
                p("NextLinkPath", "Next link path", false, true, "next"),
                p("PageSize", "Page size (offset paging)", false, true, "100"),
                p(
                    "ApiKeyName",
                    "API key query parameter",
                    false,
                    true,
                    "api_key",
                ),
                p("Headers", "Extra headers", false, true, "X-Tenant: 1"),
            ],
        }
    }
    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let u = params
            .get("url")
            .ok_or_else(|| ConnectorError::Expression("url is required".into()))?;
        let parsed = url::Url::parse(u)
            .map_err(|e| ConnectorError::Expression(format!("invalid URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(ConnectorError::Expression(
                "only http/https URLs are supported".into(),
            ));
        }
        // Credential scope = scheme://host/ root by default (Power BI lets the person pick the level).
        Ok(DataSourceRef::new(
            KIND,
            &format!("{}://{}/", parsed.scheme(), parsed.host_str().unwrap_or("")),
        ))
    }
    fn test_connection(&self, params: &ConnectionParams, ctx: &Context) -> Result<()> {
        self.fetch_all(params, ctx, Some(1)).map(|_| ())
    }
    fn navigate(&self, params: &ConnectionParams, _ctx: &Context) -> Result<NavNode> {
        let u = params.get("url").cloned().unwrap_or_default();
        Ok(NavNode::folder(
            &u,
            vec![],
            ItemKind::Folder,
            vec![NavNode::leaf(
                "Records",
                vec!["Records".into()],
                ItemKind::Table,
            )],
        ))
    }
    fn schema(&self, params: &ConnectionParams, _item: &[String], ctx: &Context) -> Result<Schema> {
        Ok(self.fetch_all(params, ctx, Some(50))?.0.schema)
    }
    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context,
    ) -> Result<ExecOutcome> {
        let (table, requests, bytes) = self.fetch_all(params, ctx, req.row_limit)?;
        Ok(ExecOutcome {
            table,
            folded_steps: 0,
            native_query: None,
            requests,
            bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{MockTransport, json_response};

    #[test]
    fn next_link_paging_api_key_and_union_columns() {
        let t: Arc<dyn Transport> = Arc::new(MockTransport {
            handler: Box::new(|req| {
                assert!(req.url.contains("api_key=s+k"), "{}", req.url);
                if req.url.contains("page=2") {
                    Ok(json_response(
                        200,
                        &serde_json::json!({"data": [{"id": 3, "extra": true}], "next": null}),
                    ))
                } else {
                    Ok(json_response(
                        200,
                        &serde_json::json!({"data": [{"id": 1, "name": "a"}, {"id": 2, "name": null}], "next": "https://api.example.com/items?page=2"}),
                    ))
                }
            }),
        });
        let c = RestConnector::new(t);
        let d = Diagnostics::default();
        let ctx = Context {
            credential: Some(Credential::Key { key: "s k".into() }),
            cancel: CancellationToken::new(),
            diagnostics: &d,
        };
        let params: ConnectionParams = [
            ("url", "https://api.example.com/items"),
            ("RecordsPath", "data"),
            ("NextLinkPath", "next"),
            ("ApiKeyName", "api_key"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let out = c
            .execute(
                &params,
                &ExecRequest {
                    item: vec![],
                    plan: Default::default(),
                    row_limit: None,
                },
                &ctx,
            )
            .unwrap();
        assert_eq!(out.requests, 2);
        assert_eq!(out.table.schema.names(), vec!["id", "name", "extra"]);
        assert_eq!(
            out.table.rows[2],
            vec![Value::Int64(3), Value::Null, Value::Logical(true)]
        );
        assert_eq!(
            c.resource(&params).unwrap().path,
            "https://api.example.com/"
        );
    }

    #[test]
    fn offset_paging_stops_on_short_page() {
        let t: Arc<dyn Transport> = Arc::new(MockTransport {
            handler: Box::new(|req| {
                let n = if req.url.contains("offset=4") { 1 } else { 2 };
                let items: Vec<_> = (0..n).map(|i| serde_json::json!({"i": i})).collect();
                Ok(json_response(200, &serde_json::Value::Array(items)))
            }),
        });
        let c = RestConnector::new(t);
        let d = Diagnostics::default();
        let ctx = Context {
            credential: None,
            cancel: CancellationToken::new(),
            diagnostics: &d,
        };
        let params: ConnectionParams = [("url", "https://x.test/a"), ("PageSize", "2")]
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let out = c
            .execute(
                &params,
                &ExecRequest {
                    item: vec![],
                    plan: Default::default(),
                    row_limit: None,
                },
                &ctx,
            )
            .unwrap();
        assert_eq!(out.requests, 3);
        assert_eq!(out.table.row_count(), 5);
    }
}
