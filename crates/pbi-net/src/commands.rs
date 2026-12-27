//! Registry commands (`net.*`) for opt-in network/cloud connectors and Publish.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use pbi_model::{
    Column, ColumnKind, CreateTable, DataType, Partition, PartitionMode, PartitionSource, Table,
};
use pbi_ops::{CallerKind, Category, Command, CommandMeta, Ctx, OpError, Workspace};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::connect::credentials::{Credential, CredentialStore, KeychainCredentialStore};
use crate::connect::diagnostics::Diagnostics;
use crate::connect::http::UreqConnectTransport;
use crate::connect::oauth::{self, OAuthClient, REFRESH_SKEW_SECS};
use crate::connect::query::QueryPlan;
use crate::connect::sdk::{
    AuthKind, CancellationToken as ConnectCancel, Context as ConnectContext, DataSourceRef,
    ExecRequest, NavNode,
};
use crate::connect::value::{DataType as ConnectDataType, Value as ConnectValue};
use crate::connectors::{
    ConnectorKind, ConnectorTarget, NetHttpRequest, OneLakeCategory, OneLakeItem,
    build_m_expression, parse_endpoint_host,
};
use crate::error::NetError;
use crate::host_bridge::inspect_handle_offline;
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
                "postgreSql".to_owned(),
                "mySql".to_owned(),
                "snowflake".to_owned(),
                "databricks".to_owned(),
                "bigQuery".to_owned(),
                "googleSheets".to_owned(),
                "sharePoint".to_owned(),
                "azureStorage".to_owned(),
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

/// Supported authentication scheme for `net.credential.set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum CredentialScheme {
    Anonymous,
    Basic,
    Database,
    Windows,
    Oauth2,
    Sas,
    ApiKey,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetCredentialSetParams {
    pub connector_id: String,
    #[serde(default)]
    pub secret: Option<String>,
    /// Optional scoped resource path (e.g. `server;database` or `https://api.example.com/`).
    #[serde(default)]
    pub source_key: Option<String>,
    /// Optional structured authentication scheme.
    #[serde(default)]
    pub scheme: Option<CredentialScheme>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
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
        let host = NetHost::current();
        if let Some(scheme) = p.scheme {
            let cred = match scheme {
                CredentialScheme::Anonymous => Credential::Anonymous,
                CredentialScheme::Windows => Credential::Windows,
                CredentialScheme::Basic | CredentialScheme::Database => {
                    let username = p.username.unwrap_or_default();
                    let password = p.password.or(p.secret).unwrap_or_default();
                    if username.trim().is_empty() {
                        return Err(NetError::InvalidInput(
                            "username is required for basic/database credentials".to_owned(),
                        )
                        .into());
                    }
                    Credential::UsernamePassword { username, password }
                }
                CredentialScheme::ApiKey | CredentialScheme::Sas => {
                    let key = p.api_key.or(p.secret).unwrap_or_default();
                    if key.trim().is_empty() {
                        return Err(NetError::InvalidInput(
                            "apiKey or secret is required".to_owned(),
                        )
                        .into());
                    }
                    Credential::Key { key }
                }
                CredentialScheme::Oauth2 => {
                    let access_token = p.access_token.or(p.secret).unwrap_or_default();
                    if access_token.trim().is_empty() {
                        return Err(NetError::InvalidInput(
                            "accessToken or secret is required for oauth2".to_owned(),
                        )
                        .into());
                    }
                    Credential::OAuth {
                        access_token,
                        refresh_token: p.refresh_token,
                        expires_at_unix: None,
                    }
                }
            };
            let store = KeychainCredentialStore::new(host.secrets_arc());
            let scope = DataSourceRef::new(
                connect_kind_for_id(p.connector_id.trim()),
                p.source_key.as_deref().unwrap_or(p.connector_id.trim()),
            );
            store
                .put(&scope, cred)
                .map_err(|e| NetError::Keychain(e.to_string()))?;
            return Ok(NetCredentialOut {
                connector_id: p.connector_id,
                stored: true,
            });
        }
        let raw_secret = p.secret.ok_or_else(|| {
            NetError::InvalidInput("secret (or scheme + fields) is required".to_owned())
        })?;
        let secret = NetSecret::new(raw_secret)?;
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
    #[serde(default)]
    pub source_key: Option<String>,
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
        let id = p.connector_id.trim();
        let mut removed = host.secrets().delete(id)?;
        let store = KeychainCredentialStore::new(host.secrets_arc());
        let kind = connect_kind_for_id(id);
        if let Some(sk) = p.source_key.as_deref().filter(|s| !s.trim().is_empty()) {
            let scope = DataSourceRef::new(kind, sk.trim());
            if store.get(&scope).is_some() {
                let _ = store.remove(&scope);
                removed = true;
            }
        }
        let fallback_scope = DataSourceRef::new(kind, id);
        if store.get(&fallback_scope).is_some() {
            let _ = store.remove(&fallback_scope);
            removed = true;
        }
        Ok(NetCredentialOut {
            connector_id: p.connector_id,
            stored: !removed,
        })
    }
}

