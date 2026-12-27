//! PostgreSQL connector (`PostgreSQL.Database`) with v3 wire protocol driver,
//! scripted test driver, and `SqlDialect::Postgres` query folding.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::connect::credentials::Credential;
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

use super::sql::dialects::{SqlDialect, compile_for_dialect};

pub const KIND_POSTGRES: &str = "PostgreSQL";

/// Driver abstraction for PostgreSQL (mirrors `SqlDriver` for SQL Server).
pub trait PgDriver: Send + Sync + std::fmt::Debug {
    fn query(
        &self,
        server: &str,
        database: &str,
        cred: Option<&Credential>,
        sql: &str,
        params: &[Value],
        cancel: &CancellationToken,
    ) -> Result<Table>;
}

/// Real PostgreSQL v3 wire protocol driver over TCP.
#[derive(Debug, Default)]
pub struct PgWireDriver;

fn parse_pg_server(server: &str) -> (&str, u16) {
    let s = server.trim();
    if let Some((host, port)) = s.rsplit_once(':')
        && let Ok(p) = port.parse::<u16>()
    {
        return (host, p);
    }
    (s, 5432)
}

fn pg_escape_literal(v: &Value) -> String {
    match v {
        Value::Null => "null".to_owned(),
        Value::Logical(b) => if *b { "true" } else { "false" }.to_owned(),
        Value::Int64(i) => i.to_string(),
        Value::Number(n) if n.is_finite() => n.to_string(),
        Value::Decimal(d) => d.clone(),
        Value::Text(s) => format!("'{}'", s.replace('\'', "''")),
        Value::Date(d) => format!("date '{}'", d.format("%Y-%m-%d")),
        Value::DateTime(dt) => format!("timestamp '{}'", dt.format("%Y-%m-%d %H:%M:%S")),
        _ => format!("'{}'", v.to_string().replace('\'', "''")),
    }
}

fn bind_pg_simple_params(sql: &str, params: &[Value]) -> String {
    let mut out = sql.to_owned();
    // Replace from highest index to lowest so $10 is replaced before $1.
    for (idx, val) in params.iter().enumerate().rev() {
        let ph = format!("${}", idx + 1);
        out = out.replace(&ph, &pg_escape_literal(val));
    }
    out
}

impl PgDriver for PgWireDriver {
    fn query(
        &self,
        server: &str,
        database: &str,
        cred: Option<&Credential>,
        sql: &str,
        params: &[Value],
        cancel: &CancellationToken,
    ) -> Result<Table> {
        cancel.check()?;
        let (host, port) = parse_pg_server(server);
        let addr = format!("{host}:{port}");
        let (user, password) = match cred {
            Some(Credential::UsernamePassword { username, password }) => {
                (username.as_str(), password.as_str())
            }
            _ => ("postgres", ""),
        };
        let bound_sql = bind_pg_simple_params(sql, params);

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| ConnectorError::DataSource(format!("tokio runtime error: {e}")))?;

