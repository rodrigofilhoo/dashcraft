//! [`NetError`] and its mapping to [`OpError`].

use pbi_ops::{OpError, OpErrorCode};
use serde_json::json;

/// Consent scope required before a network connector or publish call can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetConsentScope {
    /// Connector id (`web`, `odata`, `sqlServer`, `dataverse`, `analysisServices`, `onelake`, `dataflows`, `publish`).
    pub connector: String,
    /// `host[:port]` of the target endpoint.
    pub endpoint_host: String,
}

/// Errors returned by the opt-in network layer.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum NetError {
    /// Network connectors are disabled (the default).
    #[error(
        "network connectors are disabled (the default); enable them in Options or with `net.settings.set`"
    )]
    Disabled,
    /// Explicit consent is required for this connector + endpoint host.
    #[error(
        "consent required for network connector '{}' on host '{}'",
        .0.connector,
        .0.endpoint_host
    )]
    ConsentRequired(Box<NetConsentScope>),
    /// Settings file could not be resolved or parsed.
    #[error("{0}")]
    SettingsIo(String),
    /// Invalid settings or input.
    #[error("{0}")]
    InvalidInput(String),
    /// OS keychain error.
    #[error("OS keychain: {0}")]
    Keychain(String),
    /// Caller is not allowed to run this command.
    #[error("{0}")]
    Forbidden(String),
    /// Target document or object not found.
    #[error("{0}")]
    NotFound(String),
    /// Transport / HTTP error (already redacted).
    #[error("{0}")]
    Transport(String),
    /// Operation was cancelled.
    #[error("cancelled")]
    Cancelled,
}

impl From<NetError> for OpError {
    fn from(err: NetError) -> Self {
        match err {
            NetError::Disabled => OpError::new(OpErrorCode::InvalidParams, err.to_string())
                .with_data(json!({ "reason": "netDisabled" })),
            NetError::ConsentRequired(ref scope) => {
                OpError::new(OpErrorCode::InvalidParams, err.to_string()).with_data(json!({
                    "reason": "consentRequired",
                    "connector": scope.connector,
                    "endpointHost": scope.endpoint_host,
                }))
            }
            NetError::SettingsIo(msg) | NetError::Keychain(msg) | NetError::Transport(msg) => {
                OpError::new(OpErrorCode::Internal, msg)
            }
            NetError::InvalidInput(msg) | NetError::Forbidden(msg) => {
                OpError::new(OpErrorCode::InvalidParams, msg)
            }
            NetError::NotFound(msg) => OpError::new(OpErrorCode::NotFound, msg),
            NetError::Cancelled => OpError::new(OpErrorCode::Cancelled, "cancelled"),
        }
    }
}