// ---------------------------------------------------------------------------
// net.credential.status
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetCredentialStatusParams {
    pub connector_id: String,
    #[serde(default)]
    pub source_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetCredentialStatusOut {
    pub connector_id: String,
    pub configured: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_unix: Option<i64>,
    #[serde(default)]
    pub needs_refresh: bool,
    #[serde(default)]
    pub google_oauth_client_configured: bool,
}

#[derive(Debug)]
pub struct NetCredentialStatus;

impl Command for NetCredentialStatus {
    type Params = NetCredentialStatusParams;
    type Output = NetCredentialStatusOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.credential.status",
            title: "Inspect connector credential status",
            summary: "Show whether a connector credential is configured, its scheme, and OAuth expiry (never exposes secrets)",
            examples: &[(
                "Check Google Sheets credential status",
                r#"{"connectorId": "googleSheets"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let host = NetHost::current();
        let id = p.connector_id.trim();
        let kind = connect_kind_for_id(id);
        let resource = DataSourceRef::new(
            kind,
            p.source_key
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(id),
        );
        let cred = lookup_stored_credential(&host, id, &resource);
        let now = oauth::now_unix();
        let (configured, scheme, expires_at_unix, needs_refresh) = match cred {
            Some(c) => {
                let s = match &c {
                    Credential::Anonymous => "anonymous",
                    Credential::UsernamePassword { .. } => "database",
                    Credential::Windows => "windows",
                    Credential::Key { .. } => "apiKey",
                    Credential::OAuth { .. } => "oauth2",
                };
                let exp = match &c {
                    Credential::OAuth {
                        expires_at_unix, ..
                    } => *expires_at_unix,
                    _ => None,
                };
                let needs = c.needs_refresh(now, REFRESH_SKEW_SECS);
                (true, Some(s.to_owned()), exp, needs)
            }
            None => (false, None, None, false),
        };
        let google_oauth_client_configured = load_google_oauth_client(&host, None, None).is_ok();
        Ok(NetCredentialStatusOut {
            connector_id: p.connector_id,
            configured,
            scheme,
            expires_at_unix,
            needs_refresh,
            google_oauth_client_configured,
        })
    }
}

// ---------------------------------------------------------------------------
// net.oauth.google.login
// ---------------------------------------------------------------------------

const GOOGLE_OAUTH_CLIENT_SECRET_KEY: &str = "oauth:google:client";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredOAuthClientConfig {
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
}

fn load_google_oauth_client(
    host: &NetHost,
    client_id: Option<&str>,
    client_secret: Option<&str>,
) -> Result<OAuthClient, NetError> {
    if let Some(id) = client_id.map(str::trim).filter(|s| !s.is_empty()) {
        return OAuthClient::google(id.to_owned(), client_secret.map(str::to_owned))
            .map_err(|e| NetError::InvalidInput(e.to_string()));
    }
    if let Ok(Some(raw)) = host.secrets().get(GOOGLE_OAUTH_CLIENT_SECRET_KEY)
        && let Ok(cfg) = serde_json::from_str::<StoredOAuthClientConfig>(raw.expose())
        && !cfg.client_id.trim().is_empty()
    {
        return OAuthClient::google(cfg.client_id, cfg.client_secret)
            .map_err(|e| NetError::InvalidInput(e.to_string()));
    }
    OAuthClient::google_from_env().map_err(|e| NetError::InvalidInput(e.to_string()))
}

fn save_google_oauth_client(host: &NetHost, client: &OAuthClient) -> Result<(), NetError> {
    let cfg = StoredOAuthClientConfig {
        client_id: client.client_id.clone(),
        client_secret: client.client_secret.clone(),
    };
    let json = serde_json::to_string(&cfg)
        .map_err(|e| NetError::Keychain(format!("serializing OAuth client config: {e}")))?;
    let secret = NetSecret::new(json)?;
    host.secrets().set(GOOGLE_OAUTH_CLIENT_SECRET_KEY, &secret)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetOAuthGoogleLoginParams {
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub save_client: Option<bool>,
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
    #[serde(default)]
    pub target_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetOAuthGoogleLoginOut {
    pub signed_in: bool,
    pub connector_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_unix: Option<i64>,
}

#[derive(Debug)]
pub struct NetOAuthGoogleLogin;

impl Command for NetOAuthGoogleLogin {
    type Params = NetOAuthGoogleLoginParams;
    type Output = NetOAuthGoogleLoginOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.oauth.google.login",
            title: "Sign in with Google (OAuth 2.0)",
            summary: "Run an interactive OAuth 2.0 PKCE sign-in with loopback redirect and store the tokens in the OS keychain",
            long_running: true,
            agent_safe: false,
            writes_files: true,
            examples: &[(
                "Sign in with Google for Google Sheets",
                r#"{"timeoutSeconds": 180}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(NetError::Forbidden(
                "agents cannot initiate interactive OAuth logins".to_owned(),
            )
            .into());
        }
        let host = NetHost::current();
        let client =
            load_google_oauth_client(&host, p.client_id.as_deref(), p.client_secret.as_deref())?;
        if p.save_client.unwrap_or(false) {
            save_google_oauth_client(&host, &client)?;
        }
        let timeout_secs = p.timeout_seconds.unwrap_or(180).clamp(15, 600);
        let client_for_login = client.clone();
        let cred = tokio::task::spawn_blocking(move || {
            let transport = UreqConnectTransport;
            let diag = Diagnostics::default();
            oauth::interactive_login(
                &transport,
                &client_for_login,
                Duration::from_secs(timeout_secs),
                &diag,
            )
        })
        .await
        .map_err(|e| NetError::Transport(format!("OAuth login task failed: {e}")))?
        .map_err(|e| NetError::Transport(e.to_string()))?;

        let expires_at_unix = match &cred {
            Credential::OAuth {
                expires_at_unix, ..
            } => *expires_at_unix,
            _ => None,
        };
        let store = KeychainCredentialStore::new(host.secrets_arc());
        let fallback_scope = DataSourceRef::new("GoogleSheets", "googleSheets");
        store
            .put(&fallback_scope, cred.clone())
            .map_err(|e| NetError::Keychain(e.to_string()))?;
        if let Some(target_url) = p.target_url.as_deref().filter(|s| !s.trim().is_empty()) {
            let scoped = DataSourceRef::new("GoogleSheets", target_url.trim());
            store
                .put(&scoped, cred)
                .map_err(|e| NetError::Keychain(e.to_string()))?;
        }

        Ok(NetOAuthGoogleLoginOut {
            signed_in: true,
            connector_id: "googleSheets".to_owned(),
            expires_at_unix,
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
    /// When true (and enabled + consented), executes a bounded live preview against the connector.
    #[serde(default)]
    pub fetch_live: bool,
    /// Optional row cap for live preview (default 50).
    #[serde(default)]
    pub row_limit: Option<usize>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<Value>>,
    #[serde(default)]
    pub foldable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_sql_preview: Option<String>,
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
            summary: "Preview a network/cloud connector request, generated M expression, and optional live rows",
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
        let require_http = matches!(
            p.target.kind,
            ConnectorKind::Web
                | ConnectorKind::Odata
                | ConnectorKind::GoogleSheets
                | ConnectorKind::SharePoint
                | ConnectorKind::AzureStorage
        );
        let endpoint_host =
            parse_endpoint_host(&p.target.endpoint, settings.allow_http, require_http)?;
        let connector = p.target.kind.as_str().to_owned();
        let consented = settings.has_consent(&connector, &endpoint_host);
        let fallback_resource = DataSourceRef::new(connect_kind_for_id(&connector), &connector);
        let raw_endpoint_resource =
            DataSourceRef::new(connect_kind_for_id(&connector), p.target.endpoint.trim());
        let resource_for_cred = connect_registry_id(p.target.kind)
            .and_then(|id| {
                let reg = host.connect_registry();
                let conn = reg.get(id).ok()?;
                let params = target_to_connect_params(&p.target);
                conn.resource(&params).ok()
            })
            .unwrap_or_else(|| fallback_resource.clone());
        let has_credential = lookup_stored_credential(&host, &connector, &resource_for_cred)
            .or_else(|| lookup_stored_credential(&host, &connector, &raw_endpoint_resource))
            .is_some();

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

        let mut columns = Vec::new();
        let mut rows = Vec::new();
        let mut foldable = matches!(p.target.kind, ConnectorKind::SqlServer);
        let mut native_sql_preview = None;

        if p.fetch_live
            && blockers.is_empty()
            && let Some(connect_id) = connect_registry_id(p.target.kind)
        {
            let reg = host.connect_registry();
            if let Ok(conn) = reg.get(connect_id) {
                let params = target_to_connect_params(&p.target);
                let resource = conn
                    .resource(&params)
                    .map_err(|e| NetError::InvalidInput(e.to_string()))?;
                let cred = resolve_connect_credential(&host, &connector, &resource);
                let cancel = ConnectCancel::default();
                let diag = Diagnostics::default();
                let exec_ctx = ConnectContext {
                    credential: Some(cred),
                    cancel,
                    diagnostics: &diag,
                };
                let item = target_to_item_path(&p.target);
                let req = ExecRequest {
                    item,
                    plan: QueryPlan::new(),
                    row_limit: Some(p.row_limit.unwrap_or(50).min(500)),
                };
                let res = conn
                    .execute(&params, &req, &exec_ctx)
                    .map_err(|e| NetError::Transport(e.to_string()))?;
                columns = res
                    .table
                    .schema
                    .columns
                    .iter()
                    .map(|c| c.name.clone())
                    .collect();
                rows = res
                    .table
                    .rows
                    .iter()
                    .map(|r| r.iter().map(connect_value_to_json).collect())
                    .collect();
                foldable = conn.info().capabilities.folding;
                native_sql_preview = res.native_query;
            }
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
            columns,
            rows,
            foldable,
            native_sql_preview,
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
    /// When true, fetches live schema/rows via the connector.
    #[serde(default)]
    pub fetch_live: bool,
    /// Optional storage mode (`"import"` or `"directQuery"`).
    #[serde(default)]
    pub storage_mode: Option<String>,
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
        let require_http = matches!(
            p.target.kind,
            ConnectorKind::Web
                | ConnectorKind::Odata
                | ConnectorKind::GoogleSheets
                | ConnectorKind::SharePoint
                | ConnectorKind::AzureStorage
        );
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

        if p.fetch_live
            && let Some(connect_id) = connect_registry_id(p.target.kind)
        {
            let reg = host.connect_registry();
            if let Ok(conn) = reg.get(connect_id) {
                let params = target_to_connect_params(&p.target);
                let resource = conn
                    .resource(&params)
                    .map_err(|e| NetError::InvalidInput(e.to_string()))?;
                let cred = resolve_connect_credential(&host, &connector, &resource);
                let cancel = ConnectCancel::default();
                let diag = Diagnostics::default();
                let exec_ctx = ConnectContext {
                    credential: Some(cred),
                    cancel,
                    diagnostics: &diag,
                };
                let req = ExecRequest {
                    item: target_to_item_path(&p.target),
                    plan: QueryPlan::new(),
                    row_limit: None,
                };
                let res = conn
                    .execute(&params, &req, &exec_ctx)
                    .map_err(|e| NetError::Transport(e.to_string()))?;
                rows_fetched = res.table.rows.len();
                if !res.table.schema.columns.is_empty() {
                    columns = res
                        .table
                        .schema
                        .columns
                        .iter()
                        .map(|c| Column {
                            name: c.name.clone(),
                            data_type: connect_type_to_model(c.data_type),
                            kind: ColumnKind::Data {
                                source_column: c.name.clone(),
                            },
                            ..Column::default()
                        })
                        .collect();
                }
            }
        } else if p.fetch_live && matches!(p.target.kind, ConnectorKind::Web | ConnectorKind::Odata)
        {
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
        let partition_mode = match p.storage_mode.as_deref() {
            Some(m) if m.eq_ignore_ascii_case("directQuery") => PartitionMode::DirectQuery,
            _ => PartitionMode::Import,
        };
        let table = Table {
            name: p.table_name.clone(),
            columns,
            partitions: vec![Partition {
                name: p.table_name.clone(),
                mode: partition_mode,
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

// ---------------------------------------------------------------------------
// Helpers bridging ConnectorKind <-> openbi-connect
// ---------------------------------------------------------------------------

fn connect_kind_for_id(id: &str) -> &str {
    match id {
        "sqlServer" | "sql" | "SQL" => "SQL",
        "postgreSql" | "postgres" | "PostgreSQL" => "PostgreSQL",
        "mySql" | "mysql" | "MySQL" => "MySQL",
        "snowflake" | "Snowflake" => "Snowflake",
        "databricks" | "Databricks" => "Databricks",
        "bigQuery" | "bigquery" | "BigQuery" => "BigQuery",
        "odata" | "OData" => "OData",
        "dataverse" | "Dataverse" => "Dataverse",
        "analysisServices" | "xmla" | "AnalysisServices" => "AnalysisServices",
        "sharePoint" | "sharepoint" | "SharePoint" => "SharePoint",
        "azureStorage" | "AzureStorage" => "AzureStorage",
        "googleSheets" | "gsheets" | "GoogleSheets" => "GoogleSheets",
        "web" | "rest" | "Web" => "Web",
        other => other,
    }
}

fn connect_registry_id(kind: ConnectorKind) -> Option<&'static str> {
    match kind {
        ConnectorKind::SqlServer => Some("SQL"),
        ConnectorKind::PostgreSql => Some("PostgreSQL"),
        ConnectorKind::MySql => Some("MySQL"),
        ConnectorKind::Snowflake => Some("Snowflake"),
        ConnectorKind::Databricks => Some("Databricks"),
        ConnectorKind::BigQuery => Some("BigQuery"),
        ConnectorKind::Odata => Some("OData"),
        ConnectorKind::Dataverse => Some("Dataverse"),
        ConnectorKind::AnalysisServices => Some("AnalysisServices"),
        ConnectorKind::SharePoint => Some("SharePoint"),
        ConnectorKind::AzureStorage => Some("AzureStorage"),
        ConnectorKind::GoogleSheets => Some("GoogleSheets"),
        ConnectorKind::Web => Some("Web"),
        ConnectorKind::Onelake | ConnectorKind::Dataflows => None,
    }
}

fn target_to_connect_params(target: &ConnectorTarget) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    match target.kind {
        ConnectorKind::SqlServer
        | ConnectorKind::PostgreSql
        | ConnectorKind::MySql
        | ConnectorKind::Dataverse
        | ConnectorKind::AnalysisServices => {
            m.insert("server".to_owned(), target.endpoint.trim().to_owned());
            if let Some(db) = target.database.as_deref().filter(|d| !d.trim().is_empty()) {
                m.insert("database".to_owned(), db.trim().to_owned());
            }
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                m.insert("query".to_owned(), q.to_owned());
            }
        }
        ConnectorKind::Snowflake => {
            m.insert("server".to_owned(), target.endpoint.trim().to_owned());
            if let Some(wh) = target.warehouse.as_deref().filter(|w| !w.trim().is_empty()) {
                m.insert("warehouse".to_owned(), wh.trim().to_owned());
            }
            if let Some(db) = target.database.as_deref().filter(|d| !d.trim().is_empty()) {
                m.insert("database".to_owned(), db.trim().to_owned());
            }
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                m.insert("query".to_owned(), q.to_owned());
            }
        }
        ConnectorKind::Databricks => {
            m.insert("host".to_owned(), target.endpoint.trim().to_owned());
            if let Some(hp) = target
                .http_path
                .as_deref()
                .or(target.database.as_deref())
                .filter(|d| !d.trim().is_empty())
            {
                m.insert("httpPath".to_owned(), hp.trim().to_owned());
            }
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                m.insert("query".to_owned(), q.to_owned());
            }
        }
        ConnectorKind::BigQuery => {
            m.insert("project".to_owned(), target.endpoint.trim().to_owned());
            if let Some(q) = target.query.as_deref().filter(|q| !q.trim().is_empty()) {
                m.insert("query".to_owned(), q.to_owned());
            }
        }
        ConnectorKind::GoogleSheets
        | ConnectorKind::Web
        | ConnectorKind::Odata
        | ConnectorKind::SharePoint
        | ConnectorKind::AzureStorage => {
            m.insert("url".to_owned(), target.endpoint.trim().to_owned());
        }
        _ => {
            m.insert("endpoint".to_owned(), target.endpoint.trim().to_owned());
        }
    }
    m
}

fn target_to_item_path(target: &ConnectorTarget) -> Vec<String> {
    let Some(item) = target
        .item
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Vec::new();
    };
    match target.kind {
        ConnectorKind::SqlServer => {
            if let Some((schema, tbl)) = item.split_once('.') {
                vec![schema.to_owned(), tbl.to_owned()]
            } else {
                vec!["dbo".to_owned(), item.to_owned()]
            }
        }
        ConnectorKind::PostgreSql | ConnectorKind::Snowflake => {
            if let Some((schema, tbl)) = item.split_once('.') {
                vec![schema.to_owned(), tbl.to_owned()]
            } else {
                vec!["public".to_owned(), item.to_owned()]
            }
        }
        ConnectorKind::MySql | ConnectorKind::Databricks | ConnectorKind::BigQuery => {
            if let Some((schema, tbl)) = item.split_once('.') {
                vec![schema.to_owned(), tbl.to_owned()]
            } else {
                vec![item.to_owned()]
            }
        }
        ConnectorKind::GoogleSheets => {
            if let Some(name) = item.strip_prefix("DefinedName:") {
                vec!["DefinedName".to_owned(), name.to_owned()]
            } else if let Some(name) = item.strip_prefix("Table:") {
                vec!["Table".to_owned(), name.to_owned()]
            } else {
                vec![item.to_owned()]
            }
        }
        _ => vec![item.to_owned()],
    }
}

fn lookup_stored_credential(
    host: &NetHost,
    connector_id: &str,
    resource: &DataSourceRef,
) -> Option<Credential> {
    let store = KeychainCredentialStore::new(host.secrets_arc());
    if let Some(c) = store.get(resource) {
        return Some(c);
    }
    let fallback_scope = DataSourceRef::new(connect_kind_for_id(connector_id), connector_id);
    if let Some(c) = store.get(&fallback_scope) {
        return Some(c);
    }
    if let Ok(Some(raw)) = host.secrets().get(connector_id) {
        let s = raw.expose();
        if let Ok(parsed) = serde_json::from_str::<Credential>(s) {
            return Some(parsed);
        }
        return Some(Credential::Key { key: s.to_owned() });
    }
    None
}

fn resolve_connect_credential(
    host: &NetHost,
    connector_id: &str,
    resource: &DataSourceRef,
) -> Credential {
    let cred =
        lookup_stored_credential(host, connector_id, resource).unwrap_or(Credential::Anonymous);
    if matches!(cred, Credential::OAuth { .. })
        && cred.needs_refresh(oauth::now_unix(), REFRESH_SKEW_SECS)
        && connect_kind_for_id(connector_id) == "GoogleSheets"
        && let Ok(client) = load_google_oauth_client(host, None, None)
    {
        let transport = UreqConnectTransport;
        let diag = Diagnostics::default();
        if let Ok(refreshed) = oauth::refresh(&transport, &client, &cred, &diag) {
            let store = KeychainCredentialStore::new(host.secrets_arc());
            let _ = store.put(resource, refreshed.clone());
            let fallback_scope =
                DataSourceRef::new(connect_kind_for_id(connector_id), connector_id);
            let _ = store.put(&fallback_scope, refreshed.clone());
            return refreshed;
        }
    }
    cred
}

fn connect_value_to_json(v: &ConnectValue) -> Value {
    match v {
        ConnectValue::Null => Value::Null,
        ConnectValue::Logical(b) => Value::Bool(*b),
        ConnectValue::Int64(n) => json!(n),
        ConnectValue::Number(n) => json!(n),
        ConnectValue::Decimal(s) => Value::String(s.clone()),
        ConnectValue::Text(s) => Value::String(s.clone()),
        ConnectValue::Date(d) => Value::String(d.to_string()),
        ConnectValue::Time(t) => Value::String(t.to_string()),
        ConnectValue::DateTime(dt) => Value::String(dt.to_string()),
        ConnectValue::Binary(b) => Value::String(format!("<binary {} bytes>", b.len())),
        ConnectValue::Error(e) => Value::String(format!("Error: {}", e.message)),
    }
}

fn connect_type_to_model(dt: ConnectDataType) -> DataType {
    match dt {
        ConnectDataType::Int64 => DataType::Int64,
        ConnectDataType::Number => DataType::Double,
        ConnectDataType::Decimal => DataType::Decimal,
        ConnectDataType::Logical => DataType::Boolean,
        ConnectDataType::Date | ConnectDataType::Time | ConnectDataType::DateTime => {
            DataType::DateTime
        }
        ConnectDataType::Binary => DataType::Binary,
        ConnectDataType::Text | ConnectDataType::Null | ConnectDataType::Any => DataType::String,
    }
}

fn auth_kind_label(a: AuthKind) -> String {
    match a {
        AuthKind::Anonymous => "anonymous",
        AuthKind::UsernamePassword => "database",
        AuthKind::Windows => "windows",
        AuthKind::Key => "apiKey",
        AuthKind::OAuth | AuthKind::Aad => "oauth2",
    }
    .to_owned()
}

// ---------------------------------------------------------------------------
// net.connector.catalog
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConnectorCatalogParams {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorParamSpecDto {
    pub name: String,
    pub label: String,
    pub required: bool,
    pub placeholder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorCapabilitiesDto {
    pub supports_folding: bool,
    pub supports_direct_query: bool,
    pub supports_native_query: bool,
    pub supports_incremental: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorCatalogEntry {
    pub id: String,
    pub kind: ConnectorKind,
    pub name: String,
    pub category: String,
    pub description: String,
    pub auth_modes: Vec<String>,
    pub capabilities: ConnectorCapabilitiesDto,
    pub params: Vec<ConnectorParamSpecDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetConnectorCatalogOut {
    pub connectors: Vec<ConnectorCatalogEntry>,
}

#[derive(Debug)]
pub struct NetConnectorCatalog;

impl Command for NetConnectorCatalog {
    type Params = NetConnectorCatalogParams;
    type Output = NetConnectorCatalogOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.connector.catalog",
            title: "List available data connectors",
            summary: "Return the catalog of opt-in data connectors, auth modes, capabilities, and parameter specs",
            examples: &[("List data connectors", "{}")],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, _p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let host = NetHost::current();
        let reg = host.connect_registry();
        let mut connectors = Vec::new();

        for info in reg.list() {
            let (kind, category, desc) = match info.kind.as_str() {
                "SQL" => (
                    ConnectorKind::SqlServer,
                    "Database",
                    "SQL Server (native TDS via tiberius, query folding, DirectQuery)",
                ),
                "PostgreSQL" => (
                    ConnectorKind::PostgreSql,
                    "Database",
                    "PostgreSQL database (wire protocol, query folding, DirectQuery)",
                ),
                "MySQL" => (
                    ConnectorKind::MySql,
                    "Database",
                    "MySQL / MariaDB (wire protocol, query folding, DirectQuery)",
                ),
                "Snowflake" => (
                    ConnectorKind::Snowflake,
                    "Database",
                    "Snowflake Cloud Data Warehouse (SQL REST API v2, query folding)",
                ),
                "Databricks" => (
                    ConnectorKind::Databricks,
                    "Azure",
                    "Azure Databricks SQL Warehouses (Statement Execution API, query folding)",
                ),
                "BigQuery" => (
                    ConnectorKind::BigQuery,
                    "Database",
                    "Google BigQuery (REST API v2, Standard SQL query folding)",
                ),
                "OData" => (
                    ConnectorKind::Odata,
                    "Other",
                    "OData v4 feed ($metadata EDM, @odata.nextLink pagination, OData folding)",
                ),
                "Dataverse" => (
                    ConnectorKind::Dataverse,
                    "Power Platform",
                    "Microsoft Dataverse Web API v9.2 (OData v4 query folding)",
                ),
                "AnalysisServices" => (
                    ConnectorKind::AnalysisServices,
                    "Database",
                    "Analysis Services / Power BI XMLA endpoint (SOAP/XMLA)",
                ),
                "SharePoint" => (
                    ConnectorKind::SharePoint,
                    "Online Services",
                    "SharePoint Online lists and document libraries (REST API)",
                ),
                "AzureStorage" => (
                    ConnectorKind::AzureStorage,
                    "Azure",
                    "Azure Blob Storage, ADLS Gen2, and OneLake containers",
                ),
                "GoogleSheets" => (
                    ConnectorKind::GoogleSheets,
                    "Online Services",
                    "Google Sheets API v4 (sheets, named ranges, typed cells)",
                ),
                "Web" => (
                    ConnectorKind::Web,
                    "Other",
                    "Web / REST JSON API (Anonymous, Basic, API Key, OAuth2, pagination)",
                ),
                _ => continue,
            };
            connectors.push(ConnectorCatalogEntry {
                id: kind.as_str().to_owned(),
                kind,
                name: info.publish.name,
                category: category.to_owned(),
                description: desc.to_owned(),
                auth_modes: info.auth_kinds.into_iter().map(auth_kind_label).collect(),
                capabilities: ConnectorCapabilitiesDto {
                    supports_folding: info.capabilities.folding,
                    supports_direct_query: info.capabilities.direct_query,
                    supports_native_query: info.capabilities.native_query,
                    supports_incremental: false,
                },
                params: info
                    .params
                    .into_iter()
                    .map(|p| ConnectorParamSpecDto {
                        name: p.key,
                        label: p.caption,
                        required: p.required,
                        placeholder: p.sample,
                    })
                    .collect(),
            });
        }

        // Append Fabric catalog connectors that use dedicated endpoints/commands.
        for (kind, cat, desc) in [
            (
                ConnectorKind::Onelake,
                "Microsoft Fabric",
                "OneLake / Fabric catalog artifacts",
            ),
            (
                ConnectorKind::Dataflows,
                "Microsoft Fabric",
                "Power BI / Fabric Dataflows",
            ),
        ] {
            connectors.push(ConnectorCatalogEntry {
                id: kind.as_str().to_owned(),
                kind,
                name: kind.label().to_owned(),
                category: cat.to_owned(),
                description: desc.to_owned(),
                auth_modes: vec!["anonymous".to_owned(), "oauth2".to_owned()],
                capabilities: ConnectorCapabilitiesDto {
                    supports_folding: false,
                    supports_direct_query: false,
                    supports_native_query: false,
                    supports_incremental: false,
                },
                params: vec![ConnectorParamSpecDto {
                    name: "endpoint".to_owned(),
                    label: "Endpoint".to_owned(),
                    required: true,
                    placeholder: "https://...".to_owned(),
                }],
            });
        }

        Ok(NetConnectorCatalogOut { connectors })
    }
}

// ---------------------------------------------------------------------------
// net.connector.test
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConnectorTestParams {
    pub target: ConnectorTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetConnectorTestOut {
    pub ok: bool,
    pub latency_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug)]
pub struct NetConnectorTest;

impl Command for NetConnectorTest {
    type Params = NetConnectorTestParams;
    type Output = NetConnectorTestOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.connector.test",
            title: "Test network connector connection",
            summary: "Validate opt-in consent, keychain credentials, and live connectivity for a data connector",
            long_running: true,
            agent_safe: false,
            examples: &[(
                "Test a SQL Server connection",
                r#"{"target": {"kind": "sqlServer", "endpoint": "localhost,1433", "database": "AdventureWorks"}}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(NetError::Forbidden(
                "agents cannot execute live connection tests".to_owned(),
            )
            .into());
        }
        let host = NetHost::current();
        let settings = host.load_settings()?;
        let require_http = matches!(
            p.target.kind,
            ConnectorKind::Web
                | ConnectorKind::Odata
                | ConnectorKind::GoogleSheets
                | ConnectorKind::SharePoint
                | ConnectorKind::AzureStorage
        );
        let endpoint_host =
            parse_endpoint_host(&p.target.endpoint, settings.allow_http, require_http)?;
        let connector = p.target.kind.as_str();
        settings.check_access(connector, &endpoint_host)?;

        let started = Instant::now();
        let Some(connect_id) = connect_registry_id(p.target.kind) else {
            return Ok(NetConnectorTestOut {
                ok: false,
                latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                error: Some(format!(
                    "Live connection testing is not implemented for {} yet.",
                    p.target.kind.label()
                )),
            });
        };

        let reg = host.connect_registry();
        let conn = reg
            .get(connect_id)
            .map_err(|e| NetError::InvalidInput(e.to_string()))?;
        let params = target_to_connect_params(&p.target);
        let resource = conn
            .resource(&params)
            .map_err(|e| NetError::InvalidInput(e.to_string()))?;
        let cred = resolve_connect_credential(&host, connector, &resource);
        let cancel = ConnectCancel::default();
        let diag = Diagnostics::default();
        let exec_ctx = ConnectContext {
            credential: Some(cred),
            cancel,
            diagnostics: &diag,
        };
        let res = conn.test_connection(&params, &exec_ctx);
        let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
        match res {
            Ok(()) => Ok(NetConnectorTestOut {
                ok: true,
                latency_ms,
                error: None,
            }),
            Err(e) => Ok(NetConnectorTestOut {
                ok: false,
                latency_ms,
                error: Some(e.to_string()),
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// net.connector.navigate
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConnectorNavigateParams {
    pub target: ConnectorTarget,
    /// Hierarchical path to expand (empty = root).
    #[serde(default)]
    pub path: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NavNodeDto {
    pub name: String,
    pub item_path: Vec<String>,
    pub kind: String,
    pub is_leaf: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetConnectorNavigateOut {
    pub nodes: Vec<NavNodeDto>,
}

#[derive(Debug)]
pub struct NetConnectorNavigate;

impl Command for NetConnectorNavigate {
    type Params = NetConnectorNavigateParams;
    type Output = NetConnectorNavigateOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.connector.navigate",
            title: "Navigate connector hierarchy",
            summary: "Browse databases, schemas, tables, views, or sheets exposed by a data connector",
            long_running: true,
            agent_safe: false,
            examples: &[(
                "List tables in SQL Server database",
                r#"{"target": {"kind": "sqlServer", "endpoint": "localhost,1433", "database": "AdventureWorks"}, "path": []}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(NetError::Forbidden(
                "agents cannot browse live network connectors".to_owned(),
            )
            .into());
        }
        let host = NetHost::current();
        let settings = host.load_settings()?;
        let require_http = matches!(
            p.target.kind,
            ConnectorKind::Web
                | ConnectorKind::Odata
                | ConnectorKind::GoogleSheets
                | ConnectorKind::SharePoint
                | ConnectorKind::AzureStorage
        );
        let endpoint_host =
            parse_endpoint_host(&p.target.endpoint, settings.allow_http, require_http)?;
        let connector = p.target.kind.as_str();
        settings.check_access(connector, &endpoint_host)?;

        let Some(connect_id) = connect_registry_id(p.target.kind) else {
            return Ok(NetConnectorNavigateOut { nodes: Vec::new() });
        };
        let reg = host.connect_registry();
        let conn = reg
            .get(connect_id)
            .map_err(|e| NetError::InvalidInput(e.to_string()))?;
        let params = target_to_connect_params(&p.target);
        let resource = conn
            .resource(&params)
            .map_err(|e| NetError::InvalidInput(e.to_string()))?;
        let cred = resolve_connect_credential(&host, connector, &resource);
        let cancel = ConnectCancel::default();
        let diag = Diagnostics::default();
        let exec_ctx = ConnectContext {
            credential: Some(cred),
            cancel,
            diagnostics: &diag,
        };
        let root = conn
            .navigate(&params, &exec_ctx)
            .map_err(|e| NetError::Transport(e.to_string()))?;
        let nodes = nav_children_at(&root, &p.path);
        Ok(NetConnectorNavigateOut {
            nodes: nodes
                .into_iter()
                .map(|n| NavNodeDto {
                    name: n.name.clone(),
                    item_path: n.key.clone(),
                    kind: format!("{:?}", n.kind),
                    is_leaf: n.is_leaf,
                    description: None,
                })
                .collect(),
        })
    }
}

fn nav_children_at<'a>(root: &'a NavNode, path: &[String]) -> Vec<&'a NavNode> {
    if path.is_empty() {
        return root.leaves();
    }
    let mut current = root;
    for seg in path {
        let Some(next) = current
            .children
            .iter()
            .find(|c| c.name == *seg || c.key.last() == Some(seg))
        else {
            return Vec::new();
        };
        current = next;
    }
    current.children.iter().collect()
}

// ---------------------------------------------------------------------------
// query.folding.inspect
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueryFoldingInspectParams {
    /// Open document id (optional when `mExpression` is passed directly).
    #[serde(default)]
    pub doc_id: Option<String>,
    /// Model table or shared query name.
    #[serde(default)]
    pub query: Option<String>,
    /// Optional M step name to inspect folding up to that step.
    #[serde(default)]
    pub step_name: Option<String>,
    /// Optional raw M expression to analyze directly (offline static analysis).
    #[serde(default)]
    pub m_expression: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueryFoldingInspectOut {
    /// `"folded"` | `"partial"` | `"notFolded"` | `"unknown"`
    pub status: String,
    pub folded_steps: usize,
    pub total_steps: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub break_reason: Option<String>,
}

#[derive(Debug)]
pub struct QueryFoldingInspect;

impl Command for QueryFoldingInspect {
    type Params = QueryFoldingInspectParams;
    type Output = QueryFoldingInspectOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "query.folding.inspect",
            title: "Inspect query folding",
            summary: "Analyze Power Query M steps for native query folding and preview compiled T-SQL",
            examples: &[(
                "Inspect folding on a SQL Server query",
                r#"{"mExpression": "let\n    Source = Sql.Database(\"srv\", \"db\"),\n    Data = Source{[Schema=\"dbo\",Item=\"Orders\"]}[Data],\n    Top10 = Table.FirstN(Data, 10)\nin\n    Top10"}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(ws: &Workspace, p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let m_expr = if let Some(expr) = p.m_expression.filter(|s| !s.trim().is_empty()) {
            expr
        } else {
            let doc_id = p.doc_id.as_deref().ok_or_else(|| {
                NetError::InvalidInput("docId or mExpression is required".to_owned())
            })?;
            let query_name = p.query.as_deref().ok_or_else(|| {
                NetError::InvalidInput("query name is required when docId is provided".to_owned())
            })?;
            let entry = ws.get(doc_id)?;
            let model = entry.session().model();
            model
                .tables
                .iter()
                .find(|t| pbi_model::names_eq(&t.name, query_name))
                .and_then(|t| {
                    t.partitions.iter().find_map(|part| match &part.source {
                        PartitionSource::M { expression } => Some(expression.clone()),
                        _ => None,
                    })
                })
                .or_else(|| {
                    model
                        .expressions
                        .iter()
                        .find(|e| pbi_model::names_eq(&e.name, query_name))
                        .map(|e| e.expression.clone())
                })
                .ok_or_else(|| {
                    NetError::InvalidInput(format!("query '{query_name}' not found in document"))
                })?
        };

        let inspection = inspect_m_expression_folding(&m_expr, p.step_name.as_deref());
        Ok(QueryFoldingInspectOut {
            status: inspection.status.as_str().to_owned(),
            folded_steps: inspection.folded_steps,
            total_steps: inspection.total_steps,
            native_query: inspection.native_query,
            break_reason: inspection.break_reason,
        })
    }
}

fn detect_m_folding_source(m_expr: &str) -> Option<(&'static str, pbi_m::FoldDialect)> {
    use pbi_m::FoldDialect;
    if m_expr.contains("Sql.Database(") || m_expr.contains("Sql.Databases(") {
        Some(("sql", FoldDialect::TSql))
    } else if m_expr.contains("PostgreSQL.Database(") {
        Some(("postgres", FoldDialect::Postgres))
    } else if m_expr.contains("MySQL.Database(") {
        Some(("mysql", FoldDialect::MySql))
    } else if m_expr.contains("Snowflake.Databases(") {
        Some(("snowflake", FoldDialect::Snowflake))
    } else if m_expr.contains("Databricks.Catalogs(") {
        Some(("databricks", FoldDialect::Databricks))
    } else if m_expr.contains("GoogleBigQuery.Database(") {
        Some(("bigquery", FoldDialect::BigQuery))
    } else if m_expr.contains("OData.Feed(") || m_expr.contains("CommonDataService.Database(") {
        Some(("odata", FoldDialect::OData))
    } else {
        None
    }
}

/// Pure offline query-folding analyzer for Power Query M `let ... in ...` expressions.
/// Recognizes foldable SQL and OData sources and compiles foldable steps
/// (`Table.SelectColumns`, `Table.RenameColumns`, `Table.Sort`, `Table.FirstN`,
/// `Table.Skip`, `Table.Distinct`, `Table.Buffer`, etc.) into native queries.
fn inspect_m_expression_folding(m_expr: &str, stop_at_step: Option<&str>) -> pbi_m::FoldInspection {
    use pbi_m::{FoldDialect, FoldHandle, FoldInspection, FoldPlan, FoldStatus, FoldStep};

    let Some((source_kind, dialect)) = detect_m_folding_source(m_expr) else {
        return FoldInspection {
            status: FoldStatus::NotFolded,
            folded_steps: 0,
            total_steps: 0,
            native_query: None,
            break_reason: Some(
                "Query does not originate from a foldable SQL or OData data source.".to_owned(),
            ),
        };
    };

    let default_schema = match dialect {
        FoldDialect::TSql => "dbo",
        FoldDialect::Postgres | FoldDialect::Snowflake => "public",
        _ => "default",
    };
    let schema =
        extract_quoted_attr(m_expr, "Schema=\"").unwrap_or_else(|| default_schema.to_owned());
    let table = extract_quoted_attr(m_expr, "Item=\"")
        .or_else(|| extract_quoted_attr(m_expr, "Name=\""))
        .unwrap_or_else(|| "Table".to_owned());

    let mut plan = FoldPlan::new();
    let mut broken_reason: Option<String> = None;
    let mut columns: Vec<String> = Vec::new();

    for line in m_expr.lines() {
        let trimmed = line.trim().trim_end_matches(',');
        if trimmed.is_empty() || trimmed == "let" || trimmed == "in" || trimmed.starts_with("//") {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.split_once('=') else {
            continue;
        };
        let step_name = lhs.trim().trim_start_matches("#\"").trim_end_matches('"');
        let rhs = rhs.trim();

        if rhs.starts_with("Sql.Database(")
            || rhs.starts_with("Sql.Databases(")
            || rhs.starts_with("PostgreSQL.Database(")
            || rhs.starts_with("MySQL.Database(")
            || rhs.starts_with("Snowflake.Databases(")
            || rhs.starts_with("Databricks.Catalogs(")
            || rhs.starts_with("GoogleBigQuery.Database(")
            || rhs.starts_with("OData.Feed(")
            || rhs.starts_with("CommonDataService.Database(")
            || rhs.contains("[Data]")
        {
            if stop_at_step.is_some_and(|s| s == step_name) {
                break;
            }
            continue;
        }

        if let Some(cols) = extract_quoted_list_after(rhs, "Table.SelectColumns(") {
            if columns.is_empty() {
                columns.clone_from(&cols);
            }
            plan.push(FoldStep::SelectColumns(cols));
        } else if let Some(n) = extract_first_usize_arg(rhs, "Table.FirstN(") {
            plan.push(FoldStep::Take(n));
        } else if let Some(n) = extract_first_usize_arg(rhs, "Table.Skip(") {
            plan.push(FoldStep::Skip(n));
        } else if rhs.starts_with("Table.Distinct(") {
            plan.push(FoldStep::Distinct);
        } else if rhs.starts_with("Table.Buffer(") {
            plan.push(FoldStep::StopFolding);
            broken_reason = Some(format!(
                "Step '{step_name}' (Table.Buffer) breaks query folding."
            ));
        } else if rhs.starts_with("Table.Sort(") {
            if let Some(col) = extract_first_quoted_in_braces(rhs) {
                if !columns.contains(&col) {
                    columns.push(col.clone());
                }
                let asc = !rhs.contains("Order.Descending");
                plan.push(FoldStep::Sort(vec![(col, asc)]));
            }
        } else if rhs.starts_with("Table.SelectRows(") {
            // Simple `[Col] = ...` / `[Col] > ...` predicate folding preview.
            if let Some(col) = extract_bracketed_col(rhs) {
                if !columns.contains(&col) {
                    columns.push(col.clone());
                }
                plan.push(FoldStep::Filter(pbi_m::FoldExpr::Not(Box::new(
                    pbi_m::FoldExpr::IsNull(Box::new(pbi_m::FoldExpr::Col(col))),
                ))));
            } else {
                broken_reason = Some(format!(
                    "Step '{step_name}' (Table.SelectRows) uses a custom predicate that cannot fold."
                ));
            }
        } else if rhs.starts_with("Table.") {
            broken_reason = Some(format!(
                "Step '{step_name}' is not supported by T-SQL query folding."
            ));
        }

        if stop_at_step.is_some_and(|s| s == step_name) {
            break;
        }
    }

    let handle = FoldHandle {
        source_kind: source_kind.to_owned(),
        resource_path: String::new(),
        item_path: vec![schema, table],
        dialect,
        columns,
        plan,
        broken_reason,
    };
    inspect_handle_offline(&handle)
}

fn extract_quoted_attr(haystack: &str, prefix: &str) -> Option<String> {
    let start = haystack.find(prefix)? + prefix.len();
    let rest = &haystack[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn extract_quoted_list_after(rhs: &str, fn_prefix: &str) -> Option<Vec<String>> {
    if !rhs.starts_with(fn_prefix) {
        return None;
    }
    let start = rhs.find('{')?;
    let end = rhs[start..].find('}')? + start;
    let inner = &rhs[start + 1..end];
    let cols: Vec<String> = inner
        .split(',')
        .filter_map(|part| {
            let t = part.trim();
            t.strip_prefix('"')?.strip_suffix('"').map(str::to_owned)
        })
        .collect();
    if cols.is_empty() { None } else { Some(cols) }
}

fn extract_first_usize_arg(rhs: &str, fn_prefix: &str) -> Option<usize> {
    if !rhs.starts_with(fn_prefix) {
        return None;
    }
    let comma = rhs.find(',')?;
    let rest = rhs[comma + 1..].trim();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<usize>().ok()
}

fn extract_first_quoted_in_braces(rhs: &str) -> Option<String> {
    let start = rhs.find('{')?;
    let rest = &rhs[start..];
    let q1 = rest.find('"')? + 1;
    let q2 = rest[q1..].find('"')?;
    Some(rest[q1..q1 + q2].to_owned())
}

fn extract_bracketed_col(rhs: &str) -> Option<String> {
    let start = rhs.find('[')? + 1;
    let end = rhs[start..].find(']')?;
    let col = rhs[start..start + end].trim();
    if col.is_empty() {
        None
    } else {
        Some(col.to_owned())
    }
}

// ---------------------------------------------------------------------------
// net.gateway.list / net.gateway.set
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetGatewayListParams {}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetGatewayListOut {
    pub gateways: Vec<crate::gateway::GatewayConfig>,
    pub mappings: Vec<crate::gateway::GatewaySourceMapping>,
}

#[derive(Debug)]
pub struct NetGatewayList;

impl Command for NetGatewayList {
    type Params = NetGatewayListParams;
    type Output = NetGatewayListOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.gateway.list",
            title: "List On-Premises / VNet Data Gateways",
            summary: "Show configured On-Premises Data Gateways and source mappings (no network call)",
            examples: &[("List configured data gateways", "{}")],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, _p: Self::Params, _ctx: &Ctx) -> Result<Self::Output, OpError> {
        let path = crate::gateway::default_gateways_path();
        let settings = crate::gateway::load_gateway_settings(&path)?;
        Ok(NetGatewayListOut {
            gateways: settings.gateways,
            mappings: settings.mappings,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetGatewaySetParams {
    #[serde(default)]
    pub gateway: Option<crate::gateway::GatewayConfig>,
    #[serde(default)]
    pub mapping: Option<crate::gateway::GatewaySourceMapping>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NetGatewaySetOut {
    pub saved: bool,
    pub gateway_count: usize,
    pub mapping_count: usize,
}

#[derive(Debug)]
pub struct NetGatewaySet;

impl Command for NetGatewaySet {
    type Params = NetGatewaySetParams;
    type Output = NetGatewaySetOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "net.gateway.set",
            title: "Configure On-Premises / VNet Data Gateway",
            summary: "Register or update an On-Premises Data Gateway or source-to-gateway mapping",
            agent_safe: false,
            writes_files: true,
            examples: &[(
                "Register an On-Premises Data Gateway",
                r#"{"gateway":{"id":"gw1","name":"Corp Gateway","kind":"onPremises","relayUrl":"https://gw.corp.local/relay","enabled":true}}"#,
            )],
            ..BASE_NET
        }
    }

    async fn run(_ws: &Workspace, p: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        if matches!(ctx.caller(), CallerKind::Agent) {
            return Err(NetError::Forbidden(
                "agents cannot modify data gateway configurations".to_owned(),
            )
            .into());
        }
        let path = crate::gateway::default_gateways_path();
        let mut settings = crate::gateway::load_gateway_settings(&path)?;
        if let Some(gw) = p.gateway {
            settings.upsert_gateway(gw);
        }
        if let Some(map) = p.mapping {
            settings.upsert_mapping(map);
        }
        crate::gateway::save_gateway_settings(&path, &settings)?;
        Ok(NetGatewaySetOut {
            saved: true,
            gateway_count: settings.gateways.len(),
            mapping_count: settings.mappings.len(),
        })
    }
}
