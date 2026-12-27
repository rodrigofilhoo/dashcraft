//! SQL Server connector (`Sql.Database` / `Sql.Databases` equivalent).

pub mod conn;
pub mod dialects;
pub mod driver;
pub mod folding;
pub mod retry;

use crate::connect::credentials::Credential;
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};
use conn::SqlConfig;
use driver::{DriverResult, SqlDriver};
use std::sync::Arc;

pub const KIND: &str = "SQL";

/// Catalog queries written for this implementation. They read the same
/// system views the original uses (sys.databases, sys.objects, sys.schemas,
/// sys.columns, sys.types, sys.indexes, sys.foreign_key_columns — verified
/// in MashupEngine.dll literals, EVIDENCE E-SQL-4) and exclude the same
/// system databases and offline databases.
pub const Q_DATABASES: &str = "select d.name from sys.databases d where d.name not in ('master','model','msdb','tempdb') and d.state = 0 order by d.name";
pub const Q_OBJECTS: &str = "select s.name as schema_name, o.name as object_name, o.type as object_type from sys.objects o join sys.schemas s on s.schema_id = o.schema_id where o.type in ('U','V','P','FN','IF','TF') and o.is_ms_shipped = 0 order by s.name, o.name";
pub const Q_COLUMNS: &str = "select c.name, t_sys.name as type_name, c.is_nullable, c.precision, c.scale, c.max_length from sys.objects o join sys.schemas s on s.schema_id = o.schema_id join sys.columns c on c.object_id = o.object_id join sys.types t on t.user_type_id = c.user_type_id left join sys.types t_sys on t_sys.user_type_id = t.system_type_id where s.name = @P1 and o.name = @P2 order by c.column_id";
pub const Q_PRIMARY_KEY: &str = "select cc.name from sys.objects o join sys.schemas s on s.schema_id = o.schema_id join sys.indexes i on i.object_id = o.object_id and i.is_primary_key = 1 join sys.index_columns ic on ic.object_id = i.object_id and ic.index_id = i.index_id join sys.columns cc on cc.object_id = ic.object_id and cc.column_id = ic.column_id where s.name = @P1 and o.name = @P2 order by ic.key_ordinal";
pub const Q_FOREIGN_KEYS: &str = "select fk.name, s1.name, o1.name, c1.name, s2.name, o2.name, c2.name from sys.foreign_key_columns f join sys.foreign_keys fk on fk.object_id = f.constraint_object_id join sys.objects o1 on o1.object_id = f.parent_object_id join sys.schemas s1 on s1.schema_id = o1.schema_id join sys.columns c1 on c1.object_id = o1.object_id and c1.column_id = f.parent_column_id join sys.objects o2 on o2.object_id = f.referenced_object_id join sys.schemas s2 on s2.schema_id = o2.schema_id join sys.columns c2 on c2.object_id = o2.object_id and c2.column_id = f.referenced_column_id order by fk.name, f.constraint_column_id";

pub fn sql_type_to_datatype(t: &str) -> DataType {
    match t.to_ascii_lowercase().as_str() {
        "bit" => DataType::Logical,
        "tinyint" | "smallint" | "int" | "bigint" => DataType::Int64,
        "real" | "float" => DataType::Number,
        "decimal" | "numeric" | "money" | "smallmoney" => DataType::Decimal,
        "date" => DataType::Date,
        "time" => DataType::Time,
        "datetime" | "datetime2" | "smalldatetime" | "datetimeoffset" => DataType::DateTime,
        "binary" | "varbinary" | "image" | "timestamp" | "rowversion" => DataType::Binary,
        _ => DataType::Text,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForeignKey {
    pub name: String,
    pub from: (String, String, String),
    pub to: (String, String, String),
}

pub struct SqlServerConnector {
    pub driver: Arc<dyn SqlDriver>,
}

impl std::fmt::Debug for SqlServerConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqlServerConnector").finish_non_exhaustive()
    }
}

impl SqlServerConnector {
    pub fn new(driver: Arc<dyn SqlDriver>) -> Self {
        SqlServerConnector { driver }
    }

