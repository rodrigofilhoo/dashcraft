//! Connection configuration persistence (no secrets) and PBIDS interop.
//!
//! Power BI persists queries as M inside the PBIX DataMashup part / TMDL
//! partition expressions; credentials live separately in the user's
//! encrypted data source settings, never in the file. This project file keeps
//! the same separation. PBIDS (`.pbids`, documented by Microsoft) is a JSON
//! file that pre-selects a data source: `{"version":"0.1","connections":[{"details":
//! {"protocol":"tds","address":{"server":…,"database":…}},"mode":"Import"}]}`.

use crate::connect::engine::{ConnectionDef, Engine, QueryDef};
use crate::connect::refresh::{Model, Partition};
use crate::connect::sdk::{ConnectorError, DataSourceRef, PrivacyLevel, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PROJECT_VERSION: u32 = 1;
/// Parameter keys that must never be persisted.
pub const SECRET_KEYS: [&str; 6] = ["password", "pwd", "secret", "token", "access_token", "key"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    pub connections: Vec<ConnectionDef>,
    pub queries: Vec<QueryDef>,
    pub privacy: Vec<(DataSourceRef, PrivacyLevel)>,
    pub tables: BTreeMap<String, Vec<Partition>>,
}

pub fn validate_no_secrets(c: &ConnectionDef) -> Result<()> {
    for k in c.params.keys() {
        let lk = k.to_ascii_lowercase();
        if SECRET_KEYS
            .iter()
            .any(|s| lk == *s || lk.ends_with(&format!("_{s}")))
        {
            return Err(ConnectorError::Expression(format!(
                "connection '{}' parameter '{k}' looks like a secret; store it in the credential store instead",
                c.id
            )));
        }
    }
    Ok(())
}

pub fn save_project(engine: &Engine, model: &Model) -> Result<String> {
    let connections = engine
        .connections
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    for c in &connections {
        validate_no_secrets(c)?;
    }
    let mut privacy: Vec<_> = engine
        .privacy
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    privacy.sort();
    let p = ProjectFile {
        version: PROJECT_VERSION,
        connections,
        queries: engine
            .queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone(),
        privacy,
        tables: model
            .tables
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(k, v)| (k.clone(), v.partitions.clone()))
            .collect(),
    };
    serde_json::to_string_pretty(&p).map_err(|e| ConnectorError::DataFormat(e.to_string()))
}

pub fn load_project(engine: &Engine, model: &Model, json: &str) -> Result<()> {
    let p: ProjectFile = serde_json::from_str(json)
        .map_err(|e| ConnectorError::DataFormat(format!("invalid project file: {e}")))?;
    if p.version > PROJECT_VERSION {
        return Err(ConnectorError::DataFormat(format!(
            "project version {} is newer than supported {PROJECT_VERSION}",
            p.version
        )));
    }
    for c in p.connections {
        validate_no_secrets(&c)?;
        engine.add_connection(c)?;
    }
    for q in p.queries {
        engine
            .queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(q);
    }
    engine.dependency_order(None)?;
    for (s, l) in p.privacy {
        engine.set_privacy(s, l);
    }
    let mut tables = model
        .tables
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (name, parts) in p.tables {
        tables.insert(
            name,
            crate::connect::refresh::ModelTable {
                partitions: parts,
                ..Default::default()
            },
        );
    }
    Ok(())
}

/// Read a PBIDS file into connection definitions (supported protocols: tds, googlesheets-equivalent "web").
pub fn connections_from_pbids(json: &str) -> Result<Vec<(ConnectionDef, String)>> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ConnectorError::DataFormat(e.to_string()))?;
    let conns = v
        .get("connections")
        .and_then(|c| c.as_array())
        .ok_or_else(|| ConnectorError::DataFormat("PBIDS: missing connections".into()))?;
    let mut out = vec![];
    for (i, c) in conns.iter().enumerate() {
        let d = &c["details"];
        let mode = c
            .get("mode")
            .and_then(|m| m.as_str())
            .unwrap_or("Import")
            .to_string();
        let protocol = d["protocol"].as_str().unwrap_or("");
        let addr = &d["address"];
        let mut params = BTreeMap::new();
        let kind = match protocol {
            "tds" => {
                params.insert(
                    "server".to_string(),
                    addr["server"].as_str().unwrap_or("").to_string(),
                );
                if let Some(db) = addr["database"].as_str() {
                    params.insert("database".to_string(), db.to_string());
                }
                "SQL"
            }
            "http" => {
                let url = addr["url"].as_str().unwrap_or("");
                params.insert("url".to_string(), url.to_string());
                if url.starts_with(crate::connect::connectors::gsheets::URL_PREFIX) {
                    "GoogleSheets"
                } else {
                    "Web"
                }
            }
            other => {
                return Err(ConnectorError::NotSupported(format!(
                    "PBIDS protocol '{other}'"
                )));
            }
        };
        out.push((
            ConnectionDef {
                id: format!("pbids{i}"),
                kind: kind.into(),
                params,
            },
            mode,
        ));
    }
    Ok(out)
}

