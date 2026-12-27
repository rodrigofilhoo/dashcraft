//! SQL Server wire driver: TDS via the `tiberius` crate (MIT/Apache-2.0),
//! with a small connection pool, command timeout, cancellation and
//! batch-wise row streaming into the tabular representation.
//!
//! Power BI uses Microsoft.Data.SqlClient behind a Mashup wrapper provider
//! (`ADO.NET Providers\MashupSql\Microsoft.Data.Mashup.SqlClient.dll`,
//! factory `Microsoft.Data.Mashup.SqlClient.SqlProviderFactory` — verified in
//! MashupSql.config). The engine side sits behind
//! `Microsoft.Mashup.Engine1.Library.Sql.ISqlClient` / `SystemSqlClient`.

use super::conn::{Endpoint, SqlConfig};
use super::retry::{SqlFailure, is_capacity_number, is_retryable_number};
use crate::connect::credentials::Credential;
use crate::connect::sdk::{CancellationToken, ConnectorError};
use crate::connect::value::{Column, DataType, Schema, Table, Value};
use futures_util::TryStreamExt;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tiberius::{
    AuthMethod, Client, ColumnData, ColumnType, Config, EncryptionLevel, QueryItem, ToSql,
};
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

pub type DriverResult<T> = std::result::Result<T, SqlFailure>;

pub trait SqlDriver: Send + Sync {
    /// One attempt. Errors carry the SQL error number when known so the
    /// retry guard can classify them.
    fn query(
        &self,
        cfg: &SqlConfig,
        cred: &Credential,
        sql: &str,
        params: &[Value],
        cancel: &CancellationToken,
        max_rows: Option<usize>,
    ) -> DriverResult<Table>;
    /// `ISqlClient.ClearAllPools()` (called by `FinalizeOnRetryStatic` 0x0600245b).
    fn clear_all_pools(&self) {}
}

type Conn = Client<Compat<TcpStream>>;

struct Pooled {
    client: Conn,
    last_used: Instant,
}

/// Idle connections older than this are health-checked (`select 1`) before reuse.
pub const POOL_HEALTH_CHECK_AFTER: Duration = Duration::from_secs(60);
pub const POOL_MAX_IDLE_PER_KEY: usize = 4;
/// Rows read between cancellation checks while streaming.
pub const FETCH_BATCH_ROWS: usize = 1000;

pub struct TiberiusDriver {
    rt: tokio::runtime::Runtime,
    pool: Mutex<HashMap<String, Vec<Pooled>>>,
}

impl std::fmt::Debug for TiberiusDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TiberiusDriver").finish_non_exhaustive()
    }
}

impl Default for TiberiusDriver {
    fn default() -> Self {
        #[allow(clippy::expect_used)]
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        TiberiusDriver {
            rt,
            pool: Mutex::new(HashMap::new()),
        }
    }
}

fn pool_key(cfg: &SqlConfig, cred: &Credential) -> String {
    let who = match cred {
        Credential::UsernamePassword { username, .. } => format!("sql:{username}"),
        Credential::Windows => "win".into(),
        Credential::OAuth { access_token, .. } => format!("aad:{}", access_token.len()),
        _ => "anon".into(),
    };
    format!(
        "{}|{}|{}|{}",
        cfg.connection_string(false),
        who,
        cfg.encrypt,
        cfg.trust_server_certificate
    )
}

/// SqlClient reports the client-side timeout as error number -2.
pub const CLIENT_TIMEOUT_NUMBER: i32 = -2;

/// Classify a server error number with the tables decompiled from
/// `SqlEnvironment..cctor` (0x060024a3). Login failures stay credential errors.
pub fn classify_number(code: i32, message: &str) -> ConnectorError {
    if matches!(code, 18456 | 18452 | 4060) {
        ConnectorError::Credential(format!("SQL Server error {code}: {message}"))
    } else if is_capacity_number(code) {
        ConnectorError::DataSource(format!("Capacity exceeded (SQL error {code}): {message}"))
    } else if is_retryable_number(code) {
        ConnectorError::Transient(format!("SQL Server error {code}: {message}"))
    } else {
        ConnectorError::DataSource(format!("Microsoft SQL: {message} (error {code})"))
    }
}

/// tiberius keeps only the io kind and text; recover the OS/WSA number from
/// "(os error N)" or, failing that, from the kind.
pub fn io_error_number(kind: std::io::ErrorKind, message: &str) -> Option<i32> {
    use std::io::ErrorKind as K;
    if let Some(i) = message.rfind("os error ") {
        let digits: String = message[i + 9..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '-')
            .collect();
        if let Ok(n) = digits.parse() {
            return Some(n);
        }
    }
    match kind {
        K::ConnectionReset => Some(10054),
        K::ConnectionAborted => Some(10053),
        K::TimedOut => Some(10060),
        _ => None,
    }
}