    fn cred<'a>(&self, ctx: &'a Context) -> Result<&'a Credential> {
        ctx.credential
            .as_ref()
            .ok_or_else(|| ConnectorError::Credential("SQL Server: credentials required".into()))
    }

    fn cfg_for(&self, params: &ConnectionParams, db: Option<&str>) -> Result<SqlConfig> {
        let mut cfg = SqlConfig::from_params(params)?;
        if let Some(d) = db {
            cfg.database = Some(d.to_string());
        }
        Ok(cfg)
    }

    fn run(
        &self,
        cfg: &SqlConfig,
        ctx: &Context,
        sql: &str,
        params: &[Value],
        max_rows: Option<usize>,
    ) -> Result<Table> {
        let start = std::time::Instant::now();
        let cred = self.cred(ctx)?;
        ctx.diagnostics
            .trace("Sql/Query", format!("{} | params={}", sql, params.len()));
        // DbEnvironment.RunWithRetryGuard (0x06007cee); this connector never opens transactions.
        let r = retry::run_with_retry_guard(
            &ctx.cancel,
            ctx.diagnostics,
            false,
            |_| {
                ctx.diagnostics.count_request(0);
                self.driver
                    .query(cfg, cred, sql, params, &ctx.cancel, max_rows)
            },
            || self.driver.clear_all_pools(),
        );
        ctx.diagnostics.trace(
            "Sql/Done",
            format!("{} ms ok={}", start.elapsed().as_millis(), r.is_ok()),
        );
        r
    }

    pub fn databases(&self, params: &ConnectionParams, ctx: &Context) -> Result<Vec<String>> {
        let mut cfg = self.cfg_for(params, None)?;
        cfg.database = None;
        let t = self.run(&cfg, ctx, Q_DATABASES, &[], None)?;
        Ok(t.rows
            .iter()
            .filter_map(|r| r.first().and_then(|v| v.as_str()).map(String::from))
            .collect())
    }

    pub fn foreign_keys(
        &self,
        params: &ConnectionParams,
        db: &str,
        ctx: &Context,
    ) -> Result<Vec<ForeignKey>> {
        let cfg = self.cfg_for(params, Some(db))?;
        let t = self.run(&cfg, ctx, Q_FOREIGN_KEYS, &[], None)?;
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        Ok(t.rows
            .iter()
            .map(|r| ForeignKey {
                name: s(&r[0]),
                from: (s(&r[1]), s(&r[2]), s(&r[3])),
                to: (s(&r[4]), s(&r[5]), s(&r[6])),
            })
            .collect())
    }

    fn split_item<'a>(
        &self,
        params: &'a ConnectionParams,
        item: &'a [String],
    ) -> Result<(Option<&'a str>, &'a str, &'a str)> {
        match item {
            [db, s, t] => Ok((Some(db.as_str()), s.as_str(), t.as_str())),
            [s, t] => Ok((
                params.get("database").map(|d| d.as_str()),
                s.as_str(),
                t.as_str(),
            )),
            _ => Err(ConnectorError::Expression(
                "expected [database, schema, table]".into(),
            )),
        }
    }
}

