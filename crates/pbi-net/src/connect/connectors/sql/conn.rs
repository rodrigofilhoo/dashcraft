//! SQL Server connection configuration.
//!
//! Option names follow the `Sql.Database(server, database, options)` record
//! fields verified as string literals in MashupEngine.dll (EVIDENCE E-SQL-2):
//! `Query`, `CommandTimeout`, `ConnectionTimeout`, `HierarchicalNavigation`,
//! `MultiSubnetFailover`, `CreateNavigationProperties`, `EnableCrossDatabaseFolding`,
//! `ContextInfo`, `MaxDegreeOfParallelism`, `UnsafeTypeConversions`, `OmitSRID`;
//! and ADO.NET connection-string keywords also present there:
//! `Data Source`, `Initial Catalog`, `Integrated Security`, `Encrypt`,
//! `TrustServerCertificate`, `Connect Timeout`, `Application Name`,
//! `ApplicationIntent`, `MultiSubnetFailover`, `Pooling`.

use crate::connect::sdk::{ConnectionParams, ConnectorError, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 1433;
/// The mashup engine leaves ConnectionTimeout null when unset (DbEnvironment
/// `get_ConnectionTimeout` 0x06007cb1), so the SqlClient default applies; that
/// default (15 s) is the documented driver value, not read from the binary.
pub const DEFAULT_CONNECT_TIMEOUT_SECS: u64 = 15;
/// `WrappedDbCommand..ctor` (0x06007de8): `CommandTimeout.GetValueOrDefault(600)`
/// — `DefaultCommandTimeoutInSeconds`, MashupEngine.dll 2.160.776.0.
pub const DEFAULT_COMMAND_TIMEOUT_SECS: u64 = 600;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Endpoint {
    Port(u16),
    Instance(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SqlConfig {
    pub host: String,
    pub endpoint: Endpoint,
    pub database: Option<String>,
    pub encrypt: bool,
    pub trust_server_certificate: bool,
    pub connect_timeout: Duration,
    pub command_timeout: Duration,
    pub application_name: String,
    pub read_only_intent: bool,
    pub multi_subnet_failover: bool,
    pub native_query: Option<String>,
}

/// Parse the "Server" box: `host`, `host,port`, `host\instance`, `tcp:host,port`,
/// `(local)`, `.`, IPv4/IPv6 (`[::1],1433`).
pub fn parse_server(s: &str) -> Result<(String, Endpoint)> {
    let mut s = s.trim();
    if s.is_empty() {
        return Err(ConnectorError::Expression("Server is required".into()));
    }
    if let Some(rest) = s.strip_prefix("tcp:") {
        s = rest;
    }
    let (host, ep) = if let Some((h, p)) = s.rsplit_once(',') {
        let port: u16 = p
            .trim()
            .parse()
            .map_err(|_| ConnectorError::Expression(format!("Invalid port '{p}'")))?;
        (h.trim().to_string(), Endpoint::Port(port))
    } else if let Some((h, i)) = s.split_once('\\') {
        if i.is_empty() {
            return Err(ConnectorError::Expression("Empty instance name".into()));
        }
        (
            h.trim().to_string(),
            Endpoint::Instance(i.trim().to_string()),
        )
    } else {
        (s.to_string(), Endpoint::Port(DEFAULT_PORT))
    };
    let host = match host.as_str() {
        "." | "(local)" | "(localdb)" | "localhost" => "localhost".to_string(),
        h => h.trim_start_matches('[').trim_end_matches(']').to_string(),
    };
    if host.is_empty() {
        return Err(ConnectorError::Expression("Server is required".into()));
    }
    Ok((host, ep))
}

impl SqlConfig {
    pub fn from_params(p: &ConnectionParams) -> Result<SqlConfig> {
        let (host, endpoint) = parse_server(p.get("server").map(|s| s.as_str()).unwrap_or(""))?;
        let secs = |k: &str, d: u64| -> Result<Duration> {
            match p.get(k).filter(|v| !v.trim().is_empty()) {
                Some(v) => {
                    // accept "10", "00:10:00" (duration literal style)
                    let v = v.trim();
                    if let Some((h, rest)) = v.split_once(':') {
                        let (m, s) = rest.split_once(':').unwrap_or((rest, "0"));
                        let t = h
                            .parse::<u64>()
                            .ok()
                            .zip(m.parse::<u64>().ok())
                            .zip(s.parse::<u64>().ok())
                            .map(|((h, m), s)| h * 3600 + m * 60 + s);
                        t.map(Duration::from_secs)
                            .ok_or_else(|| ConnectorError::Expression(format!("Invalid {k}")))
                    } else {
                        v.parse::<u64>()
                            .map(Duration::from_secs)
                            .map_err(|_| ConnectorError::Expression(format!("Invalid {k}")))
                    }
                }
                None => Ok(Duration::from_secs(d)),
            }
        };
        let flag = |k: &str, d: bool| {
            p.get(k)
                .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
                .unwrap_or(d)
        };
        Ok(SqlConfig {
            host,
            endpoint,
            database: p
                .get("database")
                .filter(|d| !d.trim().is_empty())
                .map(|d| d.trim().to_string()),
            encrypt: flag("Encrypt", true),
            trust_server_certificate: flag("TrustServerCertificate", false),
            connect_timeout: secs("ConnectionTimeout", DEFAULT_CONNECT_TIMEOUT_SECS)?,
            command_timeout: secs("CommandTimeout", DEFAULT_COMMAND_TIMEOUT_SECS)?,
            application_name: "openbi-connect".into(),
            read_only_intent: flag("ReadOnlyIntent", false),
            multi_subnet_failover: flag("MultiSubnetFailover", false),
            native_query: p.get("Query").filter(|q| !q.trim().is_empty()).cloned(),
        })
    }

    pub fn server_display(&self) -> String {
        match &self.endpoint {
            Endpoint::Port(DEFAULT_PORT) => self.host.clone(),
            Endpoint::Port(p) => format!("{},{p}", self.host),
            Endpoint::Instance(i) => format!("{}\\{i}", self.host),
        }
    }

    /// ADO.NET-style connection string WITHOUT credentials (for diagnostics and
    /// persistence). Values containing `;` or quotes are quoted per the
    /// connection-string grammar, so a database name cannot inject keywords.
    pub fn connection_string(&self, integrated: bool) -> String {
        fn q(v: &str) -> String {
            if v.contains([';', '\'', '"', '=']) || v.starts_with(' ') || v.ends_with(' ') {
                format!("\"{}\"", v.replace('"', "\"\""))
            } else {
                v.to_string()
            }
        }
        let mut parts = vec![format!("Data Source={}", q(&self.server_display()))];
        if let Some(db) = &self.database {
            parts.push(format!("Initial Catalog={}", q(db)));
        }
        if integrated {
            parts.push("Integrated Security=True".into());
        }
        parts.push(format!(
            "Encrypt={}",
            if self.encrypt { "True" } else { "False" }
        ));
        parts.push(format!(
            "TrustServerCertificate={}",
            if self.trust_server_certificate {
                "True"
            } else {
                "False"
            }
        ));
        parts.push(format!(
            "Connect Timeout={}",
            self.connect_timeout.as_secs()
        ));
        parts.push(format!("Application Name={}", q(&self.application_name)));
        if self.read_only_intent {
            parts.push("ApplicationIntent=ReadOnly".into());
        }
        if self.multi_subnet_failover {
            parts.push("MultiSubnetFailover=True".into());
        }
        parts.join(";")
    }

    /// Credential scope: Power BI keys SQL credentials by "server;database"
    /// (the resource path of `Sql.Database`), or just server for `Sql.Databases`.
    pub fn resource_path(&self) -> String {
        match &self.database {
            Some(db) => format!("{};{}", self.server_display(), db),
            None => self.server_display(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pairs: &[(&str, &str)]) -> ConnectionParams {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn server_forms() {
        assert_eq!(
            parse_server("db.example.com").unwrap(),
            ("db.example.com".into(), Endpoint::Port(1433))
        );
        assert_eq!(
            parse_server("10.0.0.5,14330").unwrap(),
            ("10.0.0.5".into(), Endpoint::Port(14330))
        );
        assert_eq!(
            parse_server("tcp:srv,1500").unwrap(),
            ("srv".into(), Endpoint::Port(1500))
        );
        assert_eq!(
            parse_server("srv\\SQLEXPRESS").unwrap(),
            ("srv".into(), Endpoint::Instance("SQLEXPRESS".into()))
        );
        assert_eq!(parse_server(".").unwrap().0, "localhost");
        assert_eq!(parse_server("[::1],1433").unwrap().0, "::1");
        assert!(parse_server("srv,abc").is_err());
        assert!(parse_server("").is_err());
    }

    #[test]
    fn config_and_connection_string() {
        let c = SqlConfig::from_params(&p(&[
            ("server", "srv,1500"),
            ("database", "Sales;Integrated Security=True"),
            ("CommandTimeout", "00:02:00"),
            ("TrustServerCertificate", "true"),
        ]))
        .unwrap();
        assert_eq!(c.command_timeout, Duration::from_secs(120));
        assert_eq!(c.connect_timeout, Duration::from_secs(15));
        let cs = c.connection_string(false);
        assert!(cs.starts_with("Data Source=srv,1500;Initial Catalog=\"Sales;Integrated Security=True\";Encrypt=True;TrustServerCertificate=True"), "{cs}");
        assert!(!cs.contains("Password"));
        assert_eq!(c.resource_path(), "srv,1500;Sales;Integrated Security=True");
    }
}
