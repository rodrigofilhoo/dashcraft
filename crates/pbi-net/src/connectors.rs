//! Network connector definitions, M expression generation, and HTTP transport.

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::error::NetError;
use crate::secrets::{NetSecret, Redactor};

/// Maximum response body size accepted from network endpoints (4 MiB).
pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// Supported opt-in network/cloud connectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ConnectorKind {
    Web,
    Odata,
    SqlServer,
    PostgreSql,
    MySql,
    Snowflake,
    Databricks,
    BigQuery,
    GoogleSheets,
    SharePoint,
    AzureStorage,
    Dataverse,
    AnalysisServices,
    Onelake,
    Dataflows,
}

impl ConnectorKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ConnectorKind::Web => "web",
            ConnectorKind::Odata => "odata",
            ConnectorKind::SqlServer => "sqlServer",
            ConnectorKind::PostgreSql => "postgreSql",
            ConnectorKind::MySql => "mySql",
            ConnectorKind::Snowflake => "snowflake",
            ConnectorKind::Databricks => "databricks",
            ConnectorKind::BigQuery => "bigQuery",
            ConnectorKind::GoogleSheets => "googleSheets",
            ConnectorKind::SharePoint => "sharePoint",
            ConnectorKind::AzureStorage => "azureStorage",
            ConnectorKind::Dataverse => "dataverse",
            ConnectorKind::AnalysisServices => "analysisServices",
            ConnectorKind::Onelake => "onelake",
            ConnectorKind::Dataflows => "dataflows",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            ConnectorKind::Web => "Web",
            ConnectorKind::Odata => "OData feed",
            ConnectorKind::SqlServer => "SQL Server",
            ConnectorKind::PostgreSql => "PostgreSQL",
            ConnectorKind::MySql => "MySQL",
            ConnectorKind::Snowflake => "Snowflake",
            ConnectorKind::Databricks => "Azure Databricks",
            ConnectorKind::BigQuery => "Google BigQuery",
            ConnectorKind::GoogleSheets => "Google Sheets",
            ConnectorKind::SharePoint => "SharePoint Online",
            ConnectorKind::AzureStorage => "Azure Storage",
            ConnectorKind::Dataverse => "Dataverse",
            ConnectorKind::AnalysisServices => "Analysis Services",
            ConnectorKind::Onelake => "OneLake catalog",
            ConnectorKind::Dataflows => "Dataflows",
        }
    }
}

/// Categories inside the OneLake / Fabric catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum OneLakeCategory {
    All,
    Datasets,
    Datamarts,
    Lakehouses,
    Warehouses,
    Kql,
    SqlDb,
    WarehouseSnapshots,
}

impl OneLakeCategory {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            OneLakeCategory::All => "All",
            OneLakeCategory::Datasets => "Datasets",
            OneLakeCategory::Datamarts => "Datamarts",
            OneLakeCategory::Lakehouses => "Lakehouses",
            OneLakeCategory::Warehouses => "Warehouses",
            OneLakeCategory::Kql => "KQL",
            OneLakeCategory::SqlDb => "SQL DB",
            OneLakeCategory::WarehouseSnapshots => "Warehouse snapshots",
        }
    }
}

/// An artifact discovered in the OneLake catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OneLakeItem {
    pub id: String,
    pub name: String,
    pub workspace: String,
    pub category: OneLakeCategory,
    pub endpoint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Parameters describing a connector target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorTarget {
    pub kind: ConnectorKind,
    /// URL or server/workspace address (e.g. `https://api.example.com/data.json`, `myserver.database.windows.net`).
    pub endpoint: String,
    /// Optional database, environment, or workspace name.
    #[serde(default)]
    pub database: Option<String>,
    /// Optional Snowflake warehouse name.
    #[serde(default)]
    pub warehouse: Option<String>,
    /// Optional Databricks SQL warehouse HTTP path.
    #[serde(default)]
    pub http_path: Option<String>,
    /// Optional item/table/entity name.
    #[serde(default)]
    pub item: Option<String>,
    /// Optional SQL/DAX query for SQL Server / Analysis Services.
    #[serde(default)]
    pub query: Option<String>,
}

