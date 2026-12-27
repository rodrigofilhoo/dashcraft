//! OData v4 connector (`OData.Feed`) with `$metadata` EDM discovery, `@odata.nextLink`
//! pagination, and OData query folding, plus a bounded HTML `<table>` extractor for
//! `Web.Page`.

use std::sync::Arc;

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

use super::rest::json_to_value;
use super::sql::dialects::compile_odata;

pub const KIND_ODATA: &str = "OData";
const MAX_ODATA_PAGES: usize = 100;
const MAX_HTML_TABLES: usize = 128;
const MAX_HTML_ROWS: usize = 50_000;

/// An entity set discovered from an OData `$metadata` EDM document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdmEntitySet {
    pub name: String,
    pub entity_type: String,
    pub columns: Vec<(String, DataType)>,
}

/// Parses an OData v4 `$metadata` XML document into entity sets and typed columns.
pub fn parse_odata_metadata(xml: &str) -> Result<Vec<EdmEntitySet>> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| ConnectorError::DataFormat(format!("invalid OData $metadata XML: {e}")))?;

    let mut entity_types: std::collections::BTreeMap<String, Vec<(String, DataType)>> =
        std::collections::BTreeMap::new();

    for node in doc.descendants() {
        if node.tag_name().name() == "EntityType" {
            let Some(type_name) = node.attribute("Name") else {
                continue;
            };
            let mut cols = Vec::new();
            for child in node.children() {
                if child.tag_name().name() == "Property"
                    && let Some(prop_name) = child.attribute("Name")
                {
                    let edm_type = child.attribute("Type").unwrap_or("Edm.String");
                    cols.push((prop_name.to_owned(), edm_type_to_datatype(edm_type)));
                }
            }
            // Store both unqualified and namespace-qualified names if parent Schema has Namespace.
            entity_types.insert(type_name.to_owned(), cols.clone());
            if let Some(parent) = node.parent()
                && parent.tag_name().name() == "Schema"
                && let Some(ns) = parent.attribute("Namespace")
            {
                entity_types.insert(format!("{ns}.{type_name}"), cols);
            }
        }
    }

    let mut sets = Vec::new();
    for node in doc.descendants() {
        if node.tag_name().name() == "EntitySet"
            && let Some(name) = node.attribute("Name")
        {
            let et = node.attribute("EntityType").unwrap_or("").to_owned();
            let short = et.rsplit('.').next().unwrap_or(&et);
            let columns = entity_types
                .get(&et)
                .or_else(|| entity_types.get(short))
                .cloned()
                .unwrap_or_default();
            sets.push(EdmEntitySet {
                name: name.to_owned(),
                entity_type: et,
                columns,
            });
        }
    }
    Ok(sets)
}

#[must_use]
pub fn edm_type_to_datatype(edm: &str) -> DataType {
    match edm {
        "Edm.Int16" | "Edm.Int32" | "Edm.Int64" | "Edm.Byte" | "Edm.SByte" => DataType::Int64,
        "Edm.Single" | "Edm.Double" => DataType::Number,
        "Edm.Decimal" => DataType::Decimal,
        "Edm.Boolean" => DataType::Logical,
        "Edm.Date" => DataType::Date,
        "Edm.TimeOfDay" => DataType::Time,
        "Edm.DateTimeOffset" | "Edm.DateTime" => DataType::DateTime,
        "Edm.Binary" => DataType::Binary,
        _ => DataType::Text,
    }
}

/// OData v4 connector (`OData.Feed`).
pub struct ODataConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for ODataConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ODataConnector").finish_non_exhaustive()
    }
}