fn map_err(e: tiberius::error::Error) -> SqlFailure {
    use tiberius::error::Error as E;
    match &e {
        E::Server(t) => SqlFailure { number: Some(t.code() as i32), error: classify_number(t.code() as i32, t.message()) },
        // On Windows the socket error is the WSA code (10053, 10054, 10060 …), the same numbers SqlClient reports.
        E::Io { kind, message } => {
            let n = io_error_number(*kind, message);
            let error = match n {
                Some(c) if !is_retryable_number(c) => ConnectorError::DataSource(format!("A network-related error occurred: {e}")),
                _ => ConnectorError::Transient(format!("A network-related error occurred: {e}")),
            };
            SqlFailure { number: n, error }
        }
        E::Tls(_) => ConnectorError::DataSource(format!("Encryption/certificate validation failed: {e}. If the server uses a self-signed certificate, enable TrustServerCertificate only for trusted networks.")).into(),
        _ => ConnectorError::DataSource(e.to_string()).into(),
    }
}

async fn connect(cfg: &SqlConfig, cred: &Credential) -> DriverResult<Conn> {
    let mut c = Config::new();
    c.host(&cfg.host);
    match &cfg.endpoint {
        Endpoint::Port(p) => c.port(*p),
        Endpoint::Instance(i) => c.instance_name(i),
    }
    if let Some(db) = &cfg.database {
        c.database(db);
    }
    c.application_name(&cfg.application_name);
    c.readonly(cfg.read_only_intent);
    c.encryption(if cfg.encrypt {
        EncryptionLevel::Required
    } else {
        EncryptionLevel::Off
    });
    if cfg.trust_server_certificate {
        c.trust_cert();
    }
    c.authentication(match cred {
        Credential::UsernamePassword { username, password } => {
            AuthMethod::sql_server(username, password)
        }
        #[cfg(windows)]
        Credential::Windows => AuthMethod::Integrated,
        Credential::OAuth { access_token, .. } => AuthMethod::aad_token(access_token),
        other => {
            return Err(ConnectorError::Credential(format!(
                "SQL Server does not support {:?} credentials",
                other.kind()
            ))
            .into());
        }
    });
    let tcp = tokio::time::timeout(cfg.connect_timeout, async {
        use tiberius::SqlBrowser;
        TcpStream::connect_named(&c).await
    })
    .await
    .map_err(|_| SqlFailure {
        number: Some(CLIENT_TIMEOUT_NUMBER),
        error: ConnectorError::Timeout(format!(
            "connecting to {} exceeded {}s",
            cfg.server_display(),
            cfg.connect_timeout.as_secs()
        )),
    })?
    .map_err(map_err)?;
    tcp.set_nodelay(true).ok();
    tokio::time::timeout(cfg.connect_timeout, Client::connect(c, tcp.compat_write()))
        .await
        .map_err(|_| SqlFailure {
            number: Some(CLIENT_TIMEOUT_NUMBER),
            error: ConnectorError::Timeout("login timed out".into()),
        })?
        .map_err(map_err)
}

fn type_of(t: ColumnType) -> DataType {
    use ColumnType::*;
    match t {
        Bit | Bitn => DataType::Logical,
        Int1 | Int2 | Int4 | Int8 | Intn => DataType::Int64,
        Float4 | Float8 | Floatn => DataType::Number,
        Decimaln | Numericn | Money | Money4 => DataType::Decimal,
        Daten => DataType::Date,
        Timen => DataType::Time,
        Datetime | Datetime4 | Datetimen | Datetime2 | DatetimeOffsetn => DataType::DateTime,
        BigVarBin | BigBinary | Image => DataType::Binary,
        _ => DataType::Text,
    }
}

fn numeric_text(value: i128, scale: u8) -> String {
    if scale == 0 {
        return value.to_string();
    }
    let neg = value < 0;
    let digits = value.unsigned_abs().to_string();
    let scale = scale as usize;
    let padded = if digits.len() <= scale {
        format!("{}{}", "0".repeat(scale - digits.len() + 1), digits)
    } else {
        digits
    };
    let (i, f) = padded.split_at(padded.len() - scale);
    format!("{}{}.{}", if neg { "-" } else { "" }, i, f)
}

