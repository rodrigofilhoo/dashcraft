//! MySQL / MariaDB connector (`MySQL.Database`) with wire protocol driver,
//! scripted test driver, and `SqlDialect::MySql` query folding.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::connect::credentials::Credential;
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

use super::sql::dialects::{SqlDialect, compile_for_dialect};

pub const KIND_MYSQL: &str = "MySQL";

/// Driver abstraction for MySQL / MariaDB.
pub trait MySqlDriver: Send + Sync + std::fmt::Debug {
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

/// Pure-Rust MySQL wire protocol driver over TCP.
#[derive(Debug, Default)]
pub struct MySqlWireDriver;

fn parse_mysql_server(server: &str) -> (&str, u16) {
    let s = server.trim();
    if let Some((host, port)) = s.rsplit_once(':')
        && let Ok(p) = port.parse::<u16>()
    {
        return (host, p);
    }
    (s, 3306)
}

fn mysql_escape_literal(v: &Value) -> String {
    match v {
        Value::Null => "null".to_owned(),
        Value::Logical(b) => if *b { "1" } else { "0" }.to_owned(),
        Value::Int64(i) => i.to_string(),
        Value::Number(n) if n.is_finite() => n.to_string(),
        Value::Decimal(d) => d.clone(),
        Value::Text(s) => format!("'{}'", s.replace('\\', "\\\\").replace('\'', "''")),
        Value::Date(d) => format!("date '{}'", d.format("%Y-%m-%d")),
        Value::DateTime(dt) => format!("datetime '{}'", dt.format("%Y-%m-%d %H:%M:%S")),
        _ => format!("'{}'", v.to_string().replace('\'', "''")),
    }
}

fn bind_mysql_params(sql: &str, params: &[Value]) -> String {
    let mut out = String::with_capacity(sql.len() + params.len() * 8);
    let mut idx = 0usize;
    for ch in sql.chars() {
        if ch == '?' && idx < params.len() {
            out.push_str(&mysql_escape_literal(&params[idx]));
            idx += 1;
        } else {
            out.push(ch);
        }
    }
    out
}

async fn read_mysql_packet(stream: &mut TcpStream) -> Result<(u8, Vec<u8>)> {
    let mut hdr = [0u8; 4];
    stream
        .read_exact(&mut hdr)
        .await
        .map_err(|e| ConnectorError::DataSource(format!("MySQL read header: {e}")))?;
    let len = usize::from(hdr[0]) | (usize::from(hdr[1]) << 8) | (usize::from(hdr[2]) << 16);
    let seq = hdr[3];
    if len > 16 * 1024 * 1024 {
        return Err(ConnectorError::DataFormat("MySQL packet too large".into()));
    }
    let mut payload = vec![0u8; len];
    stream
        .read_exact(&mut payload)
        .await
        .map_err(|e| ConnectorError::DataSource(format!("MySQL read body: {e}")))?;
    Ok((seq, payload))
}

async fn write_mysql_packet(stream: &mut TcpStream, seq: u8, payload: &[u8]) -> Result<()> {
    let len = payload.len();
    let mut pkt = Vec::with_capacity(4 + len);
    pkt.push((len & 0xff) as u8);
    pkt.push(((len >> 8) & 0xff) as u8);
    pkt.push(((len >> 16) & 0xff) as u8);
    pkt.push(seq);
    pkt.extend_from_slice(payload);
    stream
        .write_all(&pkt)
        .await
        .map_err(|e| ConnectorError::DataSource(format!("MySQL write: {e}")))
}

fn read_lenenc_int(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let b = *buf.get(*pos)?;
    *pos += 1;
    match b {
        0..=0xfa => Some(u64::from(b)),
        0xfb => None, // NULL
        0xfc => {
            let v = u16::from_le_bytes([*buf.get(*pos)?, *buf.get(*pos + 1)?]);
            *pos += 2;
            Some(u64::from(v))
        }
        0xfd => {
            let v =
                u32::from_le_bytes([*buf.get(*pos)?, *buf.get(*pos + 1)?, *buf.get(*pos + 2)?, 0]);
            *pos += 3;
            Some(u64::from(v))
        }
        0xfe => {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(buf.get(*pos..*pos + 8)?);
            *pos += 8;
            Some(u64::from_le_bytes(arr))
        }
        0xff => None,
    }
}

fn read_lenenc_str(buf: &[u8], pos: &mut usize) -> Option<String> {
    let len = read_lenenc_int(buf, pos)? as usize;
    let slice = buf.get(*pos..(*pos + len).min(buf.len()))?;
    *pos += slice.len();
    Some(String::from_utf8_lossy(slice).into_owned())
}

impl MySqlDriver for MySqlWireDriver {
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
        let (host, port) = parse_mysql_server(server);
        let addr = format!("{host}:{port}");
        let (user, password) = match cred {
            Some(Credential::UsernamePassword { username, password }) => {
                (username.as_str(), password.as_str())
            }
            _ => ("root", ""),
        };
        let bound_sql = bind_mysql_params(sql, params);

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| ConnectorError::DataSource(format!("tokio runtime error: {e}")))?;