        rt.block_on(async move {
            let mut stream = TcpStream::connect(&addr).await.map_err(|e| {
                ConnectorError::DataSource(format!("PostgreSQL connect {addr}: {e}"))
            })?;

            // StartupMessage (protocol 3.0 = 196608)
            let mut body = Vec::new();
            body.extend_from_slice(&196_608u32.to_be_bytes());
            body.extend_from_slice(b"user\0");
            body.extend_from_slice(user.as_bytes());
            body.push(0);
            if !database.is_empty() {
                body.extend_from_slice(b"database\0");
                body.extend_from_slice(database.as_bytes());
                body.push(0);
            }
            body.push(0);
            let len = u32::try_from(body.len() + 4)
                .map_err(|_| ConnectorError::DataSource("startup message too large".into()))?;
            let mut packet = len.to_be_bytes().to_vec();
            packet.extend_from_slice(&body);
            stream
                .write_all(&packet)
                .await
                .map_err(|e| ConnectorError::DataSource(format!("PostgreSQL write: {e}")))?;

            // Auth handshake loop
            loop {
                let (tag, payload) = read_pg_message(&mut stream).await?;
                match tag {
                    b'R' => {
                        if payload.len() < 4 {
                            return Err(ConnectorError::DataFormat("short PG auth message".into()));
                        }
                        let code =
                            i32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                        match code {
                            0 => {} // AuthenticationOk
                            3 => {
                                // CleartextPassword
                                let mut pwd = Vec::with_capacity(password.len() + 5);
                                let plen = u32::try_from(password.len() + 5).unwrap_or(u32::MAX);
                                pwd.push(b'p');
                                pwd.extend_from_slice(&plen.to_be_bytes());
                                pwd.extend_from_slice(password.as_bytes());
                                pwd.push(0);
                                stream.write_all(&pwd).await.map_err(|e| {
                                    ConnectorError::DataSource(format!("PG password write: {e}"))
                                })?;
                            }
                            other => {
                                return Err(ConnectorError::Credential(format!(
                                    "unsupported PostgreSQL auth code {other}"
                                )));
                            }
                        }
                    }
                    b'Z' => break, // ReadyForQuery
                    b'E' => return Err(ConnectorError::DataSource(parse_pg_error(&payload))),
                    _ => {}
                }
            }

            // Send Simple Query ('Q')
            let qbytes = bound_sql.as_bytes();
            let qlen = u32::try_from(qbytes.len() + 5)
                .map_err(|_| ConnectorError::Expression("SQL query too large".into()))?;
            let mut qmsg = Vec::with_capacity(qbytes.len() + 6);
            qmsg.push(b'Q');
            qmsg.extend_from_slice(&qlen.to_be_bytes());
            qmsg.extend_from_slice(qbytes);
            qmsg.push(0);
            stream
                .write_all(&qmsg)
                .await
                .map_err(|e| ConnectorError::DataSource(format!("PG query write: {e}")))?;

            let mut cols: Vec<Column> = Vec::new();
            let mut rows: Vec<Vec<Value>> = Vec::new();
            loop {
                let (tag, payload) = read_pg_message(&mut stream).await?;
                match tag {
                    b'T' => {
                        cols = parse_row_description(&payload);
                    }
                    b'D' => {
                        rows.push(parse_data_row(&payload, cols.len()));
                    }
                    b'E' => return Err(ConnectorError::DataSource(parse_pg_error(&payload))),
                    b'Z' => break,
                    _ => {}
                }
            }
            Ok(Table::new(Schema::new(cols), rows))
        })
    }
}

async fn read_pg_message(stream: &mut TcpStream) -> Result<(u8, Vec<u8>)> {
    let mut header = [0u8; 5];
    stream
        .read_exact(&mut header)
        .await
        .map_err(|e| ConnectorError::DataSource(format!("PostgreSQL read: {e}")))?;
    let tag = header[0];
    let len = i32::from_be_bytes([header[1], header[2], header[3], header[4]]);
    if !(4..=32 * 1024 * 1024).contains(&len) {
        return Err(ConnectorError::DataFormat(format!(
            "invalid PostgreSQL message length {len}"
        )));
    }
    let body_len = usize::try_from(len - 4).unwrap_or(0);
    let mut body = vec![0u8; body_len];
    stream
        .read_exact(&mut body)
        .await
        .map_err(|e| ConnectorError::DataSource(format!("PostgreSQL body read: {e}")))?;
    Ok((tag, body))
}

fn parse_pg_error(payload: &[u8]) -> String {
    let mut msg = String::new();
    let mut i = 0usize;
    while i < payload.len() {
        let code = payload[i];
        i += 1;
        if code == 0 {
            break;
        }
        let end = payload[i..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| i + p)
            .unwrap_or(payload.len());
        if code == b'M' {
            msg = String::from_utf8_lossy(&payload[i..end]).into_owned();
        }
        i = (end + 1).min(payload.len());
    }
    if msg.is_empty() {
        "PostgreSQL error".to_owned()
    } else {
        msg
    }
}

fn parse_row_description(payload: &[u8]) -> Vec<Column> {
    if payload.len() < 2 {
        return Vec::new();
    }
    let count = i16::from_be_bytes([payload[0], payload[1]]) as usize;
    let mut cols = Vec::with_capacity(count.min(4096));
    let mut i = 2usize;
    for _ in 0..count {
        if i >= payload.len() {
            break;
        }
        let end = payload[i..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| i + p)
            .unwrap_or(payload.len());
        let name = String::from_utf8_lossy(&payload[i..end]).into_owned();
        i = (end + 1 + 18).min(payload.len());
        cols.push(Column::new(name, DataType::Text));
    }
    cols
}

