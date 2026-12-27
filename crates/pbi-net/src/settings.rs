//! Opt-in network settings, consent ledger, and process/task-local [`NetHost`].

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::connectors::{MockNetTransport, NetTransport, UreqTransport};
use crate::error::{NetConsentScope, NetError};
use crate::secrets::{KeychainStore, NetSecretStore};

/// Environment variable overriding the configuration directory.
pub const CONFIG_DIR_ENV: &str = "DASHCRAFT_CONFIG_DIR";

/// Default settings filename inside the DashCraft config directory.
pub const SETTINGS_FILE: &str = "net.json";

/// A recorded user consent for one connector + endpoint host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetConsent {
    /// Connector id (`web`, `odata`, `sqlServer`, `dataverse`, `analysisServices`, `onelake`, `dataflows`, `publish`).
    pub connector: String,
    /// `host[:port]` of the endpoint.
    pub endpoint_host: String,
    /// RFC-3339 timestamp when granted.
    pub granted_at: String,
    /// Caller that granted consent (`app`, `cli`, …).
    pub granted_by: String,
}

/// Persisted settings for the opt-in network layer (`net.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetSettings {
    /// Master switch. Enabled (`true`) by default; can be disabled via `net.settings.set`.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Allow plain `http://` endpoints (not recommended outside local dev).
    #[serde(default)]
    pub allow_http: bool,
    /// HTTP timeout in seconds.
    #[serde(default = "default_timeout_seconds")]
    pub timeout_seconds: u64,
    /// Recorded explicit consents.
    #[serde(default)]
    pub consents: Vec<NetConsent>,
}

fn default_enabled() -> bool {
    true
}

fn default_timeout_seconds() -> u64 {
    30
}

impl Default for NetSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            allow_http: false,
            timeout_seconds: default_timeout_seconds(),
            consents: Vec::new(),
        }
    }
}

impl NetSettings {
    /// Checks whether consent exists for `(connector, endpoint_host)`.
    #[must_use]
    pub fn has_consent(&self, connector: &str, endpoint_host: &str) -> bool {
        self.consents.iter().any(|c| {
            c.connector.eq_ignore_ascii_case(connector)
                && c.endpoint_host.eq_ignore_ascii_case(endpoint_host)
        })
    }

    /// Grants consent for `(connector, endpoint_host)` if not already present.
    pub fn grant_consent(&mut self, connector: &str, endpoint_host: &str, granted_by: &str) {
        if self.has_consent(connector, endpoint_host) {
            return;
        }
        self.consents.push(NetConsent {
            connector: connector.to_owned(),
            endpoint_host: endpoint_host.to_owned(),
            granted_at: Utc::now().to_rfc3339(),
            granted_by: granted_by.to_owned(),
        });
    }

    /// Revokes matching consent(s) and returns the number removed.
    pub fn revoke_consent(&mut self, connector: &str, endpoint_host: Option<&str>) -> usize {
        let before = self.consents.len();
        self.consents.retain(|c| {
            let conn_match = c.connector.eq_ignore_ascii_case(connector);
            let host_match = endpoint_host.is_none_or(|h| c.endpoint_host.eq_ignore_ascii_case(h));
            !(conn_match && host_match)
        });
        before.saturating_sub(self.consents.len())
    }

    /// Verifies that network access is enabled and consented for `(connector, endpoint_host)`.
    pub fn check_access(&self, connector: &str, endpoint_host: &str) -> Result<(), NetError> {
        if !self.enabled {
            return Err(NetError::Disabled);
        }
        if !self.has_consent(connector, endpoint_host) {
            return Err(NetError::ConsentRequired(Box::new(NetConsentScope {
                connector: connector.to_owned(),
                endpoint_host: endpoint_host.to_owned(),
            })));
        }
        Ok(())
    }
}

/// Resolves `$DASHCRAFT_CONFIG_DIR/net.json`, else the platform config directory.
#[must_use]
pub fn default_settings_path() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var(CONFIG_DIR_ENV)
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir).join(SETTINGS_FILE));
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        return Some(
            PathBuf::from(home)
                .join("Library/Application Support/dashcraft")
                .join(SETTINGS_FILE),
        );
    }
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return Some(PathBuf::from(appdata).join("dashcraft").join(SETTINGS_FILE));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.trim().is_empty()
        {
            return Some(PathBuf::from(xdg).join("dashcraft").join(SETTINGS_FILE));
        }
        if let Ok(home) = std::env::var("HOME") {
            return Some(
                PathBuf::from(home)
                    .join(".config/dashcraft")
                    .join(SETTINGS_FILE),
            );
        }
    }
    None
}

