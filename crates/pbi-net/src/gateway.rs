//! On-Premises Data Gateway and Fabric VNet Gateway configuration & source routing
//! (opt-in only; secrets stay in the OS keychain).

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::NetError;
use crate::settings::default_settings_path;

/// Gateway deployment kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum GatewayKind {
    OnPremises,
    FabricVnet,
}

/// Maps a connector kind + endpoint prefix to a configured gateway.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewaySourceMapping {
    pub connector_kind: String,
    pub endpoint_prefix: String,
    pub gateway_id: String,
}

/// One registered gateway configuration (no credentials stored here).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GatewayConfig {
    pub id: String,
    pub name: String,
    pub kind: GatewayKind,
    pub relay_url: String,
    pub enabled: bool,
}

/// Persisted gateway configurations and source-to-gateway mappings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct GatewaySettings {
    pub gateways: Vec<GatewayConfig>,
    pub mappings: Vec<GatewaySourceMapping>,
}

impl GatewaySettings {
    /// Finds an enabled gateway matching `(connector_kind, endpoint)` by longest prefix.
    #[must_use]
    pub fn resolve(&self, connector_kind: &str, endpoint: &str) -> Option<&GatewayConfig> {
        let best_mapping = self
            .mappings
            .iter()
            .filter(|m| {
                m.connector_kind.eq_ignore_ascii_case(connector_kind)
                    && endpoint.starts_with(&m.endpoint_prefix)
            })
            .max_by_key(|m| m.endpoint_prefix.len())?;
        self.gateways
            .iter()
            .find(|g| g.enabled && g.id == best_mapping.gateway_id)
    }

    pub fn upsert_gateway(&mut self, cfg: GatewayConfig) {
        if let Some(existing) = self.gateways.iter_mut().find(|g| g.id == cfg.id) {
            *existing = cfg;
        } else {
            self.gateways.push(cfg);
        }
    }

    pub fn upsert_mapping(&mut self, mapping: GatewaySourceMapping) {
        if let Some(existing) = self.mappings.iter_mut().find(|m| {
            m.connector_kind
                .eq_ignore_ascii_case(&mapping.connector_kind)
                && m.endpoint_prefix == mapping.endpoint_prefix
        }) {
            *existing = mapping;
        } else {
            self.mappings.push(mapping);
        }
    }
}

/// Default path for `gateways.json` next to `net.json`.
#[must_use]
pub fn default_gateways_path() -> PathBuf {
    default_settings_path()
        .and_then(|p| p.parent().map(|d| d.join("gateways.json")))
        .unwrap_or_else(|| PathBuf::from("gateways.json"))
}

pub fn load_gateway_settings(path: &Path) -> Result<GatewaySettings, NetError> {
    if !path.exists() {
        return Ok(GatewaySettings::default());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| NetError::InvalidInput(e.to_string()))?;
    serde_json::from_str(&raw)
        .map_err(|e| NetError::InvalidInput(format!("invalid gateways.json: {e}")))
}

pub fn save_gateway_settings(path: &Path, settings: &GatewaySettings) -> Result<(), NetError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| NetError::InvalidInput(e.to_string()))?;
    }
    let body = serde_json::to_string_pretty(settings)
        .map_err(|e| NetError::InvalidInput(e.to_string()))?;
    std::fs::write(path, body).map_err(|e| NetError::InvalidInput(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_longest_matching_gateway_prefix() {
        let mut gs = GatewaySettings::default();
        gs.upsert_gateway(GatewayConfig {
            id: "gw-corp".into(),
            name: "Corp On-Prem Gateway".into(),
            kind: GatewayKind::OnPremises,
            relay_url: "https://gateway.corp.local/relay".into(),
            enabled: true,
        });
        gs.upsert_gateway(GatewayConfig {
            id: "gw-vnet".into(),
            name: "Prod VNet Gateway".into(),
            kind: GatewayKind::FabricVnet,
            relay_url: "https://vnet.fabric.microsoft.com/relay".into(),
            enabled: true,
        });
        gs.upsert_mapping(GatewaySourceMapping {
            connector_kind: "sqlServer".into(),
            endpoint_prefix: "sql.corp".into(),
            gateway_id: "gw-corp".into(),
        });
        gs.upsert_mapping(GatewaySourceMapping {
            connector_kind: "sqlServer".into(),
            endpoint_prefix: "sql.corp.prod".into(),
            gateway_id: "gw-vnet".into(),
        });

        let matched = gs.resolve("sqlServer", "sql.corp.prod.internal,1433");
        assert_eq!(matched.map(|g| g.id.as_str()), Some("gw-vnet"));
    }
}
