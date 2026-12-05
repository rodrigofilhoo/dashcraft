//! Keychain-only credential storage and secret redaction for `pbi-net`.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use crate::error::NetError;

/// OS keychain service name (shared with DashCraft).
pub const KEYRING_SERVICE: &str = "dashcraft";

/// Account prefix inside the keychain for network connectors.
pub fn account_name(connector_id: &str) -> String {
    format!("net:{connector_id}")
}

/// An opaque secret that never implements `Serialize` and always formats as `[redacted]`.
#[derive(Clone, PartialEq, Eq)]
pub struct NetSecret(String);

impl NetSecret {
    /// Wraps a non-empty secret string.
    pub fn new(raw: impl Into<String>) -> Result<Self, NetError> {
        let s = raw.into();
        if s.trim().is_empty() {
            return Err(NetError::InvalidInput(
                "credential cannot be empty".to_owned(),
            ));
        }
        Ok(Self(s))
    }

    /// Exposes the raw secret only for constructing outbound auth headers.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for NetSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// Abstracts secret storage so tests use [`MemorySecretStore`] and production uses [`KeychainStore`].
pub trait NetSecretStore: Send + Sync {
    fn get(&self, connector_id: &str) -> Result<Option<NetSecret>, NetError>;
    fn set(&self, connector_id: &str, secret: &NetSecret) -> Result<(), NetError>;
    fn delete(&self, connector_id: &str) -> Result<bool, NetError>;
}

/// OS keychain secret store (`keyring` crate).
#[derive(Debug, Default)]
pub struct KeychainStore;

impl NetSecretStore for KeychainStore {
    fn get(&self, connector_id: &str) -> Result<Option<NetSecret>, NetError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &account_name(connector_id))
            .map_err(|e| NetError::Keychain(e.to_string()))?;
        match entry.get_password() {
            Ok(pw) if pw.trim().is_empty() => Ok(None),
            Ok(pw) => Ok(Some(NetSecret(pw))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(NetError::Keychain(e.to_string())),
        }
    }

    fn set(&self, connector_id: &str, secret: &NetSecret) -> Result<(), NetError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &account_name(connector_id))
            .map_err(|e| NetError::Keychain(e.to_string()))?;
        entry
            .set_password(secret.expose())
            .map_err(|e| NetError::Keychain(e.to_string()))
    }

    fn delete(&self, connector_id: &str) -> Result<bool, NetError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &account_name(connector_id))
            .map_err(|e| NetError::Keychain(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(NetError::Keychain(e.to_string())),
        }
    }
}

/// In-memory secret store for tests.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    inner: Mutex<HashMap<String, NetSecret>>,
}

impl MemorySecretStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl NetSecretStore for MemorySecretStore {
    fn get(&self, connector_id: &str) -> Result<Option<NetSecret>, NetError> {
        let guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(guard.get(connector_id).cloned())
    }

    fn set(&self, connector_id: &str, secret: &NetSecret) -> Result<(), NetError> {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        guard.insert(connector_id.to_owned(), secret.clone());
        Ok(())
    }

    fn delete(&self, connector_id: &str) -> Result<bool, NetError> {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(guard.remove(connector_id).is_some())
    }
}

/// Redacts known secrets from error/log strings.
#[derive(Debug)]
pub struct Redactor<'a> {
    secret: Option<&'a NetSecret>,
}

impl<'a> Redactor<'a> {
    #[must_use]
    pub fn new(secret: Option<&'a NetSecret>) -> Self {
        Self { secret }
    }

    #[must_use]
    pub fn redact(&self, text: &str) -> String {
        match self.secret {
            Some(s) if !s.expose().is_empty() => text.replace(s.expose(), "[redacted]"),
            _ => text.to_owned(),
        }
    }
}

/// Stores a credential in the OS keychain for `connector_id`.
pub fn store_credential(connector_id: &str, secret: NetSecret) -> Result<(), NetError> {
    KeychainStore.set(connector_id, &secret)
}

/// Clears a credential from the OS keychain for `connector_id`.
pub fn clear_credential(connector_id: &str) -> Result<bool, NetError> {
    KeychainStore.delete(connector_id)
}