pub fn connection_to_pbids(c: &ConnectionDef, mode: &str) -> serde_json::Value {
    let details = match c.kind.as_str() {
        "SQL" => {
            serde_json::json!({"protocol": "tds", "address": {"server": c.params.get("server"), "database": c.params.get("database")}})
        }
        _ => serde_json::json!({"protocol": "http", "address": {"url": c.params.get("url")}}),
    };
    serde_json::json!({"version": "0.1", "connections": [{"details": details, "mode": mode}]})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::connectors::{
        SampleConnector,
        gsheets::GoogleSheetsConnector,
        sql::{ScriptedDriver, SqlServerConnector},
    };
    use crate::connect::credentials::{Credential, MemoryCredentialStore};
    use crate::connect::engine::{QuerySource, Registry};
    use crate::connect::http::UreqConnectTransport;
    use crate::connect::query::QueryPlan;
    use crate::connect::refresh::StorageMode;
    use std::sync::Arc;

    fn engine() -> Engine {
        let mut r = Registry::default();
        r.register(Arc::new(SampleConnector)).unwrap();
        r.register(Arc::new(SqlServerConnector::new(Arc::new(
            ScriptedDriver {
                responses: vec![],
                log: Default::default(),
            },
        ))))
        .unwrap();
        r.register(Arc::new(GoogleSheetsConnector::new(Arc::new(
            UreqConnectTransport,
        ))))
        .unwrap();
        Engine::new(r, Arc::new(MemoryCredentialStore::default()))
    }

    #[test]
    fn roundtrip_without_secrets() {
        let e = engine();
        let m = Model::default();
        let params: crate::connect::sdk::ConnectionParams = [
            ("server".to_string(), "srv".to_string()),
            ("database".to_string(), "Sales".to_string()),
        ]
        .into_iter()
        .collect();
        let src = e
            .add_connection(ConnectionDef {
                id: "sql".into(),
                kind: "SQL".into(),
                params,
            })
            .unwrap();
        e.credentials
            .put(
                &src,
                Credential::UsernamePassword {
                    username: "sa".into(),
                    password: "TopSecret!".into(),
                },
            )
            .unwrap();
        e.set_privacy(src.clone(), PrivacyLevel::Organizational);
        e.upsert_query(QueryDef {
            name: "Orders".into(),
            source: QuerySource::Connection {
                connection: "sql".into(),
                item: vec!["dbo".into(), "Orders".into()],
            },
            plan: QueryPlan::new(),
            load: true,
        })
        .unwrap();
        m.add_table("Orders", "Orders", StorageMode::DirectQuery);
        let json = save_project(&e, &m).unwrap();
        assert!(!json.contains("TopSecret!"));
        let e2 = engine();
        let m2 = Model::default();
        load_project(&e2, &m2, &json).unwrap();
        assert_eq!(e2.query("Orders").unwrap().name, "Orders");
        assert_eq!(
            m2.table("Orders").unwrap().partitions[0].mode,
            StorageMode::DirectQuery
        );
        assert_eq!(
            e2.privacy
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&src),
            Some(&PrivacyLevel::Organizational)
        );
    }

    #[test]
    fn secrets_in_params_are_rejected() {
        let c = ConnectionDef {
            id: "x".into(),
            kind: "Web".into(),
            params: [("password".to_string(), "p".to_string())]
                .into_iter()
                .collect(),
        };
        assert!(validate_no_secrets(&c).is_err());
    }

    #[test]
    fn pbids_roundtrip() {
        let c = ConnectionDef {
            id: "a".into(),
            kind: "SQL".into(),
            params: [
                ("server".to_string(), "srv,1433".to_string()),
                ("database".to_string(), "Db".to_string()),
            ]
            .into_iter()
            .collect(),
        };
        let j = connection_to_pbids(&c, "DirectQuery").to_string();
        let back = connections_from_pbids(&j).unwrap();
        assert_eq!(back[0].0.params, c.params);
        assert_eq!(back[0].1, "DirectQuery");
        let gs = r#"{"version":"0.1","connections":[{"details":{"protocol":"http","address":{"url":"https://docs.google.com/spreadsheets/d/abc"}}}]}"#;
        assert_eq!(
            connections_from_pbids(gs).unwrap()[0].0.kind,
            "GoogleSheets"
        );
    }
}