/// Extracts `host[:port]` from an HTTP/HTTPS URL or server string, rejecting embedded credentials.
pub fn parse_endpoint_host(
    endpoint: &str,
    allow_http: bool,
    require_http_scheme: bool,
) -> Result<String, NetError> {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() {
        return Err(NetError::InvalidInput(
            "endpoint cannot be empty".to_owned(),
        ));
    }
    if trimmed.contains('@') {
        return Err(NetError::InvalidInput(
            "credentials must not be embedded in the endpoint URL; store them in the OS keychain"
                .to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") {
        if !allow_http {
            return Err(NetError::InvalidInput(
                "plain http:// endpoints require allowHttp=true in net settings".to_owned(),
            ));
        }
        let rest = &trimmed[7..];
        let host = rest.split('/').next().unwrap_or("").trim();
        if host.is_empty() {
            return Err(NetError::InvalidInput(
                "missing host in endpoint URL".to_owned(),
            ));
        }
        return Ok(host.to_owned());
    }
    if lower.starts_with("https://") {
        let rest = &trimmed[8..];
        let host = rest.split('/').next().unwrap_or("").trim();
        if host.is_empty() {
            return Err(NetError::InvalidInput(
                "missing host in endpoint URL".to_owned(),
            ));
        }
        return Ok(host.to_owned());
    }
    if require_http_scheme {
        return Err(NetError::InvalidInput(
            "HTTP connector endpoint must start with https:// (or http:// when allowHttp=true)"
                .to_owned(),
        ));
    }
    let host = trimmed.split(['/', '\\', ';']).next().unwrap_or("").trim();
    if host.is_empty() {
        return Err(NetError::InvalidInput("invalid server endpoint".to_owned()));
    }
    Ok(host.to_owned())
}

fn m_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Generates a Power Query M expression for `target`.
#[must_use]
pub fn build_m_expression(target: &ConnectorTarget) -> String {
    let endpoint = target.endpoint.trim();
    let db = target.database.as_deref().unwrap_or("default");
    let item = target.item.as_deref().unwrap_or("Data");
    match target.kind {
        ConnectorKind::Web => format!(
            "let\n    Source = Json.Document(Web.Contents({}))\nin\n    Source",
            m_quote(endpoint)
        ),
        ConnectorKind::Odata => format!(
            "let\n    Source = OData.Feed({}, null, [Implementation=\"2.0\"])\nin\n    Source",
            m_quote(endpoint)
        ),
        ConnectorKind::SqlServer => {
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                format!(
                    "let\n    Source = Sql.Database({}, {}, [Query={}])\nin\n    Source",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(q)
                )
            } else {
                let (schema, tbl) = item.split_once('.').unwrap_or(("dbo", item));
                format!(
                    "let\n    Source = Sql.Database({}, {}),\n    Data = Source{{[Schema={},Item={}]}}[Data]\nin\n    Data",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(schema),
                    m_quote(tbl)
                )
            }
        }
        ConnectorKind::PostgreSql => {
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                format!(
                    "let\n    Source = PostgreSQL.Database({}, {}, [Query={}])\nin\n    Source",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(q)
                )
            } else {
                let (schema, tbl) = item.split_once('.').unwrap_or(("public", item));
                format!(
                    "let\n    Source = PostgreSQL.Database({}, {}),\n    Data = Source{{[Schema={},Item={}]}}[Data]\nin\n    Data",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(schema),
                    m_quote(tbl)
                )
            }
        }
        ConnectorKind::MySql => {
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                format!(
                    "let\n    Source = MySQL.Database({}, {}, [Query={}])\nin\n    Source",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(q)
                )
            } else {
                let (schema, tbl) = item.split_once('.').unwrap_or((db, item));
                format!(
                    "let\n    Source = MySQL.Database({}, {}),\n    Data = Source{{[Schema={},Item={}]}}[Data]\nin\n    Data",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(schema),
                    m_quote(tbl)
                )
            }
        }
        ConnectorKind::Snowflake => format!(
            "let\n    Source = Snowflake.Databases({}, {}),\n    Data = Source{{[Name={}]}}[Data]\nin\n    Data",
            m_quote(endpoint),
            m_quote(db),
            m_quote(item)
        ),
        ConnectorKind::Databricks => format!(
            "let\n    Source = Databricks.Catalogs({}, {}),\n    Data = Source{{[Name={}]}}[Data]\nin\n    Data",
            m_quote(endpoint),
            m_quote(db),
            m_quote(item)
        ),
        ConnectorKind::BigQuery => format!(
            "let\n    Source = GoogleBigQuery.Database([BillingProject={}]),\n    Data = Source{{[Name={}]}}[Data]\nin\n    Data",
            m_quote(endpoint),
            m_quote(item)
        ),
        ConnectorKind::GoogleSheets => format!(
            "let\n    Source = GoogleSheets.Contents({}),\n    Data = Source{{[name={},ItemKind=\"Table\"]}}[Data]\nin\n    Data",
            m_quote(endpoint),
            m_quote(item)
        ),
        ConnectorKind::SharePoint => format!(
            "let\n    Source = SharePoint.Tables({}),\n    Data = Source{{[Title={}]}}[Items]\nin\n    Data",
            m_quote(endpoint),
            m_quote(item)
        ),
        ConnectorKind::AzureStorage => format!(
            "let\n    Source = AzureStorage.Blobs({})\nin\n    Source",
            m_quote(endpoint)
        ),
        ConnectorKind::Dataverse => format!(
            "let\n    Source = CommonDataService.Database({}),\n    Data = Source{{[Schema=\"dbo\",Item={}]}}[Data]\nin\n    Data",
            m_quote(endpoint),
            m_quote(item)
        ),
        ConnectorKind::AnalysisServices => {
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                format!(
                    "let\n    Source = AnalysisServices.Database({}, {}, [Query={}])\nin\n    Source",
                    m_quote(endpoint),
                    m_quote(db),
                    m_quote(q)
                )
            } else {
                format!(
                    "let\n    Source = AnalysisServices.Database({}, {})\nin\n    Source",
                    m_quote(endpoint),
                    m_quote(db)
                )
            }
        }
        ConnectorKind::Onelake => format!(
            "let\n    Source = OneLake.Contents({})\nin\n    Source",
            m_quote(endpoint)
        ),
        ConnectorKind::Dataflows => format!(
            "let\n    Source = PowerBI.Dataflows(null),\n    Workspace = Source{{[workspaceName={}]}}[Data],\n    Dataflow = Workspace{{[dataflowName={}]}}[Data]\nin\n    Dataflow",
            m_quote(db),
            m_quote(item)
        ),
    }
}

