//! Authentication abstraction and secure credential management.
//!
//! Credentials are scoped to a `DataSourceRef` (kind + path) like Power BI's
//! data source settings; lookup falls back to the longest matching path
//! prefix. Secrets are stored in the OS keychain via [`crate::secrets::NetSecretStore`]
//! (service `dashcraft`, zero `unsafe` code) and are never written into
//! connection configuration files.

use crate::connect::sdk::{AuthKind, ConnectorError, DataSourceRef, Result};
use crate::secrets::{NetSecret, NetSecretStore};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Credential {
    Anonymous,
    UsernamePassword {
        username: String,
        password: String,
    },
    Windows,
    Key {
        key: String,
    },
    OAuth {
        access_token: String,
        refresh_token: Option<String>,
        expires_at_unix: Option<i64>,
    },
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print secrets.
        match self {
            Credential::Anonymous => write!(f, "Anonymous"),
            Credential::UsernamePassword { username, .. } => {
                write!(f, "UsernamePassword({username}, ***)")
            }
            Credential::Windows => write!(f, "Windows"),
            Credential::Key { .. } => write!(f, "Key(***)"),
            Credential::OAuth {
                expires_at_unix, ..
            } => write!(f, "OAuth(***, expires {expires_at_unix:?})"),
        }
    }
}

impl Credential {
    pub fn kind(&self) -> AuthKind {
        match self {
            Credential::Anonymous => AuthKind::Anonymous,
            Credential::UsernamePassword { .. } => AuthKind::UsernamePassword,
            Credential::Windows => AuthKind::Windows,
            Credential::Key { .. } => AuthKind::Key,
            Credential::OAuth { .. } => AuthKind::OAuth,
        }
    }

    /// True if an OAuth token expires within `skew_secs`.
    pub fn needs_refresh(&self, now_unix: i64, skew_secs: i64) -> bool {
        matches!(
            self,
            Credential::OAuth {
                expires_at_unix: Some(e),
                ..
            } if *e - skew_secs <= now_unix
        )
    }
}

pub trait CredentialStore: Send + Sync {
    fn get(&self, src: &DataSourceRef) -> Option<Credential>;
    fn put(&self, src: &DataSourceRef, c: Credential) -> Result<()>;
    fn remove(&self, src: &DataSourceRef) -> Result<()>;
    fn list(&self) -> Vec<(DataSourceRef, AuthKind)>;
}

fn best_match<'a, V>(map: &'a BTreeMap<DataSourceRef, V>, src: &DataSourceRef) -> Option<&'a V> {
    if let Some(v) = map.get(src) {
        return Some(v);
    }
    map.iter()
        .filter(|(k, _)| k.kind == src.kind && src.path.starts_with(&k.path))
        .max_by_key(|(k, _)| k.path.len())
        .map(|(_, v)| v)
}

#[derive(Debug, Default)]
pub struct MemoryCredentialStore {
    map: Mutex<BTreeMap<DataSourceRef, Credential>>,
}

impl CredentialStore for MemoryCredentialStore {
    fn get(&self, src: &DataSourceRef) -> Option<Credential> {
        let guard = self.map.lock().unwrap_or_else(PoisonError::into_inner);
        best_match(&guard, src).cloned()
    }

    fn put(&self, src: &DataSourceRef, c: Credential) -> Result<()> {
        let mut guard = self.map.lock().unwrap_or_else(PoisonError::into_inner);
        guard.insert(src.clone(), c);
        Ok(())
    }

    fn remove(&self, src: &DataSourceRef) -> Result<()> {
        let mut guard = self.map.lock().unwrap_or_else(PoisonError::into_inner);
        guard.remove(src);
        Ok(())
    }

    fn list(&self) -> Vec<(DataSourceRef, AuthKind)> {
        let guard = self.map.lock().unwrap_or_else(PoisonError::into_inner);
        guard.iter().map(|(k, v)| (k.clone(), v.kind())).collect()
    }
}

/// Keychain-backed credential store using DashCraft's [`NetSecretStore`] (OS keychain in
/// production, [`crate::secrets::MemorySecretStore`] in tests). Keeps only a non-secret
/// index of `(DataSourceRef, AuthKind)` in memory for `list()` and longest-prefix matching.
pub struct KeychainCredentialStore {
    secrets: Arc<dyn NetSecretStore>,
    index: Mutex<BTreeMap<DataSourceRef, AuthKind>>,
}

impl std::fmt::Debug for KeychainCredentialStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeychainCredentialStore")
            .finish_non_exhaustive()
    }
}