fn parse_data_row(payload: &[u8], expected_cols: usize) -> Vec<Value> {
    if payload.len() < 2 {
        return Vec::new();
    }
    let count = i16::from_be_bytes([payload[0], payload[1]]) as usize;
    let mut row = Vec::with_capacity(count.max(expected_cols));
    let mut i = 2usize;
    for _ in 0..count {
        if i + 4 > payload.len() {
            break;
        }
        let flen = i32::from_be_bytes([payload[i], payload[i + 1], payload[i + 2], payload[i + 3]]);
        i += 4;
        if flen < 0 {
            row.push(Value::Null);
        } else {
            let n = usize::try_from(flen).unwrap_or(0);
            let end = (i + n).min(payload.len());
            let s = String::from_utf8_lossy(&payload[i..end]).into_owned();
            row.push(Value::text(s));
            i = end;
        }
    }
    row
}

/// Scripted in-memory driver for offline PostgreSQL tests.
#[derive(Debug, Default)]
pub struct ScriptedPgDriver {
    responses: Mutex<BTreeMap<String, Table>>,
    pub recorded_queries: Mutex<Vec<String>>,
}

impl ScriptedPgDriver {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn when(&self, sql_substring: impl Into<String>, table: Table) {
        if let Ok(mut guard) = self.responses.lock() {
            guard.insert(sql_substring.into(), table);
        }
    }
}

impl PgDriver for ScriptedPgDriver {
    fn query(
        &self,
        _server: &str,
        _database: &str,
        _cred: Option<&Credential>,
        sql: &str,
        _params: &[Value],
        cancel: &CancellationToken,
    ) -> Result<Table> {
        cancel.check()?;
        if let Ok(mut log) = self.recorded_queries.lock() {
            log.push(sql.to_owned());
        }
        let guard = self
            .responses
            .lock()
            .map_err(|_| ConnectorError::DataSource("scripted driver lock poisoned".into()))?;
        for (needle, tbl) in guard.iter() {
            if sql.contains(needle) {
                return Ok(tbl.clone());
            }
        }
        Err(ConnectorError::DataSource(format!(
            "ScriptedPgDriver: no response for SQL: {sql}"
        )))
    }
}

/// PostgreSQL connector (`PostgreSQL.Database`).
#[derive(Debug)]
pub struct PostgreSqlConnector {
    driver: Arc<dyn PgDriver>,
}

impl PostgreSqlConnector {
    #[must_use]
    pub fn new(driver: Arc<dyn PgDriver>) -> Self {
        Self { driver }
    }
}