fn cell(row: &tiberius::Row, i: usize, d: &ColumnData<'_>) -> Value {
    match d {
        ColumnData::U8(v) => v.map(|x| Value::Int64(x as i64)).unwrap_or(Value::Null),
        ColumnData::I16(v) => v.map(|x| Value::Int64(x as i64)).unwrap_or(Value::Null),
        ColumnData::I32(v) => v.map(|x| Value::Int64(x as i64)).unwrap_or(Value::Null),
        ColumnData::I64(v) => v.map(Value::Int64).unwrap_or(Value::Null),
        ColumnData::F32(v) => v.map(|x| Value::Number(x as f64)).unwrap_or(Value::Null),
        ColumnData::F64(v) => v.map(Value::Number).unwrap_or(Value::Null),
        ColumnData::Bit(v) => v.map(Value::Logical).unwrap_or(Value::Null),
        ColumnData::String(v) => v
            .as_ref()
            .map(|s| Value::Text(s.to_string()))
            .unwrap_or(Value::Null),
        ColumnData::Guid(v) => v
            .map(|g| Value::Text(g.to_string().to_uppercase()))
            .unwrap_or(Value::Null),
        ColumnData::Binary(v) => v
            .as_ref()
            .map(|b| Value::Binary(b.to_vec()))
            .unwrap_or(Value::Null),
        ColumnData::Numeric(v) => v
            .map(|n| Value::Decimal(numeric_text(n.value(), n.scale())))
            .unwrap_or(Value::Null),
        ColumnData::Xml(v) => v
            .as_ref()
            .map(|x| Value::Text(x.to_string()))
            .unwrap_or(Value::Null),
        ColumnData::Date(_) => row
            .try_get::<chrono::NaiveDate, usize>(i)
            .ok()
            .flatten()
            .map(Value::Date)
            .unwrap_or(Value::Null),
        ColumnData::Time(_) => row
            .try_get::<chrono::NaiveTime, usize>(i)
            .ok()
            .flatten()
            .map(Value::Time)
            .unwrap_or(Value::Null),
        ColumnData::DateTimeOffset(_) => row
            .try_get::<chrono::DateTime<chrono::FixedOffset>, usize>(i)
            .ok()
            .flatten()
            .map(|d| Value::DateTime(d.naive_utc()))
            .unwrap_or(Value::Null),
        ColumnData::DateTime(_) | ColumnData::SmallDateTime(_) | ColumnData::DateTime2(_) => row
            .try_get::<chrono::NaiveDateTime, usize>(i)
            .ok()
            .flatten()
            .map(Value::DateTime)
            .unwrap_or(Value::Null),
    }
}

fn to_sql_params(params: &[Value]) -> Vec<Box<dyn ToSql>> {
    params
        .iter()
        .map(|v| -> Box<dyn ToSql> {
            match v {
                Value::Null => Box::new(Option::<String>::None),
                Value::Logical(b) => Box::new(*b),
                Value::Int64(i) => Box::new(*i),
                Value::Number(n) => Box::new(*n),
                Value::Decimal(d) => Box::new(d.clone()),
                Value::Text(s) => Box::new(s.clone()),
                Value::Date(d) => Box::new(*d),
                Value::Time(t) => Box::new(*t),
                Value::DateTime(d) => Box::new(*d),
                Value::Binary(b) => Box::new(b.clone()),
                Value::Error(e) => Box::new(e.message.clone()),
            }
        })
        .collect()
}

impl TiberiusDriver {
    fn take(&self, key: &str) -> Option<Pooled> {
        self.pool
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_mut(key)
            .and_then(|v| v.pop())
    }
    fn give_back(&self, key: String, client: Conn) {
        let mut p = self
            .pool
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let v = p.entry(key).or_default();
        if v.len() < POOL_MAX_IDLE_PER_KEY {
            v.push(Pooled {
                client,
                last_used: Instant::now(),
            });
        }
    }

    async fn run(
        client: &mut Conn,
        sql: &str,
        params: &[Value],
        cancel: &CancellationToken,
        max_rows: Option<usize>,
    ) -> DriverResult<Table> {
        let owned = to_sql_params(params);
        let refs: Vec<&dyn ToSql> = owned.iter().map(|b| b.as_ref()).collect();
        let mut stream = client.query(sql, &refs).await.map_err(map_err)?;
        let mut schema = Schema::default();
        let mut rows: Vec<Vec<Value>> = vec![];
        let mut first_result = true;
        while let Some(item) = stream.try_next().await.map_err(map_err)? {
            match item {
                QueryItem::Metadata(m) => {
                    if m.result_index() > 0 {
                        first_result = false;
                        continue;
                    }
                    schema = Schema::new(
                        m.columns()
                            .iter()
                            .map(|c| Column::new(c.name(), type_of(c.column_type())))
                            .collect(),
                    );
                }
                QueryItem::Row(r) => {
                    if !first_result || r.result_index() > 0 {
                        continue;
                    }
                    let datas: Vec<&ColumnData<'_>> = r.cells().map(|(_, d)| d).collect();
                    rows.push(
                        datas
                            .iter()
                            .enumerate()
                            .map(|(i, d)| cell(&r, i, d))
                            .collect(),
                    );
                    if rows.len().is_multiple_of(FETCH_BATCH_ROWS) {
                        cancel.check()?;
                    }
                    if max_rows.map(|m| rows.len() >= m).unwrap_or(false) {
                        break;
                    }
                }
            }
        }
        Ok(Table::new(schema, rows))
    }
}