        rt.block_on(async move {
            let mut stream = TcpStream::connect(&addr)
                .await
                .map_err(|e| ConnectorError::DataSource(format!("MySQL connect {addr}: {e}")))?;

            // Read initial HandshakeV10
            let (_seq, hs) = read_mysql_packet(&mut stream).await?;
            if hs.first() == Some(&0xff) {
                return Err(ConnectorError::DataSource("MySQL handshake error".into()));
            }

            // Build HandshakeResponse41 (CLIENT_PROTOCOL_41 | CLIENT_SECURE_CONNECTION | CLIENT_CONNECT_WITH_DB)
            let caps: u32 =
                0x0000_0200 | 0x0000_8000 | if database.is_empty() { 0 } else { 0x0000_0008 };
            let mut resp = Vec::new();
            resp.extend_from_slice(&caps.to_le_bytes());
            resp.extend_from_slice(&(16 * 1024 * 1024u32).to_le_bytes());
            resp.push(45); // utf8mb4
            resp.extend_from_slice(&[0u8; 23]);
            resp.extend_from_slice(user.as_bytes());
            resp.push(0);
            if password.is_empty() {
                resp.push(0);
            } else {
                let pbytes = password.as_bytes();
                resp.push(u8::try_from(pbytes.len()).unwrap_or(255));
                resp.extend_from_slice(&pbytes[..pbytes.len().min(255)]);
            }
            if !database.is_empty() {
                resp.extend_from_slice(database.as_bytes());
                resp.push(0);
            }
            write_mysql_packet(&mut stream, 1, &resp).await?;

            let (_seq2, auth_resp) = read_mysql_packet(&mut stream).await?;
            if auth_resp.first() == Some(&0xff) {
                let msg = auth_resp
                    .get(9..)
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_else(|| "MySQL authentication failed".to_owned());
                return Err(ConnectorError::Credential(msg));
            }

            // Send COM_QUERY (0x03)
            let mut q = Vec::with_capacity(1 + bound_sql.len());
            q.push(0x03);
            q.extend_from_slice(bound_sql.as_bytes());
            write_mysql_packet(&mut stream, 0, &q).await?;

            let (_seq3, first) = read_mysql_packet(&mut stream).await?;
            match first.first().copied() {
                Some(0x00) => return Ok(Table::new(Schema::new(vec![]), vec![])),
                Some(0xff) => {
                    let msg = first
                        .get(9..)
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                        .unwrap_or_else(|| "MySQL query error".to_owned());
                    return Err(ConnectorError::DataSource(msg));
                }
                _ => {}
            }

            let mut p = 0usize;
            let col_count = read_lenenc_int(&first, &mut p).unwrap_or(0) as usize;
            let mut cols = Vec::with_capacity(col_count.min(4096));
            for _ in 0..col_count {
                let (_s, col_pkt) = read_mysql_packet(&mut stream).await?;
                let mut cp = 0usize;
                let _catalog = read_lenenc_str(&col_pkt, &mut cp);
                let _schema = read_lenenc_str(&col_pkt, &mut cp);
                let _table = read_lenenc_str(&col_pkt, &mut cp);
                let _org_table = read_lenenc_str(&col_pkt, &mut cp);
                let name = read_lenenc_str(&col_pkt, &mut cp).unwrap_or_default();
                cols.push(Column::new(name, DataType::Text));
            }
            // EOF after column definitions
            let (_s, _eof) = read_mysql_packet(&mut stream).await?;

            let mut rows = Vec::new();
            loop {
                let (_s, row_pkt) = read_mysql_packet(&mut stream).await?;
                if row_pkt.first() == Some(&0xfe) && row_pkt.len() < 9 {
                    break;
                }
                if row_pkt.first() == Some(&0xff) {
                    return Err(ConnectorError::DataSource("MySQL row stream error".into()));
                }
                let mut rp = 0usize;
                let mut row = Vec::with_capacity(cols.len());
                for _ in 0..cols.len() {
                    if row_pkt.get(rp) == Some(&0xfb) {
                        rp += 1;
                        row.push(Value::Null);
                    } else if let Some(s) = read_lenenc_str(&row_pkt, &mut rp) {
                        row.push(Value::text(s));
                    } else {
                        row.push(Value::Null);
                    }
                }
                rows.push(row);
            }

            Ok(Table::new(Schema::new(cols), rows))
        })
    }
}