impl Connector for SqlServerConnector {
    fn info(&self) -> ConnectorInfo {
        let p = |k: &str, c: &str, req: bool, adv: bool, s: &str| ParamSpec {
            key: k.into(),
            caption: c.into(),
            required: req,
            advanced: adv,
            sample: s.into(),
        };
        ConnectorInfo {
            kind: KIND.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "SQL Server database".into(),
                category: "Database".into(),
                description: "Import or query tables and views from Microsoft SQL Server".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::UsernamePassword, AuthKind::Windows, AuthKind::Aad],
            capabilities: Capabilities {
                folding: true,
                direct_query: true,
                native_query: true,
                schema_discovery: true,
                relationships: true,
                parallel_partitions: true,
            },
            params: vec![
                p("server", "Server", true, false, "server.example.com,1433"),
                p("database", "Database (optional)", false, false, "Sales"),
                p(
                    "CommandTimeout",
                    "Command timeout in minutes",
                    false,
                    true,
                    "10",
                ),
                p(
                    "Query",
                    "SQL statement",
                    false,
                    true,
                    "select * from dbo.Sales",
                ),
                p("Encrypt", "Encrypt connection", false, true, "true"),
                p(
                    "TrustServerCertificate",
                    "Trust server certificate",
                    false,
                    true,
                    "false",
                ),
            ],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        Ok(DataSourceRef::new(
            KIND,
            &SqlConfig::from_params(params)?.resource_path(),
        ))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context) -> Result<()> {
        let cfg = self.cfg_for(params, None)?;
        self.run(&cfg, ctx, "select 1", &[], None).map(|_| ())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context) -> Result<NavNode> {
        let cfg = SqlConfig::from_params(params)?;
        let dbs = match &cfg.database {
            Some(d) => vec![d.clone()],
            None => self.databases(params, ctx)?,
        };
        let mut children = vec![];
        for db in dbs {
            let dcfg = self.cfg_for(params, Some(&db))?;
            let objs = match self.run(&dcfg, ctx, Q_OBJECTS, &[], None) {
                Ok(t) => t,
                Err(ConnectorError::Credential(_)) if cfg.database.is_none() => continue, // no access to that DB
                Err(e) => return Err(e),
            };
            let mut items = vec![];
            for r in &objs.rows {
                let (s, o, ty) = (r[0].to_string(), r[1].to_string(), r[2].to_string());
                let kind = match ty.trim() {
                    "U" => ItemKind::Table,
                    "V" => ItemKind::View,
                    _ => ItemKind::Function,
                };
                // Default (non-hierarchical) navigation shows "schema.name", as Power BI does.
                items.push(NavNode::leaf(
                    &format!("{s}.{o}"),
                    vec![db.clone(), s, o],
                    kind,
                ));
            }
            children.push(NavNode::folder(
                &db,
                vec![db.clone()],
                ItemKind::Database,
                items,
            ));
        }
        Ok(NavNode::folder(
            &cfg.server_display(),
            vec![],
            ItemKind::Server,
            children,
        ))
    }

    fn schema(&self, params: &ConnectionParams, item: &[String], ctx: &Context) -> Result<Schema> {
        let (db, s, t) = self.split_item(params, item)?;
        let cfg = self.cfg_for(params, db)?;
        let cols = self.run(
            &cfg,
            ctx,
            Q_COLUMNS,
            &[Value::text(s), Value::text(t)],
            None,
        )?;
        if cols.rows.is_empty() {
            return Err(ConnectorError::Expression(format!(
                "The key didn't match any rows in the table: {s}.{t} (deleted or renamed?)"
            )));
        }
        let columns = cols
            .rows
            .iter()
            .map(|r| Column {
                name: r[0].to_string(),
                data_type: sql_type_to_datatype(&r[1].to_string()),
                nullable: matches!(r[2], Value::Logical(true)),
            })
            .collect();
        let pk = self.run(
            &cfg,
            ctx,
            Q_PRIMARY_KEY,
            &[Value::text(s), Value::text(t)],
            None,
        )?;
        let mut schema = Schema::new(columns);
        if !pk.rows.is_empty() {
            schema
                .keys
                .push(pk.rows.iter().map(|r| r[0].to_string()).collect());
        }
        Ok(schema)
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context,
    ) -> Result<ExecOutcome> {
        let cfg0 = SqlConfig::from_params(params)?;
        if let Some(native) = &cfg0.native_query {
            // Native SQL: executed as written (credential scope already approved by the
            // person); later steps run locally, like Power Query without EnableFolding.
            let limit = if req.plan.steps.is_empty() {
                req.row_limit
            } else {
                None
            };
            let table = self.run(&cfg0, ctx, native, &[], limit)?;
            return Ok(ExecOutcome {
                table,
                folded_steps: 0,
                native_query: Some(native.clone()),
                requests: 1,
                bytes: 0,
            });
        }
        let (db, s, t) = self.split_item(params, &req.item)?;
        let cfg = self.cfg_for(params, db)?;
        let base = self.schema(params, &req.item, ctx)?;
        let base_cols = base.names();
        let resolve = |item: &[String]| -> Option<Vec<String>> {
            self.schema(params, item, ctx).ok().map(|s| s.names())
        };
        let f = folding::fold(s, t, &base_cols, &req.plan, req.row_limit, &resolve);
        let table = self.run(&cfg, ctx, &f.sql, &f.params, None)?;
        // Carry declared types/nullability from the catalog when columns pass through unchanged.
        let mut table = table;
        for c in table.schema.columns.iter_mut() {
            if let Some(i) = base.index_of(&c.name) {
                c.nullable = base.columns[i].nullable;
            }
        }
        Ok(ExecOutcome {
            table,
            folded_steps: f.folded_steps,
            native_query: Some(f.sql),
            requests: 1,
            bytes: 0,
        })
    }
}