/// Outbound HTTP request description (headers can be redacted for previews).
#[derive(Debug, Clone)]
pub struct NetHttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

/// HTTP response returned by [`NetTransport`].
#[derive(Debug, Clone)]
pub struct NetHttpResponse {
    pub status: u16,
    pub body: String,
}

/// Transport abstraction for `pbi-net` (production `ureq` vs deterministic mock).
pub trait NetTransport: Send + Sync {
    fn send(
        &self,
        req: NetHttpRequest,
        secret: Option<&NetSecret>,
        timeout: Duration,
        cancel: CancellationToken,
    ) -> Result<NetHttpResponse, NetError>;
}

/// Production `ureq` 3 transport with rustls, no redirects, and 4 MiB cap.
#[derive(Debug, Default)]
pub struct UreqTransport;

impl NetTransport for UreqTransport {
    fn send(
        &self,
        req: NetHttpRequest,
        secret: Option<&NetSecret>,
        timeout: Duration,
        cancel: CancellationToken,
    ) -> Result<NetHttpResponse, NetError> {
        if cancel.is_cancelled() {
            return Err(NetError::Cancelled);
        }
        let redactor = Redactor::new(secret);
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .max_redirects(0)
            .http_status_as_error(false)
            .build();
        let agent = ureq::Agent::new_with_config(config);

        let result = match req.method.as_str() {
            "POST" => {
                let mut builder = agent.post(&req.url);
                for (k, v) in &req.headers {
                    builder = builder.header(k.as_str(), v.as_str());
                }
                if let Some(sec) = secret {
                    builder = builder.header("Authorization", &format!("Bearer {}", sec.expose()));
                }
                builder.send(req.body.unwrap_or_default().as_str())
            }
            _ => {
                let mut builder = agent.get(&req.url);
                for (k, v) in &req.headers {
                    builder = builder.header(k.as_str(), v.as_str());
                }
                if let Some(sec) = secret {
                    builder = builder.header("Authorization", &format!("Bearer {}", sec.expose()));
                }
                builder.call()
            }
        };

        if cancel.is_cancelled() {
            return Err(NetError::Cancelled);
        }

        let response = result.map_err(|e| NetError::Transport(redactor.redact(&e.to_string())))?;
        let status = response.status().as_u16();
        let mut reader = response
            .into_body()
            .into_reader()
            .take((MAX_RESPONSE_BYTES + 1) as u64);
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| NetError::Transport(redactor.redact(&e.to_string())))?;
        if buf.len() > MAX_RESPONSE_BYTES {
            return Err(NetError::Transport(format!(
                "response exceeded {MAX_RESPONSE_BYTES} bytes limit"
            )));
        }
        let body = String::from_utf8_lossy(&buf).into_owned();
        if status >= 400 {
            let snippet = body.chars().take(240).collect::<String>();
            return Err(NetError::Transport(
                redactor.redact(&format!("HTTP {status}: {snippet}")),
            ));
        }
        Ok(NetHttpResponse { status, body })
    }
}

/// Deterministic mock transport for tests.
#[derive(Debug, Default)]
pub struct MockNetTransport {
    routes: Mutex<HashMap<String, NetHttpResponse>>,
    pub recorded: Mutex<Vec<String>>,
}

impl MockNetTransport {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stub(&self, url_prefix: impl Into<String>, status: u16, body: impl Into<String>) {
        let mut guard = self.routes.lock().unwrap_or_else(PoisonError::into_inner);
        guard.insert(
            url_prefix.into(),
            NetHttpResponse {
                status,
                body: body.into(),
            },
        );
    }
}

impl NetTransport for MockNetTransport {
    fn send(
        &self,
        req: NetHttpRequest,
        _secret: Option<&NetSecret>,
        _timeout: Duration,
        cancel: CancellationToken,
    ) -> Result<NetHttpResponse, NetError> {
        if cancel.is_cancelled() {
            return Err(NetError::Cancelled);
        }
        {
            let mut rec = self.recorded.lock().unwrap_or_else(PoisonError::into_inner);
            rec.push(format!("{} {}", req.method, req.url));
        }
        let guard = self.routes.lock().unwrap_or_else(PoisonError::into_inner);
        for (prefix, resp) in guard.iter() {
            if req.url.starts_with(prefix) {
                return Ok(resp.clone());
            }
        }
        Err(NetError::Transport(format!(
            "no mock route registered for {}",
            req.url
        )))
    }
}