/// Scripted in-memory driver for offline MySQL tests.
#[derive(Debug, Default)]
pub struct ScriptedMySqlDriver {
    responses: Mutex<BTreeMap<String, Table>>,
    pub recorded_queries: Mutex<Vec<String>>,
}

impl ScriptedMySqlDriver {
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

impl MySqlDriver for ScriptedMySqlDriver {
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
            "ScriptedMySqlDriver: no response for SQL: {sql}"
        )))
    }
}

/// MySQL / MariaDB connector (`MySQL.Database`).
#[derive(Debug)]
pub struct MySqlConnector {
    driver: Arc<dyn MySqlDriver>,
}

impl MySqlConnector {
    #[must_use]
    pub fn new(driver: Arc<dyn MySqlDriver>) -> Self {
        Self { driver }
    }
}

impl Connector for MySqlConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_MYSQL.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "MySQL".into(),
                category: "Database".into(),
                description: "MySQL / MariaDB via wire protocol with query folding".into(),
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
                    sample: "localhost:3306".into(),
                },
                ParamSpec {
                    key: "database".into(),
                    caption: "Database".into(),
                    required: true,
                    advanced: false,
                    sample: "app".into(),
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
            .ok_or_else(|| ConnectorError::Expression("MySQL requires 'server'".into()))?;
        let db = params.get("database").map(|s| s.trim()).unwrap_or("");
        Ok(DataSourceRef::new(KIND_MYSQL, &format!("{srv}/{db}")))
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
            "select table_schema, table_name from information_schema.tables where table_schema not in ('mysql','information_schema','performance_schema','sys') order by 1, 2",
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
            if db.is_empty() { "MySQL" } else { db },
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
            [t] => (db, t.as_str()),
            _ => return Ok(Schema::new(vec![])),
        };
        let tbl = self.driver.query(
            srv,
            db,
            ctx.credential.as_ref(),
            "select column_name from information_schema.columns where table_schema = ? and table_name = ? order by ordinal_position",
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
                    "MySQL execute requires [schema, table] or [table]".into(),
                ));
            }
        };
        let sch = self.schema(params, &req.item, ctx)?;
        let base_cols: Vec<String> = sch.columns.iter().map(|c| c.name.clone()).collect();
        let folded = if base_cols.is_empty() || req.plan.steps.is_empty() {
            let tbl_ref = SqlDialect::MySql.quote_table(schema, table);
            super::sql::folding::FoldedQuery {
                sql: format!("select * from {tbl_ref}"),
                params: Vec::new(),
                columns: base_cols,
                folded_steps: 0,
            }
        } else {
            compile_for_dialect(SqlDialect::MySql, schema, table, &base_cols, &req.plan)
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
    fn mysql_folds_with_scripted_driver() {
        let drv = Arc::new(ScriptedMySqlDriver::new());
        drv.when(
            "information_schema.columns",
            Table::new(
                Schema::new(vec![Column::new("column_name", DataType::Text)]),
                vec![vec![Value::text("id")]],
            ),
        );
        drv.when(
            "limit 3",
            Table::new(
                Schema::new(vec![Column::new("id", DataType::Text)]),
                vec![vec![Value::text("9")]],
            ),
        );
        let conn = MySqlConnector::new(drv.clone());
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: None,
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let params: ConnectionParams = [
            ("server".into(), "localhost:3306".into()),
            ("database".into(), "app".into()),
        ]
        .into_iter()
        .collect();
        let out = conn
            .execute(
                &params,
                &ExecRequest {
                    item: vec!["app".into(), "items".into()],
                    plan: QueryPlan {
                        steps: vec![Step::SelectColumns(vec!["id".into()]), Step::Take(3)],
                    },
                    row_limit: None,
                },
                &ctx,
            )
            .expect("mysql execute");
        assert_eq!(out.table.rows.len(), 1);
        assert_eq!(out.folded_steps, 2);
        let recorded = drv.recorded_queries.lock().expect("lock");
        assert!(
            recorded
                .iter()
                .any(|q| q.contains("`app`.`items`") && q.contains("limit 3"))
        );
    }
}
