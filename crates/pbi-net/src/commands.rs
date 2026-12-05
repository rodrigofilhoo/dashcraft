//! Registry commands (`net.*`) for opt-in network/cloud connectors and Publish.

use std::time::Duration;

use pbi_model::{
    Column, ColumnKind, CreateTable, DataType, Partition, PartitionMode, PartitionSource, Table,
};
use pbi_ops::{CallerKind, Category, Command, CommandMeta, Ctx, OpError, Workspace};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::connectors::{
    ConnectorKind, ConnectorTarget, NetHttpRequest, OneLakeCategory, OneLakeItem,
    build_m_expression, parse_endpoint_host,
};
use crate::error::NetError;
use crate::secrets::NetSecret;
use crate::settings::{NetConsent, NetHost};

const SINCE: &str = "0.3.0";

const BASE_NET: CommandMeta = CommandMeta {
    id: "",
    title: "",
    summary: "",
    category: Category::Net,
    mutates_document: false,
    long_running: false,
    agent_safe: true,
    writes_files: false,
    invokes_other_commands: false,
    since: SINCE,
    examples: &[],
};

// ---------------------------------------------------------------------------
// net.status
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetStatusParams {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetStatusOut {
    pub enabled: bool,
    pub allow_http: bool,
    pub timeout_seconds: u64,
    pub consents: Vec<NetConsent>,
    pub supported_connectors: Vec<String>,
}

#[derive(Debug)]
pub struct NetStatus;

impl Command for NetStatus {
    type Params = NetStatusParams;
    type Output = NetStatusOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.status",
            title: "Network connector status",
            summary: "Show opt-in network/cloud connector settings and recorded consents (no network call)",
            examples: &[("Inspect network connector status", "{}")],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, _p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let host = NetHost::current();
        let settings = host.load_settings().unwrap_or_default();
        Ok(NetStatusOut {
            enabled: settings.enabled,
            allow_http: settings.allow_http,
            timeout_seconds: settings.timeout_seconds,
            consents: settings.consents,
            supported_connectors: vec![
                "web".to_owned(),
                "odata".to_owned(),
                "sqlServer".to_owned(),
                "dataverse".to_owned(),
                "analysisServices".to_owned(),
                "onelake".to_owned(),
                "dataflows".to_owned(),
                "publish".to_owned(),
            ],
        })
    }
}

// ---------------------------------------------------------------------------
// net.settings.set
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetSettingsSetParams {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub allow_http: Option<bool>,
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetSettingsSetOut {
    pub enabled: bool,
    pub allow_http: bool,
    pub timeout_seconds: u64,
}

#[derive(Debug)]
pub struct NetSettingsSet;

impl Command for NetSettingsSet {
    type Params = NetSettingsSetParams;
    type Output = NetSettingsSetOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.settings.set",
            title: "Configure network connectors",
            summary: "Enable/disable opt-in network connectors and update transport settings",
            agent_safe: false,
            writes_files: true,
            examples: &[("Enable opt-in network connectors", r#"{"enabled": true}"#)],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(
                NetError::Forbidden("agents cannot change network settings".to_owned()).into(),
            );
        }
        let host = NetHost::current();
        let mut settings = host.load_settings()?;
        if let Some(enabled) = p.enabled {
            settings.enabled = enabled;
        }
        if let Some(allow_http) = p.allow_http {
            settings.allow_http = allow_http;
        }
        if let Some(timeout) = p.timeout_seconds {
            if timeout == 0 || timeout > 300 {
                return Err(NetError::InvalidInput(
                    "timeoutSeconds must be between 1 and 300".to_owned(),
                )
                .into());
            }
            settings.timeout_seconds = timeout;
        }
        host.save_settings(&settings)?;
        Ok(NetSettingsSetOut {
            enabled: settings.enabled,
            allow_http: settings.allow_http,
            timeout_seconds: settings.timeout_seconds,
        })
    }
}