impl KeychainCredentialStore {
    #[must_use]
    pub fn new(secrets: Arc<dyn NetSecretStore>) -> Self {
        Self {
            secrets,
            index: Mutex::new(BTreeMap::new()),
        }
    }

    /// Canonical keychain key for a [`DataSourceRef`].
    #[must_use]
    pub fn secret_key(src: &DataSourceRef) -> String {
        format!("cred:{}:{}", src.kind, src.path)
    }

    fn load_exact(&self, src: &DataSourceRef) -> Option<Credential> {
        let key = Self::secret_key(src);
        let raw = self.secrets.get(&key).ok().flatten()?;
        serde_json::from_str::<Credential>(raw.expose()).ok()
    }
}

impl CredentialStore for KeychainCredentialStore {
    fn get(&self, src: &DataSourceRef) -> Option<Credential> {
        if let Some(exact) = self.load_exact(src) {
            return Some(exact);
        }
        let candidate = {
            let guard = self.index.lock().unwrap_or_else(PoisonError::into_inner);
            guard
                .keys()
                .filter(|k| k.kind == src.kind && src.path.starts_with(&k.path))
                .max_by_key(|k| k.path.len())
                .cloned()
        };
        candidate.and_then(|c| self.load_exact(&c))
    }

    fn put(&self, src: &DataSourceRef, c: Credential) -> Result<()> {
        let json = serde_json::to_string(&c)
            .map_err(|e| ConnectorError::Credential(format!("serializing credential: {e}")))?;
        let secret = NetSecret::new(json).map_err(|e| ConnectorError::Credential(e.to_string()))?;
        self.secrets
            .set(&Self::secret_key(src), &secret)
            .map_err(|e| ConnectorError::Credential(e.to_string()))?;
        let mut guard = self.index.lock().unwrap_or_else(PoisonError::into_inner);
        guard.insert(src.clone(), c.kind());
        Ok(())
    }

    fn remove(&self, src: &DataSourceRef) -> Result<()> {
        let _ = self
            .secrets
            .delete(&Self::secret_key(src))
            .map_err(|e| ConnectorError::Credential(e.to_string()))?;
        let mut guard = self.index.lock().unwrap_or_else(PoisonError::into_inner);
        guard.remove(src);
        Ok(())
    }

    fn list(&self) -> Vec<(DataSourceRef, AuthKind)> {
        let guard = self.index.lock().unwrap_or_else(PoisonError::into_inner);
        guard.iter().map(|(k, v)| (k.clone(), *v)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemorySecretStore;

    #[test]
    fn scope_prefix_lookup() {
        let s = MemoryCredentialStore::default();
        s.put(
            &DataSourceRef::new("Web", "https://api.example.com/"),
            Credential::Key { key: "k".into() },
        )
        .unwrap();
        s.put(
            &DataSourceRef::new("Web", "https://api.example.com/v2/"),
            Credential::Anonymous,
        )
        .unwrap();
        assert_eq!(
            s.get(&DataSourceRef::new(
                "Web",
                "https://api.example.com/v2/items"
            )),
            Some(Credential::Anonymous)
        );
        assert_eq!(
            s.get(&DataSourceRef::new(
                "Web",
                "https://api.example.com/v1/items"
            )),
            Some(Credential::Key { key: "k".into() })
        );
        assert_eq!(
            s.get(&DataSourceRef::new("Sql", "https://api.example.com/")),
            None
        );
    }

    #[test]
    fn debug_never_prints_secrets() {
        let c = Credential::UsernamePassword {
            username: "u".into(),
            password: "hunter2".into(),
        };
        assert!(!format!("{c:?}").contains("hunter2"));
    }

    #[test]
    fn keychain_store_roundtrip_and_prefix_lookup() {
        let backing = Arc::new(MemorySecretStore::new());
        let store = KeychainCredentialStore::new(backing);
        let root = DataSourceRef::new("Web", "https://api.example.com/");
        store
            .put(
                &root,
                Credential::UsernamePassword {
                    username: "sa".into(),
                    password: "P@ss".into(),
                },
            )
            .unwrap();
        let found = store.get(&DataSourceRef::new(
            "Web",
            "https://api.example.com/v1/orders",
        ));
        assert!(matches!(
            found,
            Some(Credential::UsernamePassword { password, .. }) if password == "P@ss"
        ));
        store.remove(&root).unwrap();
        assert!(store.get(&root).is_none());
    }
}