impl SqlDriver for TiberiusDriver {
    fn clear_all_pools(&self) {
        self.pool
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    fn query(
        &self,
        cfg: &SqlConfig,
        cred: &Credential,
        sql: &str,
        params: &[Value],
        cancel: &CancellationToken,
        max_rows: Option<usize>,
    ) -> DriverResult<Table> {
        cancel.check()?;
        let key = pool_key(cfg, cred);
        self.rt.block_on(async {
            let mut client = match self.take(&key) {
                Some(p) if p.last_used.elapsed() < POOL_HEALTH_CHECK_AFTER => p.client,
                Some(mut p) => {
                    let healthy = match p.client.simple_query("select 1").await {
                        Ok(s) => s.into_results().await.is_ok(),
                        Err(_) => false,
                    };
                    if healthy {
                        p.client
                    } else {
                        connect(cfg, cred).await?
                    }
                }
                None => connect(cfg, cred).await?,
            };
            let cancel2 = cancel.clone();
            let watcher = async move {
                loop {
                    if cancel2.is_cancelled() {
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            };
            let outcome = tokio::select! {
                r = tokio::time::timeout(cfg.command_timeout, Self::run(&mut client, sql, params, cancel, max_rows)) => {
                    // Command timeout: not retried here (whether command execution sits inside the
                    // original's RunWithRetryGuard was not established), so no error number.
                    r.map_err(|_| SqlFailure::from(ConnectorError::Timeout(format!("command exceeded CommandTimeout of {}s", cfg.command_timeout.as_secs()))))
                        .and_then(|x| x)
                }
                _ = watcher => Err(ConnectorError::Cancelled.into()),
            };
            match &outcome {
                // A connection interrupted mid-stream (cancel/timeout/partial read) is discarded, never pooled.
                Ok(_) if max_rows.is_none() => self.give_back(key, client),
                _ => drop(client),
            }
            outcome
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimal_text_is_exact() {
        assert_eq!(numeric_text(123456789, 4), "12345.6789");
        assert_eq!(numeric_text(-5, 3), "-0.005");
        assert_eq!(numeric_text(42, 0), "42");
    }
    #[test]
    fn unreachable_server_times_out_or_fails_cleanly() {
        let d = TiberiusDriver::default();
        let mut cfg = SqlConfig::from_params(
            &[("server".to_string(), "127.0.0.1,1".to_string())]
                .into_iter()
                .collect(),
        )
        .unwrap();
        cfg.connect_timeout = Duration::from_secs(2);
        let r = d.query(
            &cfg,
            &Credential::UsernamePassword {
                username: "u".into(),
                password: "p".into(),
            },
            "select 1",
            &[],
            &CancellationToken::new(),
            None,
        );
        let e = r.unwrap_err().error;
        assert!(
            matches!(
                e,
                ConnectorError::Transient(_)
                    | ConnectorError::Timeout(_)
                    | ConnectorError::DataSource(_)
            ),
            "{e:?}"
        );
    }
    #[test]
    fn numbers_classified_with_decompiled_tables() {
        assert!(matches!(
            classify_number(1205, "deadlock"),
            ConnectorError::Transient(_)
        ));
        assert!(matches!(
            classify_number(40613, "db unavailable"),
            ConnectorError::Transient(_)
        ));
        assert!(
            matches!(classify_number(4221, "x"), ConnectorError::DataSource(_)),
            "4221 is not in the original's tables"
        );
        assert!(
            matches!(classify_number(24801, "x"), ConnectorError::DataSource(m) if m.starts_with("Capacity exceeded"))
        );
        assert!(matches!(
            classify_number(18456, "login failed"),
            ConnectorError::Credential(_)
        ));
        assert_eq!(
            io_error_number(
                std::io::ErrorKind::Other,
                "An existing connection was forcibly closed (os error 10054)"
            ),
            Some(10054)
        );
        assert_eq!(
            io_error_number(std::io::ErrorKind::TimedOut, "timed out"),
            Some(10060)
        );
        assert_eq!(io_error_number(std::io::ErrorKind::Other, "boom"), None);
    }
}