/// Recording driver for tests: returns canned tables by SQL prefix and keeps every statement.
#[derive(Debug)]
pub struct ScriptedDriver {
    pub responses: Vec<(String, Table)>,
    pub log: std::sync::Mutex<Vec<(String, Vec<Value>)>>,
}

impl SqlDriver for ScriptedDriver {
    fn query(
        &self,
        _cfg: &SqlConfig,
        _cred: &Credential,
        sql: &str,
        params: &[Value],
        cancel: &CancellationToken,
        _max: Option<usize>,
    ) -> DriverResult<Table> {
        cancel.check()?;
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((sql.to_string(), params.to_vec()));
        Ok(self
            .responses
            .iter()
            .find(|(p, _)| sql.starts_with(p.as_str()))
            .map(|(_, t)| t.clone())
            .ok_or_else(|| ConnectorError::DataSource(format!("no scripted response for {sql}")))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::query::{BinOp, Expr, QueryPlan, Step};

    fn tbl(cols: &[&str], rows: Vec<Vec<Value>>) -> Table {
        Table::new(
            Schema::new(
                cols.iter()
                    .map(|c| Column::new(*c, DataType::Any))
                    .collect(),
            ),
            rows,
        )
    }

    fn driver() -> Arc<ScriptedDriver> {
        Arc::new(ScriptedDriver {
            responses: vec![
                (
                    Q_DATABASES.into(),
                    tbl(&["name"], vec![vec![Value::text("Sales")]]),
                ),
                (
                    Q_OBJECTS.into(),
                    tbl(
                        &["s", "o", "t"],
                        vec![
                            vec![Value::text("dbo"), Value::text("Orders"), Value::text("U ")],
                            vec![Value::text("dbo"), Value::text("vTop"), Value::text("V ")],
                        ],
                    ),
                ),
                (
                    Q_COLUMNS.into(),
                    tbl(
                        &["name", "type", "null"],
                        vec![
                            vec![Value::text("id"), Value::text("int"), Value::Logical(false)],
                            vec![
                                Value::text("amount"),
                                Value::text("decimal"),
                                Value::Logical(true),
                            ],
                        ],
                    ),
                ),
                (
                    Q_PRIMARY_KEY.into(),
                    tbl(&["name"], vec![vec![Value::text("id")]]),
                ),
                (
                    "select".into(),
                    tbl(
                        &["id", "amount"],
                        vec![vec![Value::Int64(1), Value::Decimal("10.50".into())]],
                    ),
                ),
            ],
            log: Default::default(),
        })
    }

    fn ctx(d: &Diagnostics) -> Context<'_> {
        Context {
            credential: Some(Credential::UsernamePassword {
                username: "u".into(),
                password: "p".into(),
            }),
            cancel: CancellationToken::new(),
            diagnostics: d,
        }
    }

    fn params() -> ConnectionParams {
        [("server".to_string(), "srv".to_string())]
            .into_iter()
            .collect()
    }

    #[test]
    fn navigator_lists_databases_tables_and_views() {
        let d = Diagnostics::default();
        let c = SqlServerConnector::new(driver());
        let nav = c.navigate(&params(), &ctx(&d)).unwrap();
        assert_eq!(nav.children[0].name, "Sales");
        let leaves: Vec<_> = nav.children[0]
            .children
            .iter()
            .map(|n| (n.name.clone(), n.kind))
            .collect();
        assert_eq!(
            leaves,
            vec![
                ("dbo.Orders".to_string(), ItemKind::Table),
                ("dbo.vTop".to_string(), ItemKind::View)
            ]
        );
    }

    #[test]
    fn schema_with_types_nullability_and_key() {
        let d = Diagnostics::default();
        let c = SqlServerConnector::new(driver());
        let s = c
            .schema(
                &params(),
                &["Sales".into(), "dbo".into(), "Orders".into()],
                &ctx(&d),
            )
            .unwrap();
        assert_eq!(s.columns[0].data_type, DataType::Int64);
        assert!(!s.columns[0].nullable);
        assert_eq!(s.columns[1].data_type, DataType::Decimal);
        assert_eq!(s.keys, vec![vec!["id".to_string()]]);
    }

    #[test]
    fn execute_folds_and_binds_parameters() {
        let d = Diagnostics::default();
        let drv = driver();
        let c = SqlServerConnector::new(drv.clone());
        let plan = QueryPlan::new().then(Step::Filter(Expr::bin(
            Expr::col("amount"),
            BinOp::Gt,
            Expr::lit(Value::Int64(5)),
        )));
        let out = c
            .execute(
                &params(),
                &ExecRequest {
                    item: vec!["Sales".into(), "dbo".into(), "Orders".into()],
                    plan,
                    row_limit: Some(1000),
                },
                &ctx(&d),
            )
            .unwrap();
        assert_eq!(out.folded_steps, 1);
        let log = drv
            .log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (sql, p) = log.last().unwrap();
        assert!(sql.starts_with("select top 1000"), "{sql}");
        assert_eq!(p, &vec![Value::Int64(5)]);
    }

    #[test]
    fn missing_table_is_reported() {
        let d = Diagnostics::default();
        let drv = Arc::new(ScriptedDriver {
            responses: vec![(Q_COLUMNS.into(), tbl(&["n"], vec![]))],
            log: Default::default(),
        });
        let c = SqlServerConnector::new(drv);
        let e = c
            .schema(
                &params(),
                &["Sales".into(), "dbo".into(), "Gone".into()],
                &ctx(&d),
            )
            .unwrap_err();
        assert!(matches!(e, ConnectorError::Expression(m) if m.contains("Gone")));
    }

    /// Fails with the given SQL numbers first, then answers.
    struct FlakyDriver {
        fail_with: std::sync::Mutex<Vec<i32>>,
        calls: std::sync::atomic::AtomicUsize,
        clears: std::sync::atomic::AtomicUsize,
    }
    impl SqlDriver for FlakyDriver {
        fn query(
            &self,
            _c: &SqlConfig,
            _cr: &Credential,
            _s: &str,
            _p: &[Value],
            _x: &CancellationToken,
            _m: Option<usize>,
        ) -> DriverResult<Table> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut f = self
                .fail_with
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if f.is_empty() {
                Ok(tbl(&["name"], vec![vec![Value::text("Sales")]]))
            } else {
                let n = f.remove(0);
                Err(retry::SqlFailure {
                    number: Some(n),
                    error: driver::classify_number(n, "scripted"),
                })
            }
        }
        fn clear_all_pools(&self) {
            self.clears
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn transient_sql_errors_are_retried_with_pool_clear_before_last_attempt() {
        use std::sync::atomic::Ordering::SeqCst;
        let d = Diagnostics::default();
        let drv = Arc::new(FlakyDriver {
            fail_with: std::sync::Mutex::new(vec![1205, 10054, 1205]),
            calls: Default::default(),
            clears: Default::default(),
        });
        let c = SqlServerConnector::new(drv.clone());
        assert_eq!(
            c.databases(&params(), &ctx(&d)).unwrap(),
            vec!["Sales".to_string()]
        );
        assert_eq!(drv.calls.load(SeqCst), 4);
        assert_eq!(drv.clears.load(SeqCst), 1);
        assert!(d.events().iter().any(
            |e| e.name == "RunWithRetry/Exception" && e.detail.contains("RetryWaitTimeMs=300")
        ));
        let drv2 = Arc::new(FlakyDriver {
            fail_with: std::sync::Mutex::new(vec![208]),
            calls: Default::default(),
            clears: Default::default(),
        });
        let c2 = SqlServerConnector::new(drv2.clone());
        assert!(c2.databases(&params(), &ctx(&d)).is_err());
        assert_eq!(
            drv2.calls.load(SeqCst),
            1,
            "non-retryable number fails at once"
        );
    }
}