impl ODataConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn apply_auth(req: HttpRequest, cred: Option<&Credential>) -> HttpRequest {
        match cred {
            Some(Credential::UsernamePassword { username, password }) => {
                use base64::Engine as _;
                let tok = base64::engine::general_purpose::STANDARD
                    .encode(format!("{username}:{password}"));
                req.header("Authorization", &format!("Basic {tok}"))
            }
            Some(Credential::Key { key }) => req.header("Authorization", &format!("Bearer {key}")),
            Some(Credential::OAuth { access_token, .. }) => {
                req.header("Authorization", &format!("Bearer {access_token}"))
            }
            _ => req,
        }
    }

    fn fetch_json(&self, url: &str, ctx: &Context<'_>) -> Result<serde_json::Value> {
        let req = Self::apply_auth(
            HttpRequest::get(url)
                .header("Accept", "application/json;odata.metadata=minimal")
                .header("OData-MaxVersion", "4.0"),
            ctx.credential.as_ref(),
        );
        let resp = send_with_retry(&*self.http, &req, &self.retry, &ctx.cancel, ctx.diagnostics)?;
        if resp.status >= 400 {
            return Err(ConnectorError::DataSource(format!(
                "OData HTTP {} from {url}",
                resp.status
            )));
        }
        resp.json()
    }

    fn fetch_metadata(&self, service_url: &str, ctx: &Context<'_>) -> Result<Vec<EdmEntitySet>> {
        let meta_url = format!("{}/$metadata", service_url.trim_end_matches('/'));
        let req = Self::apply_auth(
            HttpRequest::get(&meta_url).header("Accept", "application/xml"),
            ctx.credential.as_ref(),
        );
        let resp = send_with_retry(&*self.http, &req, &self.retry, &ctx.cancel, ctx.diagnostics)?;
        if resp.status >= 400 {
            return Err(ConnectorError::DataSource(format!(
                "OData $metadata HTTP {} from {meta_url}",
                resp.status
            )));
        }
        let xml = String::from_utf8_lossy(&resp.body);
        parse_odata_metadata(&xml)
    }
}