impl Connector for PostgreSqlConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_POSTGRES.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "PostgreSQL".into(),
                category: "Database".into(),
                description: "PostgreSQL database via wire protocol with query folding".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::UsernamePassword],
            capabilities: Capabilities {
                folding: true,
                direct_query: true,
                native_query: true,
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![
                ParamSpec {
                    key: "server".into(),
                    caption: "Server".into(),
                    required: true,
                    advanced: false,
                    sample: "localhost:5432".into(),
                },
                ParamSpec {
                    key: "database".into(),
                    caption: "Database".into(),
                    required: true,
                    advanced: false,
                    sample: "postgres".into(),
                },
            ],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("PostgreSQL requires 'server'".into()))?;
        let db = params.get("database").map(|s| s.trim()).unwrap_or("");
        Ok(DataSourceRef::new(KIND_POSTGRES, &format!("{srv}/{db}")))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(String::as_str)
            .unwrap_or("");
        let db = params.get("database").map(String::as_str).unwrap_or("");
        let _ = self.driver.query(
            srv,
            db,
            ctx.credential.as_ref(),
            "select 1",
            &[],
            &ctx.cancel,
        )?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(String::as_str)
            .unwrap_or("");
        let db = params.get("database").map(String::as_str).unwrap_or("");
        let tbl = self.driver.query(
            srv,
            db,
            ctx.credential.as_ref(),
            "select table_schema, table_name from information_schema.tables where table_schema not in ('pg_catalog','information_schema') order by 1, 2",
            &[],
            &ctx.cancel,
        )?;
        let children = tbl
            .rows
            .into_iter()
            .filter_map(|r| {
                let s = r.first()?.as_str()?.to_owned();
                let t = r.get(1)?.as_str()?.to_owned();
                Some(NavNode::leaf(
                    &format!("{s}.{t}"),
                    vec![s, t],
                    ItemKind::Table,
                ))
            })
            .collect();
        Ok(NavNode::folder(
            if db.is_empty() { "PostgreSQL" } else { db },
            vec![],
            ItemKind::Database,
            children,
        ))
    }

    fn schema(
        &self,
        params: &ConnectionParams,
        item: &[String],
        ctx: &Context<'_>,
    ) -> Result<Schema> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(String::as_str)
            .unwrap_or("");
        let db = params.get("database").map(String::as_str).unwrap_or("");
        let (schema, table) = match item {
            [s, t] => (s.as_str(), t.as_str()),
            [t] => ("public", t.as_str()),
            _ => return Ok(Schema::new(vec![])),
        };
        let tbl = self.driver.query(
            srv,
            db,
            ctx.credential.as_ref(),
            "select column_name from information_schema.columns where table_schema = $1 and table_name = $2 order by ordinal_position",
            &[Value::text(schema), Value::text(table)],
            &ctx.cancel,
        )?;
        let cols = tbl
            .rows
            .into_iter()
            .filter_map(|r| r.first()?.as_str().map(|n| Column::new(n, DataType::Text)))
            .collect();
        Ok(Schema::new(cols))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(String::as_str)
            .unwrap_or("");
        let db = params.get("database").map(String::as_str).unwrap_or("");
        if let Some(native) = params.get("query").filter(|q| !q.trim().is_empty()) {
            let table =
                self.driver
                    .query(srv, db, ctx.credential.as_ref(), native, &[], &ctx.cancel)?;
            return Ok(ExecOutcome {
                table,
                folded_steps: 0,
                native_query: Some(native.clone()),
                requests: 1,
                bytes: 0,
            });
        }
        let (schema, table) = match req.item.as_slice() {
            [s, t] => (Some(s.as_str()), t.as_str()),
            [t] => (None, t.as_str()),
            _ => {
                return Err(ConnectorError::Expression(
                    "PostgreSQL execute requires [schema, table] or [table]".into(),
                ));
            }
        };
        let sch = self.schema(params, &req.item, ctx)?;
        let base_cols: Vec<String> = sch.columns.iter().map(|c| c.name.clone()).collect();
        let folded = if base_cols.is_empty() || req.plan.steps.is_empty() {
            let tbl_ref = SqlDialect::Postgres.quote_table(schema, table);
            super::sql::folding::FoldedQuery {
                sql: format!("select * from {tbl_ref}"),
                params: Vec::new(),
                columns: base_cols,
                folded_steps: 0,
            }
        } else {
            compile_for_dialect(SqlDialect::Postgres, schema, table, &base_cols, &req.plan)
        };
        let tbl = self.driver.query(
            srv,
            db,
            ctx.credential.as_ref(),
            &folded.sql,
            &folded.params,
            &ctx.cancel,
        )?;
        Ok(ExecOutcome {
            table: tbl,
            folded_steps: folded.folded_steps,
            native_query: Some(folded.sql),
            requests: 1,
            bytes: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::query::{QueryPlan, Step};

    #[test]
    fn postgres_folds_with_scripted_driver() {
        let drv = Arc::new(ScriptedPgDriver::new());
        drv.when(
            "information_schema.columns",
            Table::new(
                Schema::new(vec![Column::new("column_name", DataType::Text)]),
                vec![vec![Value::text("id")], vec![Value::text("name")]],
            ),
        );
        drv.when(
            "limit 5",
            Table::new(
                Schema::new(vec![Column::new("id", DataType::Text)]),
                vec![vec![Value::text("1")]],
            ),
        );
        let conn = PostgreSqlConnector::new(drv.clone());
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: None,
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let params: ConnectionParams = [
            ("server".into(), "localhost:5432".into()),
            ("database".into(), "app".into()),
        ]
        .into_iter()
        .collect();
        let out = conn
            .execute(
                &params,
                &ExecRequest {
                    item: vec!["public".into(), "users".into()],
                    plan: QueryPlan {
                        steps: vec![Step::SelectColumns(vec!["id".into()]), Step::Take(5)],
                    },
                    row_limit: None,
                },
                &ctx,
            )
            .expect("pg execute");
        assert_eq!(out.table.rows.len(), 1);
        assert_eq!(out.folded_steps, 2);
        let recorded = drv.recorded_queries.lock().expect("lock");
        assert!(
            recorded
                .iter()
                .any(|q| q.contains(r#"from "public"."users""#) && q.contains("limit 5"))
        );
    }
}