/// Loads `NetSettings` from `path`, returning `Default` when the file does not exist.
pub fn load_settings(path: &Path) -> Result<NetSettings, NetError> {
    match std::fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str(&raw)
            .map_err(|e| NetError::SettingsIo(format!("invalid {}: {e}", path.display()))),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(NetSettings::default()),
        Err(err) => Err(NetError::SettingsIo(format!(
            "reading {}: {err}",
            path.display()
        ))),
    }
}

/// Atomically writes `NetSettings` to `path`.
pub fn save_settings(path: &Path, settings: &NetSettings) -> Result<(), NetError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| NetError::SettingsIo(format!("creating {}: {e}", parent.display())))?;
    }
    let body = serde_json::to_string_pretty(settings)
        .map_err(|e| NetError::SettingsIo(format!("serializing settings: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, format!("{body}\n"))
        .map_err(|e| NetError::SettingsIo(format!("writing {}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path)
        .map_err(|e| NetError::SettingsIo(format!("renaming {}: {e}", path.display())))?;
    Ok(())
}

/// Runtime host providing settings path, secret store, and transport.
#[derive(Clone)]
pub struct NetHost {
    settings_path: Option<PathBuf>,
    secrets: Arc<dyn NetSecretStore>,
    transport: Arc<dyn NetTransport>,
    connect_registry: Option<Arc<crate::connect::engine::Registry>>,
}

impl std::fmt::Debug for NetHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetHost")
            .field("settings_path", &self.settings_path)
            .finish_non_exhaustive()
    }
}

static GLOBAL_HOST: OnceLock<NetHost> = OnceLock::new();

tokio::task_local! {
    static TASK_HOST: NetHost;
}

impl NetHost {
    /// Creates a host backed by the OS keychain and `ureq` HTTP transport.
    #[must_use]
    pub fn new(settings_path: PathBuf) -> Self {
        Self {
            settings_path: Some(settings_path),
            secrets: Arc::new(KeychainStore),
            transport: Arc::new(UreqTransport),
            connect_registry: None,
        }
    }

    /// Creates a test host with a custom secret store and mock transport.
    #[must_use]
    pub fn with_adapters(
        settings_path: PathBuf,
        secrets: Arc<dyn NetSecretStore>,
        transport: Arc<dyn NetTransport>,
    ) -> Self {
        Self {
            settings_path: Some(settings_path),
            secrets,
            transport,
            connect_registry: None,
        }
    }

    /// Attaches a custom `openbi-connect` connector registry (e.g. with `ScriptedDriver` / `MockTransport` in tests).
    #[must_use]
    pub fn with_connect_registry(
        mut self,
        registry: Arc<crate::connect::engine::Registry>,
    ) -> Self {
        self.connect_registry = Some(registry);
        self
    }

    /// Creates a mock host using [`MockNetTransport`] for deterministic tests.
    #[must_use]
    pub fn mock(
        settings_path: PathBuf,
        secrets: Arc<dyn NetSecretStore>,
        mock: Arc<MockNetTransport>,
    ) -> Self {
        let http: Arc<dyn crate::connect::http::Transport> =
            Arc::new(NetTransportToConnectBridge {
                transport: mock.clone(),
            });
        let mut r = crate::connect::engine::Registry::default();
        let _ = r.register(Arc::new(
            crate::connect::connectors::sql::SqlServerConnector::new(Arc::new(MockSqlDriverStub)),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::postgres::PostgreSqlConnector::new(Arc::new(
                crate::connect::connectors::postgres::PgWireDriver,
            )),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::mysql::MySqlConnector::new(Arc::new(
                crate::connect::connectors::mysql::MySqlWireDriver,
            )),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::cloud_sql::SnowflakeConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::cloud_sql::DatabricksConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::cloud_sql::BigQueryConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::cloud_sql::DataverseConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::xmla::XmlaConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::http_odata::ODataConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::azure_storage::AzureStorageConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::sharepoint::SharePointConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::gsheets::GoogleSheetsConnector::new(http.clone()),
        ));
        let _ = r.register(Arc::new(
            crate::connect::connectors::rest::RestConnector::new(http),
        ));
        let _ = r.register(Arc::new(crate::connect::connectors::SampleConnector));
        Self::with_adapters(settings_path, secrets, mock).with_connect_registry(Arc::new(r))
    }

    /// Installs this host process-wide (first call wins).
    pub fn install(self) {
        let _ = GLOBAL_HOST.set(self);
    }

    /// Runs `fut` with `self` as the task-local host.
    pub async fn scope<F: Future>(self, fut: F) -> F::Output {
        TASK_HOST.scope(self, fut).await
    }

    /// Returns the active task-local, global, or default host.
    #[must_use]
    pub fn current() -> Self {
        if let Ok(h) = TASK_HOST.try_with(Clone::clone) {
            return h;
        }
        if let Some(h) = GLOBAL_HOST.get() {
            return h.clone();
        }
        Self {
            settings_path: default_settings_path(),
            secrets: Arc::new(KeychainStore),
            transport: Arc::new(UreqTransport),
            connect_registry: None,
        }
    }

    pub fn settings_path(&self) -> Result<&Path, NetError> {
        self.settings_path.as_deref().ok_or_else(|| {
            NetError::SettingsIo(
                "no location for net settings; set DASHCRAFT_CONFIG_DIR".to_owned(),
            )
        })
    }

    pub fn load_settings(&self) -> Result<NetSettings, NetError> {
        load_settings(self.settings_path()?)
    }

    pub fn save_settings(&self, settings: &NetSettings) -> Result<(), NetError> {
        save_settings(self.settings_path()?, settings)
    }

    #[must_use]
    pub fn secrets(&self) -> &dyn NetSecretStore {
        self.secrets.as_ref()
    }

    #[must_use]
    pub fn secrets_arc(&self) -> Arc<dyn NetSecretStore> {
        Arc::clone(&self.secrets)
    }

    #[must_use]
    pub fn transport(&self) -> &dyn NetTransport {
        self.transport.as_ref()
    }

    /// Returns the `openbi-connect` connector registry (custom in tests, or the shared default registry).
    #[must_use]
    pub fn connect_registry(&self) -> Arc<crate::connect::engine::Registry> {
        static DEFAULT_REG: OnceLock<Arc<crate::connect::engine::Registry>> = OnceLock::new();
        if let Some(reg) = &self.connect_registry {
            Arc::clone(reg)
        } else {
            Arc::clone(DEFAULT_REG.get_or_init(|| Arc::new(crate::connect::default_registry())))
        }
    }
}

struct MockSqlDriverStub;

impl crate::connect::connectors::sql::driver::SqlDriver for MockSqlDriverStub {
    fn query(
        &self,
        _cfg: &crate::connect::connectors::sql::conn::SqlConfig,
        _cred: &crate::connect::credentials::Credential,
        _sql: &str,
        _params: &[crate::connect::value::Value],
        _cancel: &crate::connect::sdk::CancellationToken,
        _max_rows: Option<usize>,
    ) -> crate::connect::connectors::sql::driver::DriverResult<crate::connect::value::Table> {
        Err(crate::connect::connectors::sql::retry::SqlFailure {
            number: None,
            error: crate::connect::sdk::ConnectorError::DataSource(
                "mock SQL driver stub: attach a ScriptedDriver for SQL execution tests".into(),
            ),
        })
    }
}

struct NetTransportToConnectBridge {
    transport: Arc<MockNetTransport>,
}

impl crate::connect::http::Transport for NetTransportToConnectBridge {
    fn send(
        &self,
        req: &crate::connect::http::HttpRequest,
    ) -> std::result::Result<crate::connect::http::HttpResponse, crate::connect::http::TransportError>
    {
        let headers = req
            .headers
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let body = req
            .body
            .as_ref()
            .map(|b| String::from_utf8_lossy(b).into_owned());
        let net_req = crate::connectors::NetHttpRequest {
            method: req.method.clone(),
            url: req.url.clone(),
            headers,
            body,
        };
        let resp = self
            .transport
            .send(
                net_req,
                None,
                req.timeout,
                tokio_util::sync::CancellationToken::new(),
            )
            .map_err(|e| crate::connect::http::TransportError::Other(e.to_string()))?;
        let mut resp_headers = std::collections::BTreeMap::new();
        resp_headers.insert("content-type".to_owned(), "application/json".to_owned());
        Ok(crate::connect::http::HttpResponse {
            status: resp.status,
            headers: resp_headers,
            body: resp.body.into_bytes(),
        })
    }
}