impl Connector for ODataConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_ODATA.into(),
            version: "2.0".into(),
            publish: PublishInfo {
                name: "OData feed".into(),
                category: "Other".into(),
                description:
                    "OData v4 feeds with $metadata EDM discovery, pagination, and query folding"
                        .into(),
                beta: false,
            },
            auth_kinds: vec![
                AuthKind::Anonymous,
                AuthKind::UsernamePassword,
                AuthKind::Key,
                AuthKind::OAuth,
            ],
            capabilities: Capabilities {
                folding: true,
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![ParamSpec {
                key: "url".into(),
                caption: "Service URL".into(),
                required: true,
                advanced: false,
                sample: "https://services.odata.org/V4/Northwind/Northwind.svc".into(),
            }],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let url = params
            .get("url")
            .or_else(|| params.get("endpoint"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("OData requires 'url'".into()))?;
        Ok(DataSourceRef::new(KIND_ODATA, &url))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let _ = self.fetch_json(&r.path, ctx)?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let mut children = Vec::new();
        if let Ok(sets) = self.fetch_metadata(&r.path, ctx)
            && !sets.is_empty()
        {
            for s in sets {
                children.push(NavNode::leaf(
                    &s.name,
                    vec![s.name.clone()],
                    ItemKind::Table,
                ));
            }
            return Ok(NavNode::folder("OData", vec![], ItemKind::Folder, children));
        }

        // Fallback to OData JSON service document.
        let doc = self.fetch_json(&r.path, ctx)?;
        if let Some(arr) = doc.get("value").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                    children.push(NavNode::leaf(name, vec![name.to_owned()], ItemKind::Table));
                }
            }
        }
        Ok(NavNode::folder("OData", vec![], ItemKind::Folder, children))
    }

    fn schema(
        &self,
        params: &ConnectionParams,
        item: &[String],
        ctx: &Context<'_>,
    ) -> Result<Schema> {
        let r = self.resource(params)?;
        let target = item.last().map(String::as_str).unwrap_or("");
        if let Ok(sets) = self.fetch_metadata(&r.path, ctx)
            && let Some(es) = sets.into_iter().find(|s| s.name == target)
        {
            let cols = es
                .columns
                .into_iter()
                .map(|(n, dt)| Column::new(n, dt))
                .collect();
            return Ok(Schema::new(cols));
        }
        Ok(Schema::new(vec![]))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        let base = r.path.trim_end_matches('/');
        let entity_url = match req.item.last().filter(|s| !s.is_empty()) {
            Some(entity) => format!("{base}/{entity}"),
            None => base.to_owned(),
        };

        let folded = compile_odata(&entity_url, &req.plan);
        let native_url = folded.url.clone();
        let mut next_url = Some(folded.url);
        let mut all_rows: Vec<serde_json::Map<String, serde_json::Value>> = Vec::new();
        let mut pages = 0usize;

        while let Some(url) = next_url.take() {
            ctx.cancel.check()?;
            pages += 1;
            if pages > MAX_ODATA_PAGES {
                break;
            }
            let json = self.fetch_json(&url, ctx)?;
            if let Some(arr) = json.get("value").and_then(|v| v.as_array()) {
                for v in arr {
                    if let Some(obj) = v.as_object() {
                        all_rows.push(obj.clone());
                    }
                }
            } else if let Some(arr) = json.as_array() {
                for v in arr {
                    if let Some(obj) = v.as_object() {
                        all_rows.push(obj.clone());
                    }
                }
            }
            next_url = json
                .get("@odata.nextLink")
                .or_else(|| json.get("odata.nextLink"))
                .and_then(|v| v.as_str())
                .map(str::to_owned);
        }

        let mut col_names: Vec<String> = Vec::new();
        for row in &all_rows {
            for k in row.keys() {
                if !k.starts_with("@odata.") && !col_names.contains(k) {
                    col_names.push(k.clone());
                }
            }
        }

        let mut typed_rows = Vec::with_capacity(all_rows.len());
        for obj in &all_rows {
            let mut row = Vec::with_capacity(col_names.len());
            for c in &col_names {
                let val = obj.get(c).map(json_to_value).unwrap_or(Value::Null);
                row.push(val);
            }
            typed_rows.push(row);
        }

        let cols = col_names
            .into_iter()
            .map(|c| Column::new(c, DataType::Text))
            .collect();
        let table = Table::new(Schema::new(cols), typed_rows);
        Ok(ExecOutcome {
            table,
            folded_steps: folded.folded_steps,
            native_query: Some(native_url),
            requests: pages,
            bytes: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// Web.Page HTML <table> extractor (bounded, zero-panic, fuzzable)
// ---------------------------------------------------------------------------

/// A single HTML `<table>` extracted by [`parse_html_tables`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlTable {
    pub caption: Option<String>,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Extracts all HTML `<table>` elements from an HTML document.
/// Bounded to [`MAX_HTML_TABLES`] tables and [`MAX_HTML_ROWS`] rows total.
pub fn parse_html_tables(html: &str) -> Vec<HtmlTable> {
    let lower = html.to_ascii_lowercase();
    let mut tables = Vec::new();
    let mut pos = 0usize;

    while tables.len() < MAX_HTML_TABLES {
        let Some(rel_start) = lower[pos..].find("<table") else {
            break;
        };
        let t_start = pos + rel_start;
        let Some(gt_rel) = lower[t_start..].find('>') else {
            break;
        };
        let body_start = t_start + gt_rel + 1;
        let t_end = lower[body_start..]
            .find("</table>")
            .map(|e| body_start + e)
            .unwrap_or(html.len());

        let slice = &html[body_start..t_end];
        let slice_lower = &lower[body_start..t_end];

        let caption = extract_tag_text(slice, slice_lower, "caption");
        let mut headers: Vec<String> = Vec::new();
        let mut rows: Vec<Vec<String>> = Vec::new();

        let mut r_pos = 0usize;
        while rows.len() < MAX_HTML_ROWS {
            let Some(tr_rel) = slice_lower[r_pos..].find("<tr") else {
                break;
            };
            let tr_start = r_pos + tr_rel;
            let Some(tr_gt) = slice_lower[tr_start..].find('>') else {
                break;
            };
            let tr_body_start = tr_start + tr_gt + 1;
            let tr_end = slice_lower[tr_body_start..]
                .find("</tr>")
                .map(|e| tr_body_start + e)
                .unwrap_or(slice.len());

            let tr_slice = &slice[tr_body_start..tr_end];
            let tr_lower = &slice_lower[tr_body_start..tr_end];

            let ths = extract_cells(tr_slice, tr_lower, "th");
            let tds = extract_cells(tr_slice, tr_lower, "td");

            if headers.is_empty() && !ths.is_empty() && tds.is_empty() {
                headers = ths;
            } else if !tds.is_empty() || !ths.is_empty() {
                let mut combined = ths;
                combined.extend(tds);
                rows.push(combined);
            }

            r_pos = (tr_end + 5).min(slice.len());
        }

        if headers.is_empty() && !rows.is_empty() {
            let width = rows.iter().map(Vec::len).max().unwrap_or(0);
            headers = (1..=width).map(|i| format!("Column{i}")).collect();
        }
        if !headers.is_empty() || !rows.is_empty() {
            tables.push(HtmlTable {
                caption,
                headers,
                rows,
            });
        }

        pos = (t_end + 8).min(html.len());
    }

    tables
}

fn extract_tag_text(src: &str, lower: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = lower.find(&open)?;
    let gt = lower[start..].find('>')?;
    let body_start = start + gt + 1;
    let end = lower[body_start..].find(&close)? + body_start;
    let text = strip_tags_and_decode(&src[body_start..end]);
    if text.is_empty() { None } else { Some(text) }
}

fn extract_cells(src: &str, lower: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find(&open) {
        let start = pos + rel;
        let after_tag = start + open.len();
        if let Some(next_ch) = lower.as_bytes().get(after_tag)
            && !matches!(next_ch, b'>' | b' ' | b'\t' | b'\r' | b'\n')
        {
            pos = after_tag;
            continue;
        }
        let Some(gt) = lower[start..].find('>') else {
            break;
        };
        let body_start = start + gt + 1;
        let end = lower[body_start..]
            .find(&close)
            .map(|e| body_start + e)
            .unwrap_or(src.len());
        out.push(strip_tags_and_decode(&src[body_start..end]));
        pos = (end + close.len()).min(src.len());
    }
    out
}

fn strip_tags_and_decode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{HttpResponse, MockTransport};
    use crate::connect::query::{BinOp, Expr, QueryPlan, Step};
    use std::collections::BTreeMap;

    #[test]
    fn parses_odata_metadata_edm() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
        <edmx:Edmx xmlns:edmx="http://docs.oasis-open.org/odata/ns/edmx" Version="4.0">
          <edmx:DataServices>
            <Schema xmlns="http://docs.oasis-open.org/odata/ns/edm" Namespace="NorthwindModel">
              <EntityType Name="Order">
                <Property Name="OrderID" Type="Edm.Int32" />
                <Property Name="CustomerID" Type="Edm.String" />
                <Property Name="Freight" Type="Edm.Decimal" />
              </EntityType>
              <EntityContainer Name="NorthwindEntities">
                <EntitySet Name="Orders" EntityType="NorthwindModel.Order" />
              </EntityContainer>
            </Schema>
          </edmx:DataServices>
        </edmx:Edmx>"#;
        let sets = parse_odata_metadata(xml).expect("parse edm");
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].name, "Orders");
        assert_eq!(
            sets[0].columns,
            vec![
                ("OrderID".into(), DataType::Int64),
                ("CustomerID".into(), DataType::Text),
                ("Freight".into(), DataType::Decimal),
            ]
        );
    }

    #[test]
    fn odata_connector_follows_next_link_and_folds() {
        let mock = Arc::new(MockTransport {
            handler: Box::new(|req| {
                if req.url.contains("page=2") {
                    Ok(HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: br#"{"value":[{"Id":3}]}"#.to_vec(),
                    })
                } else {
                    Ok(HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: br#"{"value":[{"Id":2}],"@odata.nextLink":"https://example.com/odata/Orders?page=2"}"#.to_vec(),
                    })
                }
            }),
        });
        let conn = ODataConnector::new(mock);
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: None,
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let params: ConnectionParams = [("url".into(), "https://example.com/odata".into())]
            .into_iter()
            .collect();
        let req = ExecRequest {
            item: vec!["Orders".into()],
            plan: QueryPlan {
                steps: vec![
                    Step::SelectColumns(vec!["Id".into()]),
                    Step::Filter(Expr::bin(
                        Expr::col("Id"),
                        BinOp::Gt,
                        Expr::lit(Value::Int64(1)),
                    )),
                    Step::Take(5),
                ],
            },
            row_limit: None,
        };
        let out = conn.execute(&params, &req, &ctx).expect("odata execute");
        assert_eq!(out.table.rows.len(), 2);
        assert_eq!(out.folded_steps, 3);
    }

    #[test]
    fn extracts_html_tables_safely() {
        let html = r#"<html><body>
            <table><caption>Sales</caption>
              <tr><th>Region</th><th>Amount</th></tr>
              <tr><td>Norte &amp; Sul</td><td>100</td></tr>
            </table>
        </body></html>"#;
        let tables = parse_html_tables(html);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].caption.as_deref(), Some("Sales"));
        assert_eq!(tables[0].headers, vec!["Region", "Amount"]);
        assert_eq!(tables[0].rows, vec![vec!["Norte & Sul", "100"]]);
    }
}
