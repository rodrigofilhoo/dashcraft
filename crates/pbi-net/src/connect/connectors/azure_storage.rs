//! Azure Blob Storage, ADLS Gen2, and OneLake DFS connector (`AzureStorage.Blobs`,
//! `AzureStorage.DataLake`, `Lakehouse.Contents`).

use std::sync::Arc;

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

pub const KIND_AZURE_STORAGE: &str = "AzureStorage";

/// Azure Blob Storage / ADLS Gen2 / OneLake connector.
pub struct AzureStorageConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for AzureStorageConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AzureStorageConnector")
            .finish_non_exhaustive()
    }
}

impl AzureStorageConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn with_auth(url: &str, cred: Option<&Credential>) -> (String, HttpRequest) {
        match cred {
            Some(Credential::Key { key }) if key.contains("sig=") || key.starts_with('?') => {
                let sas = key.trim_start_matches('?');
                let sep = if url.contains('?') { '&' } else { '?' };
                let full_url = format!("{url}{sep}{sas}");
                (full_url.clone(), HttpRequest::get(&full_url))
            }
            Some(Credential::Key { key }) => (
                url.to_owned(),
                HttpRequest::get(url)
                    .header("Authorization", &format!("Bearer {key}"))
                    .header("x-ms-version", "2023-11-03"),
            ),
            Some(Credential::OAuth { access_token, .. }) => (
                url.to_owned(),
                HttpRequest::get(url)
                    .header("Authorization", &format!("Bearer {access_token}"))
                    .header("x-ms-version", "2023-11-03"),
            ),
            _ => (
                url.to_owned(),
                HttpRequest::get(url).header("x-ms-version", "2023-11-03"),
            ),
        }
    }

    fn list_blobs(&self, container_url: &str, ctx: &Context<'_>) -> Result<Vec<BlobMeta>> {
        let base = container_url.trim_end_matches('/');
        let is_dfs = base.contains(".dfs.core.windows.net")
            || base.contains("onelake.dfs.fabric.microsoft.com");
        let list_url = if is_dfs {
            format!("{base}?resource=filesystem&recursive=false")
        } else {
            format!("{base}?restype=container&comp=list")
        };

        let (_, req) = Self::with_auth(&list_url, ctx.credential.as_ref());
        let resp = send_with_retry(&*self.http, &req, &self.retry, &ctx.cancel, ctx.diagnostics)?;
        if resp.status >= 400 {
            return Err(ConnectorError::DataSource(format!(
                "Azure Storage HTTP {} from {base}",
                resp.status
            )));
        }

        if is_dfs {
            let json = resp.json()?;
            let paths = json
                .get("paths")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let mut out = Vec::with_capacity(paths.len());
            for p in paths {
                let name = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned();
                if name.is_empty() {
                    continue;
                }
                let size = p
                    .get("contentLength")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<i64>().ok())
                    .or_else(|| p.get("contentLength").and_then(|v| v.as_i64()));
                let modified = p
                    .get("lastModified")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
                let is_dir = p
                    .get("isDirectory")
                    .and_then(|v| v.as_str())
                    .map(|s| s == "true")
                    .unwrap_or(false);
                out.push(BlobMeta {
                    name: name.clone(),
                    size,
                    modified,
                    content_type: if is_dir {
                        "directory".to_owned()
                    } else {
                        "application/octet-stream".to_owned()
                    },
                    url: format!("{base}/{name}"),
                });
            }
            return Ok(out);
        }

        let xml = String::from_utf8_lossy(&resp.body);
        parse_blob_listing_xml(base, &xml)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobMeta {
    pub name: String,
    pub size: Option<i64>,
    pub modified: Option<String>,
    pub content_type: String,
    pub url: String,
}

