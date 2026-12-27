//! openbi-connect: an independent data connectivity engine for a BI
//! application, designed from a reverse-engineering study of Power BI
//! Desktop 2.160.1233.0 (see docs/). This is NOT Power BI source code.

pub mod config;
pub mod connectors;
pub mod credentials;
pub mod diagnostics;
pub mod directquery;
pub mod engine;
pub mod http;
pub mod oauth;
pub mod query;
pub mod refresh;
pub mod sdk;
pub mod types;
pub mod value;

use std::sync::Arc;

/// Registry with every built-in connector, using real network transports.
#[must_use]
pub fn default_registry() -> engine::Registry {
    default_registry_with_http(Arc::new(http::UreqConnectTransport))
}

/// Registry with every built-in connector using the supplied HTTP transport (useful for mock tests).
#[must_use]
pub fn default_registry_with_http(http: Arc<dyn http::Transport>) -> engine::Registry {
    let mut r = engine::Registry::default();
    let _ = r.register(Arc::new(connectors::sql::SqlServerConnector::new(
        Arc::new(connectors::sql::driver::TiberiusDriver::default()),
    )));
    let _ = r.register(Arc::new(connectors::postgres::PostgreSqlConnector::new(
        Arc::new(connectors::postgres::PgWireDriver),
    )));
    let _ = r.register(Arc::new(connectors::mysql::MySqlConnector::new(Arc::new(
        connectors::mysql::MySqlWireDriver,
    ))));
    let _ = r.register(Arc::new(connectors::cloud_sql::SnowflakeConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(connectors::cloud_sql::DatabricksConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(connectors::cloud_sql::BigQueryConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(connectors::cloud_sql::DataverseConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(connectors::xmla::XmlaConnector::new(http.clone())));
    let _ = r.register(Arc::new(connectors::http_odata::ODataConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(
        connectors::azure_storage::AzureStorageConnector::new(http.clone()),
    ));
    let _ = r.register(Arc::new(connectors::sharepoint::SharePointConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(connectors::gsheets::GoogleSheetsConnector::new(
        http.clone(),
    )));
    let _ = r.register(Arc::new(connectors::rest::RestConnector::new(http)));
    let _ = r.register(Arc::new(connectors::SampleConnector));
    r
}