// ---------------------------------------------------------------------------
// net.consent.grant / net.consent.revoke
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConsentGrantParams {
    pub connector: String,
    pub endpoint_host: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetConsentOut {
    pub consents: Vec<NetConsent>,
}

#[derive(Debug)]
pub struct NetConsentGrant;

impl Command for NetConsentGrant {
    type Params = NetConsentGrantParams;
    type Output = NetConsentOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.consent.grant",
            title: "Grant network consent",
            summary: "Grant explicit consent for a network connector and endpoint host",
            agent_safe: false,
            writes_files: true,
            examples: &[(
                "Grant consent for an OData host",
                r#"{"connector": "odata", "endpointHost": "services.odata.org"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(
                NetError::Forbidden("agents cannot grant network consent".to_owned()).into(),
            );
        }
        if p.connector.trim().is_empty() || p.endpoint_host.trim().is_empty() {
            return Err(NetError::InvalidInput(
                "connector and endpointHost must be non-empty".to_owned(),
            )
            .into());
        }
        let host = NetHost::current();
        let mut settings = host.load_settings()?;
        let caller = match ctx.caller() {
            CallerKind::App => "app",
            CallerKind::Cli => "cli",
            CallerKind::Rpc => "rpc",
            CallerKind::Agent => "agent",
        };
        settings.grant_consent(p.connector.trim(), p.endpoint_host.trim(), caller);
        host.save_settings(&settings)?;
        Ok(NetConsentOut {
            consents: settings.consents,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConsentRevokeParams {
    pub connector: String,
    #[serde(default)]
    pub endpoint_host: Option<String>,
}

#[derive(Debug)]
pub struct NetConsentRevoke;

impl Command for NetConsentRevoke {
    type Params = NetConsentRevokeParams;
    type Output = NetConsentOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.consent.revoke",
            title: "Revoke network consent",
            summary: "Revoke recorded consent for a network connector",
            agent_safe: false,
            writes_files: true,
            examples: &[("Revoke consent for OData", r#"{"connector": "odata"}"#)],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(
                NetError::Forbidden("agents cannot revoke network consent".to_owned()).into(),
            );
        }
        let host = NetHost::current();
        let mut settings = host.load_settings()?;
        settings.revoke_consent(p.connector.trim(), p.endpoint_host.as_deref());
        host.save_settings(&settings)?;
        Ok(NetConsentOut {
            consents: settings.consents,
        })
    }
}

// ---------------------------------------------------------------------------
// net.credential.set / net.credential.clear
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetCredentialSetParams {
    pub connector_id: String,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetCredentialOut {
    pub connector_id: String,
    pub stored: bool,
}

#[derive(Debug)]
pub struct NetCredentialSet;

impl Command for NetCredentialSet {
    type Params = NetCredentialSetParams;
    type Output = NetCredentialOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.credential.set",
            title: "Store connector credential",
            summary: "Store a connector credential in the OS keychain (never in settings or logs)",
            agent_safe: false,
            writes_files: true,
            examples: &[(
                "Store credential for a connector",
                r#"{"connectorId": "onelake", "secret": "..."}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(
                NetError::Forbidden("agents cannot store network credentials".to_owned()).into(),
            );
        }
        let secret = NetSecret::new(p.secret)?;
        let host = NetHost::current();
        host.secrets().set(p.connector_id.trim(), &secret)?;
        Ok(NetCredentialOut {
            connector_id: p.connector_id,
            stored: true,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetCredentialClearParams {
    pub connector_id: String,
}

#[derive(Debug)]
pub struct NetCredentialClear;

impl Command for NetCredentialClear {
    type Params = NetCredentialClearParams;
    type Output = NetCredentialOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.credential.clear",
            title: "Clear connector credential",
            summary: "Remove a connector credential from the OS keychain",
            agent_safe: false,
            writes_files: true,
            examples: &[(
                "Clear credential for OneLake",
                r#"{"connectorId": "onelake"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(
                NetError::Forbidden("agents cannot clear network credentials".to_owned()).into(),
            );
        }
        let host = NetHost::current();
        let removed = host.secrets().delete(p.connector_id.trim())?;
        Ok(NetCredentialOut {
            connector_id: p.connector_id,
            stored: !removed,
        })
    }
}

// ---------------------------------------------------------------------------
// net.connector.preview
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConnectorPreviewParams {
    pub target: ConnectorTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetConnectorPreviewOut {
    pub connector: String,
    pub label: String,
    pub endpoint_host: String,
    pub m_expression: String,
    pub has_credential: bool,
    pub enabled: bool,
    pub consented: bool,
    pub blockers: Vec<String>,
}

#[derive(Debug)]
pub struct NetConnectorPreview;

impl Command for NetConnectorPreview {
    type Params = NetConnectorPreviewParams;
    type Output = NetConnectorPreviewOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.connector.preview",
            title: "Preview network connector",
            summary: "Preview a network/cloud connector request and generated M expression without sending",
            examples: &[(
                "Preview an OData feed",
                r#"{"target": {"kind": "odata", "endpoint": "https://services.odata.org/V4/Northwind/Northwind.svc"}}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let host = NetHost::current();
        let settings = host.load_settings().unwrap_or_default();
        let require_http = matches!(p.target.kind, ConnectorKind::Web | ConnectorKind::Odata);
        let endpoint_host =
            parse_endpoint_host(&p.target.endpoint, settings.allow_http, require_http)?;
        let connector = p.target.kind.as_str().to_owned();
        let consented = settings.has_consent(&connector, &endpoint_host);
        let has_credential = host.secrets().get(&connector).ok().flatten().is_some();

        let mut blockers = Vec::new();
        if !settings.enabled {
            blockers.push(
                "Network connectors are disabled (enable in Options or net.settings.set)"
                    .to_owned(),
            );
        }
        if !consented {
            blockers.push(format!(
                "Consent required for {connector} on {endpoint_host}"
            ));
        }

        Ok(NetConnectorPreviewOut {
            connector,
            label: p.target.kind.label().to_owned(),
            endpoint_host,
            m_expression: build_m_expression(&p.target),
            has_credential,
            enabled: settings.enabled,
            consented,
            blockers,
        })
    }
}

// ---------------------------------------------------------------------------
// net.connector.import
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConnectorImportParams {
    pub doc_id: String,
    pub table_name: String,
    pub target: ConnectorTarget,
    /// When true, performs an HTTP GET on `Web` / `OData` endpoints and parses JSON array rows into the M table.
    #[serde(default)]
    pub fetch_live: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetConnectorImportOut {
    pub table_name: String,
    pub connector: String,
    pub endpoint_host: String,
    pub m_expression: String,
    pub rows_fetched: usize,
    pub revision: u64,
}

#[derive(Debug)]
pub struct NetConnectorImport;

impl Command for NetConnectorImport {
    type Params = NetConnectorImportParams;
    type Output = NetConnectorImportOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.connector.import",
            title: "Import from network connector",
            summary: "Import a table from an opt-in network/cloud connector into the open model",
            mutates_document: true,
            long_running: true,
            agent_safe: false,
            examples: &[(
                "Create a SQL Server M-backed table",
                r#"{"docId": "doc-1", "tableName": "Sales", "target": {"kind": "sqlServer", "endpoint": "sql.example.com", "database": "Contoso", "item": "Sales"}}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(
                NetError::Forbidden("agents cannot execute network imports".to_owned()).into(),
            );
        }
        if p.table_name.trim().is_empty() {
            return Err(NetError::InvalidInput("tableName cannot be empty".to_owned()).into());
        }
        let host = NetHost::current();
        let settings = host.load_settings()?;
        let require_http = matches!(p.target.kind, ConnectorKind::Web | ConnectorKind::Odata);
        let endpoint_host =
            parse_endpoint_host(&p.target.endpoint, settings.allow_http, require_http)?;
        let connector = p.target.kind.as_str().to_owned();
        settings.check_access(&connector, &endpoint_host)?;

        let secret = host.secrets().get(&connector)?;
        let mut m_expression = build_m_expression(&p.target);
        let mut rows_fetched = 0usize;
        let mut columns = vec![Column {
            name: "Value".to_owned(),
            data_type: DataType::String,
            kind: ColumnKind::Data {
                source_column: "Value".to_owned(),
            },
            ..Column::default()
        }];

        if p.fetch_live && matches!(p.target.kind, ConnectorKind::Web | ConnectorKind::Odata) {
            let req = NetHttpRequest {
                method: "GET".to_owned(),
                url: p.target.endpoint.clone(),
                headers: vec![("Accept".to_owned(), "application/json".to_owned())],
                body: None,
            };
            let resp = host.transport().send(
                req,
                secret.as_ref(),
                Duration::from_secs(settings.timeout_seconds),
                ctx.cancel_token().clone(),
            )?;
            if let Ok(val) = serde_json::from_str::<Value>(&resp.body) {
                let arr_opt = val
                    .as_array()
                    .or_else(|| val.get("value").and_then(Value::as_array));
                if let Some(arr) = arr_opt {
                    rows_fetched = arr.len();
                    if let Some(first_obj) = arr.first().and_then(Value::as_object) {
                        columns = first_obj
                            .iter()
                            .map(|(k, v)| Column {
                                name: k.clone(),
                                data_type: infer_json_type(v),
                                kind: ColumnKind::Data {
                                    source_column: k.clone(),
                                },
                                ..Column::default()
                            })
                            .collect();
                    }
                    if let Ok(json_literal) = serde_json::to_string(arr) {
                        let escaped = json_literal.replace('"', "\"\"");
                        m_expression = format!(
                            "let\n    // Source: {}\n    Source = Table.FromRecords(Json.Document(\"{}\"))\nin\n    Source",
                            p.target.endpoint, escaped
                        );
                    }
                }
            }
        }

        let entry = ws.get(&p.doc_id)?;
        let table = Table {
            name: p.table_name.clone(),
            columns,
            partitions: vec![Partition {
                name: p.table_name.clone(),
                mode: PartitionMode::Import,
                source: PartitionSource::M {
                    expression: m_expression.clone(),
                },
                ..Partition::default()
            }],
            ..Table::default()
        };
        let res = entry
            .session()
            .execute_document_command(CreateTable { table, index: None })
            .await?;

        Ok(NetConnectorImportOut {
            table_name: p.table_name,
            connector,
            endpoint_host,
            m_expression,
            rows_fetched,
            revision: res.revision,
        })
    }
}

fn infer_json_type(v: &Value) -> DataType {
    match v {
        Value::Bool(_) => DataType::Boolean,
        Value::Number(n) if n.is_i64() => DataType::Int64,
        Value::Number(_) => DataType::Double,
        _ => DataType::String,
    }
}

// ---------------------------------------------------------------------------
// net.onelake.browse
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetOneLakeBrowseParams {
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub category: Option<OneLakeCategory>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetOneLakeBrowseOut {
    pub endpoint_host: String,
    pub items: Vec<OneLakeItem>,
}

#[derive(Debug)]
pub struct NetOneLakeBrowse;

impl Command for NetOneLakeBrowse {
    type Params = NetOneLakeBrowseParams;
    type Output = NetOneLakeBrowseOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.onelake.browse",
            title: "Browse OneLake catalog",
            summary: "Browse OneLake / Fabric catalog artifacts (Datasets, Datamarts, Lakehouses, Warehouses, KQL, SQL DB, Warehouse snapshots)",
            long_running: true,
            examples: &[(
                "Browse Lakehouses in OneLake",
                r#"{"category": "lakehouses"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let host = NetHost::current();
        let settings = host.load_settings()?;
        let endpoint = p
            .endpoint
            .unwrap_or_else(|| "https://api.fabric.microsoft.com/v1/workspaces".to_owned());
        let endpoint_host = parse_endpoint_host(&endpoint, settings.allow_http, true)?;
        settings.check_access("onelake", &endpoint_host)?;

        let secret = host.secrets().get("onelake")?;
        let req = NetHttpRequest {
            method: "GET".to_owned(),
            url: endpoint,
            headers: vec![("Accept".to_owned(), "application/json".to_owned())],
            body: None,
        };
        let resp = host.transport().send(
            req,
            secret.as_ref(),
            Duration::from_secs(settings.timeout_seconds),
            ctx.cancel_token().clone(),
        )?;

        let items: Vec<OneLakeItem> = serde_json::from_str::<Vec<OneLakeItem>>(&resp.body)
            .or_else(|_| {
                serde_json::from_str::<Value>(&resp.body).and_then(|v| {
                    serde_json::from_value(v.get("value").cloned().unwrap_or(Value::Array(vec![])))
                })
            })
            .map_err(|e| NetError::Transport(format!("invalid OneLake catalog JSON: {e}")))?;

        let cat = p.category.unwrap_or(OneLakeCategory::All);
        let filtered = if cat == OneLakeCategory::All {
            items
        } else {
            items.into_iter().filter(|i| i.category == cat).collect()
        };

        Ok(NetOneLakeBrowseOut {
            endpoint_host,
            items: filtered,
        })
    }
}

// ---------------------------------------------------------------------------
// net.publish.preview / net.publish.execute
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetPublishPreviewParams {
    pub doc_id: String,
    pub workspace_name: String,
    #[serde(default)]
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetPublishPreviewOut {
    pub workspace_name: String,
    pub endpoint_host: String,
    pub model_name: String,
    pub table_count: usize,
    pub measure_count: usize,
    pub report_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensitivity_label: Option<String>,
    pub payload_bytes: usize,
    pub enabled: bool,
    pub consented: bool,
    pub blockers: Vec<String>,
}

#[derive(Debug)]
pub struct NetPublishPreview;

impl Command for NetPublishPreview {
    type Params = NetPublishPreviewParams;
    type Output = NetPublishPreviewOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.publish.preview",
            title: "Preview publish",
            summary: "Preview the publish package metadata and consent status without sending",
            examples: &[(
                "Preview publishing to a workspace",
                r#"{"docId": "doc-1", "workspaceName": "My Workspace"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = ws.get(&p.doc_id)?;
        let doc = entry.session().document();
        let host = NetHost::current();
        let settings = host.load_settings().unwrap_or_default();
        let endpoint = p
            .endpoint
            .unwrap_or_else(|| "https://api.powerbi.com/v1.0/myorg/imports".to_owned());
        let endpoint_host = parse_endpoint_host(&endpoint, settings.allow_http, true)?;
        let consented = settings.has_consent("publish", &endpoint_host);

        let (model_name, table_count, measure_count, sensitivity_label) = match doc.model.as_ref() {
            Some(m) => (
                m.name.clone(),
                m.tables.len(),
                m.tables.iter().map(|t| t.measures.len()).sum(),
                m.annotations
                    .iter()
                    .find(|a| a.name == "dashcraft:sensitivityLabel")
                    .map(|a| a.value.clone()),
            ),
            None => ("(none)".to_owned(), 0, 0, None),
        };
        let report_count = doc.reports.len();

        let payload = json!({
            "workspace": p.workspace_name,
            "model": model_name,
            "tables": table_count,
            "measures": measure_count,
            "reports": report_count,
            "sensitivityLabel": sensitivity_label,
        });
        let payload_bytes = serde_json::to_vec(&payload).map(|b| b.len()).unwrap_or(0);

        let mut blockers = Vec::new();
        if !settings.enabled {
            blockers.push(
                "Network connectors are disabled (enable in Options or net.settings.set)"
                    .to_owned(),
            );
        }
        if !consented {
            blockers.push(format!("Consent required for publish on {endpoint_host}"));
        }

        Ok(NetPublishPreviewOut {
            workspace_name: p.workspace_name,
            endpoint_host,
            model_name,
            table_count,
            measure_count,
            report_count,
            sensitivity_label,
            payload_bytes,
            enabled: settings.enabled,
            consented,
            blockers,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetPublishExecuteParams {
    pub doc_id: String,
    pub workspace_name: String,
    #[serde(default)]
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetPublishExecuteOut {
    pub workspace_name: String,
    pub endpoint_host: String,
    pub status: u16,
    pub response_summary: String,
}

#[derive(Debug)]
pub struct NetPublishExecute;

impl Command for NetPublishExecute {
    type Params = NetPublishExecuteParams;
    type Output = NetPublishExecuteOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.publish.execute",
            title: "Publish to workspace",
            summary: "Publish the open model/report package to a Power BI / Fabric workspace (opt-in)",
            long_running: true,
            agent_safe: false,
            examples: &[(
                "Publish to My Workspace",
                r#"{"docId": "doc-1", "workspaceName": "My Workspace"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(NetError::Forbidden("agents cannot publish models".to_owned()).into());
        }
        let entry = ws.get(&p.doc_id)?;
        let doc = entry.session().document();
        let host = NetHost::current();
        let settings = host.load_settings()?;
        let endpoint = p
            .endpoint
            .unwrap_or_else(|| "https://api.powerbi.com/v1.0/myorg/imports".to_owned());
        let endpoint_host = parse_endpoint_host(&endpoint, settings.allow_http, true)?;
        settings.check_access("publish", &endpoint_host)?;

        let secret = host.secrets().get("publish")?;
        let model_name = doc
            .model
            .as_ref()
            .map_or_else(|| "(none)".to_owned(), |m| m.name.clone());
        let table_count = doc.model.as_ref().map_or(0, |m| m.tables.len());
        let payload = json!({
            "workspace": p.workspace_name,
            "modelName": model_name,
            "tableCount": table_count,
            "reportCount": doc.reports.len(),
        });
        let body =
            serde_json::to_string(&payload).map_err(|e| NetError::InvalidInput(e.to_string()))?;

        let req = NetHttpRequest {
            method: "POST".to_owned(),
            url: endpoint,
            headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
            body: Some(body),
        };
        let resp = host.transport().send(
            req,
            secret.as_ref(),
            Duration::from_secs(settings.timeout_seconds),
            ctx.cancel_token().clone(),
        )?;

        Ok(NetPublishExecuteOut {
            workspace_name: p.workspace_name,
            endpoint_host,
            status: resp.status,
            response_summary: resp.body.chars().take(240).collect(),
        })
    }
}