/// Parses Azure Blob Storage `List Blobs` XML response.
pub fn parse_blob_listing_xml(base_url: &str, xml: &str) -> Result<Vec<BlobMeta>> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| ConnectorError::DataFormat(format!("invalid Azure Blob XML: {e}")))?;
    let mut out = Vec::new();
    for node in doc.descendants() {
        if node.tag_name().name() != "Blob" {
            continue;
        }
        let mut name = String::new();
        let mut size = None;
        let mut modified = None;
        let mut content_type = String::from("application/octet-stream");
        for child in node.children() {
            match child.tag_name().name() {
                "Name" => {
                    name = child.text().unwrap_or("").to_owned();
                }
                "Properties" => {
                    for prop in child.children() {
                        match prop.tag_name().name() {
                            "Content-Length" => {
                                size = prop.text().and_then(|s| s.parse::<i64>().ok());
                            }
                            "Last-Modified" => {
                                modified = prop.text().map(str::to_owned);
                            }
                            "Content-Type" => {
                                if let Some(ct) = prop.text() {
                                    content_type = ct.to_owned();
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        if !name.is_empty() {
            out.push(BlobMeta {
                url: format!("{}/{name}", base_url.trim_end_matches('/')),
                name,
                size,
                modified,
                content_type,
            });
        }
    }
    Ok(out)
}

impl Connector for AzureStorageConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_AZURE_STORAGE.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Azure Storage / OneLake".into(),
                category: "Azure".into(),
                description: "Azure Blob Storage, ADLS Gen2, and Microsoft OneLake containers"
                    .into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::Anonymous, AuthKind::Key, AuthKind::Aad],
            capabilities: Capabilities {
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![ParamSpec {
                key: "url".into(),
                caption: "Account or container URL".into(),
                required: true,
                advanced: false,
                sample: "https://myaccount.blob.core.windows.net/mycontainer".into(),
            }],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let url = params
            .get("url")
            .or_else(|| params.get("endpoint"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("AzureStorage requires 'url'".into()))?;
        Ok(DataSourceRef::new(KIND_AZURE_STORAGE, &url))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let _ = self.list_blobs(&r.path, ctx)?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let blobs = self.list_blobs(&r.path, ctx)?;
        let children = blobs
            .into_iter()
            .map(|b| {
                let label = b.name.clone();
                NavNode::leaf(&label, vec![b.name], ItemKind::Table)
            })
            .collect();
        Ok(NavNode::folder("Blobs", vec![], ItemKind::Folder, children))
    }

    fn schema(
        &self,
        _params: &ConnectionParams,
        _item: &[String],
        _ctx: &Context<'_>,
    ) -> Result<Schema> {
        Ok(Schema::new(vec![
            Column::new("Name", DataType::Text),
            Column::new("ContentLength", DataType::Int64),
            Column::new("LastModified", DataType::Text),
            Column::new("ContentType", DataType::Text),
            Column::new("Url", DataType::Text),
        ]))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        let blobs = self.list_blobs(&r.path, ctx)?;
        let filter_name = req
            .item
            .last()
            .map(String::as_str)
            .filter(|s| !s.is_empty());
        let rows = blobs
            .into_iter()
            .filter(|b| filter_name.is_none_or(|f| b.name == f))
            .map(|b| {
                vec![
                    Value::text(b.name),
                    b.size.map(Value::Int64).unwrap_or(Value::Null),
                    b.modified.map(Value::Text).unwrap_or(Value::Null),
                    Value::text(b.content_type),
                    Value::text(b.url),
                ]
            })
            .collect();
        let table = Table::new(self.schema(params, &req.item, ctx)?, rows);
        Ok(ExecOutcome {
            table,
            folded_steps: 0,
            native_query: None,
            requests: 1,
            bytes: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{HttpResponse, MockTransport};
    use crate::connect::query::QueryPlan;
    use std::collections::BTreeMap;

    #[test]
    fn azure_blob_listing_and_sas_auth() {
        let mock = Arc::new(MockTransport {
            handler: Box::new(|req| {
                assert!(req.url.contains("sig=abc"));
                Ok(HttpResponse {
                    status: 200,
                    headers: BTreeMap::new(),
                    body: br#"<?xml version="1.0" encoding="utf-8"?>
                <EnumerationResults>
                  <Blobs>
                    <Blob>
                      <Name>sales/orders.csv</Name>
                      <Properties>
                        <Content-Length>1024</Content-Length>
                        <Last-Modified>Mon, 01 Jan 2024 00:00:00 GMT</Last-Modified>
                        <Content-Type>text/csv</Content-Type>
                      </Properties>
                    </Blob>
                  </Blobs>
                </EnumerationResults>"#
                        .to_vec(),
                })
            }),
        });
        let conn = AzureStorageConnector::new(mock);
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: Some(Credential::Key {
                key: "sv=2023&sig=abc".into(),
            }),
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let params: ConnectionParams = [(
            "url".into(),
            "https://acct.blob.core.windows.net/data".into(),
        )]
        .into_iter()
        .collect();
        let req = ExecRequest {
            item: vec![],
            plan: QueryPlan::default(),
            row_limit: None,
        };
        let out = conn.execute(&params, &req, &ctx).expect("azure execute");
        assert_eq!(out.table.rows.len(), 1);
        assert_eq!(out.table.rows[0][0], Value::text("sales/orders.csv"));
        assert_eq!(out.table.rows[0][1], Value::Int64(1024));
    }
}
