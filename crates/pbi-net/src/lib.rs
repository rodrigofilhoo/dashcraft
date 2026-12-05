//! Opt-in network & cloud connectors (`Web`, `OData`, `SQL Server`, `Dataverse`,
//! `Analysis Services`, `OneLake catalog`, `Dataflows`) and `Publish`, exposed as
//! `net.*` registry commands. See ADR-0025 and ADR-0026.

pub mod commands;
pub mod connectors;
pub mod error;
pub mod secrets;
pub mod settings;

pub use connectors::{
    ConnectorKind, ConnectorTarget, MockNetTransport, NetHttpRequest, NetHttpResponse,
    NetTransport, OneLakeCategory, OneLakeItem, UreqTransport, build_m_expression,
};
pub use error::{NetConsentScope, NetError};
pub use secrets::{
    KEYRING_SERVICE, KeychainStore, MemorySecretStore, NetSecret, NetSecretStore, Redactor,
    clear_credential, store_credential,
};
pub use settings::{
    NetConsent, NetHost, NetSettings, default_settings_path, load_settings, save_settings,
};

use pbi_ops::Registry;

/// Adds the opt-in `net.*` commands to `registry`.
pub fn register(registry: &mut Registry) {
    registry
        .register::<commands::NetStatus>()
        .register::<commands::NetSettingsSet>()
        .register::<commands::NetConsentGrant>()
        .register::<commands::NetConsentRevoke>()
        .register::<commands::NetCredentialSet>()
        .register::<commands::NetCredentialClear>()
        .register::<commands::NetConnectorPreview>()
        .register::<commands::NetConnectorImport>()
        .register::<commands::NetOneLakeBrowse>()
        .register::<commands::NetPublishPreview>()
        .register::<commands::NetPublishExecute>();
}

/// `Registry::default_catalog()` plus the `net.*` commands.
#[must_use]
pub fn catalog() -> Registry {
    let mut registry = Registry::default_catalog();
    register(&mut registry);
    registry
}

/// Only the `net.*` commands (documentation, tests).
#[must_use]
pub fn net_catalog() -> Registry {
    let mut registry = Registry::new();
    register(&mut registry);
    registry
}
