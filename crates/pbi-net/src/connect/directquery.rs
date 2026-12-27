//! DirectQuery abstraction for sources that fold.
//!
//! In Power BI, a visual's DAX query is translated by the Analysis Services
//! engine into a "semantic query" that the Mashup engine folds into native SQL
//! (types such as `SqlViewDirectQueryCapabilities`, `SqlQueryGenerator` are
//! present in MashupEngine.dll). A DirectQuery table must fold completely;
//! otherwise Power BI reports "This step results in a query that is not
//! supported in DirectQuery mode". Here: a visual query (group-by columns,
//! aggregates, filters, sort, top-N) becomes a `QueryPlan` appended to the
//! table's query; the connector must fold every step. Results are cached per
//! distinct query and concurrent source queries are bounded.

use crate::connect::engine::{Engine, QuerySource};
use crate::connect::query::{Agg, BinOp, Expr, QueryPlan, Step};
use crate::connect::sdk::*;
use crate::connect::value::Table;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Power BI Desktop option "Maximum connections per data source" (DirectQuery) default.
pub const DEFAULT_MAX_CONNECTIONS: usize = 10;
pub const DEFAULT_CACHE_TTL: Duration = Duration::from_secs(300);
/// Power BI caps DirectQuery intermediate results at 1,000,000 rows (documented limit).
pub const MAX_INTERMEDIATE_ROWS: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct VisualQuery {
    pub group_by: Vec<String>,
    pub measures: Vec<Agg>,
    pub filters: Vec<Expr>,
    pub order_by: Vec<(String, bool)>,
    pub top: Option<usize>,
}

impl VisualQuery {
    pub fn to_plan(&self) -> QueryPlan {
        let mut p = QueryPlan::new();
        if let Some(f) = self
            .filters
            .iter()
            .cloned()
            .reduce(|a, b| Expr::bin(a, BinOp::And, b))
        {
            p = p.then(Step::Filter(f));
        }
        if !self.group_by.is_empty() || !self.measures.is_empty() {
            p = p.then(Step::Group(self.group_by.clone(), self.measures.clone()));
        }
        if !self.order_by.is_empty() {
            p = p.then(Step::Sort(self.order_by.clone()));
        }
        p.then(Step::Take(self.top.unwrap_or(MAX_INTERMEDIATE_ROWS + 1)))
    }
}

#[derive(Debug)]
struct Semaphore {
    count: Mutex<usize>,
    cv: Condvar,
}

impl Semaphore {
    fn acquire(&self, cancel: &CancellationToken) -> Result<()> {
        let mut c = self
            .count
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *c == 0 {
            cancel.check()?;
            c = self
                .cv
                .wait_timeout(c, Duration::from_millis(50))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        *c -= 1;
        Ok(())
    }
    fn release(&self) {
        *self
            .count
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
        self.cv.notify_one();
    }
}

#[derive(Debug, Clone)]
pub struct DqResult {
    pub table: Arc<Table>,
    pub native_query: Option<String>,
    pub from_cache: bool,
}

#[derive(Debug)]
pub struct DirectQuery {
    sem: Semaphore,
    cache: Mutex<HashMap<String, (Instant, DqResult)>>,
    pub ttl: Duration,
}

impl Default for DirectQuery {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CONNECTIONS)
    }
}

impl DirectQuery {
    pub fn new(max_connections: usize) -> Self {
        DirectQuery {
            sem: Semaphore {
                count: Mutex::new(max_connections.max(1)),
                cv: Condvar::new(),
            },
            cache: Mutex::new(HashMap::new()),
            ttl: DEFAULT_CACHE_TTL,
        }
    }

    pub fn invalidate(&self) {
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// Run a visual query against a DirectQuery table backed by `query_name`.
    pub fn run(
        &self,
        engine: &Engine,
        query_name: &str,
        vq: &VisualQuery,
        cancel: &CancellationToken,
    ) -> Result<DqResult> {
        let q = engine.query(query_name)?;
        let QuerySource::Connection { connection, item } = &q.source else {
            return Err(ConnectorError::NotSupported(
                "DirectQuery requires a query that reads a source directly".into(),
            ));
        };
        let c = engine.connection(connection)?;
        let connector = engine.registry.get(&c.kind)?;
        let info = connector.info();
        if !info.capabilities.direct_query {
            return Err(ConnectorError::NotSupported(format!(
                "{} does not support DirectQuery; use Import",
                info.publish.name
            )));
        }
        let mut plan = q.plan.clone();
        plan.steps.extend(vq.to_plan().steps);
        let key = format!(
            "{}|{}",
            query_name,
            serde_json::to_string(&plan).unwrap_or_default()
        );
        if let Some((at, r)) = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
            && at.elapsed() < self.ttl
        {
            return Ok(DqResult {
                from_cache: true,
                ..r.clone()
            });
        }
        let src = connector.resource(&c.params)?;
        let cred = engine.credential_for(&src, &info.auth_kinds)?;
        self.sem.acquire(cancel)?;
        let ctx = Context {
            credential: cred,
            cancel: cancel.clone(),
            diagnostics: &engine.diagnostics,
        };
        let out = connector.execute(
            &c.params,
            &ExecRequest {
                item: item.clone(),
                plan: plan.clone(),
                row_limit: None,
            },
            &ctx,
        );
        self.sem.release();
        let out = out?;
        if out.folded_steps < plan.steps.len() {
            return Err(ConnectorError::NotSupported(format!(
                "This step results in a query that is not supported in DirectQuery mode (folded {} of {} steps)",
                out.folded_steps,
                plan.steps.len()
            )));
        }
        if out.table.row_count() > MAX_INTERMEDIATE_ROWS {
            return Err(ConnectorError::DataSource(format!(
                "The resultset of a query to external data source has exceeded the maximum allowed size of '{MAX_INTERMEDIATE_ROWS}' rows."
            )));
        }
        let r = DqResult {
            table: Arc::new(out.table),
            native_query: out.native_query,
            from_cache: false,
        };
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, (Instant::now(), r.clone()));
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::connectors::SampleConnector;
    use crate::connect::connectors::sql::{
        Q_COLUMNS, Q_PRIMARY_KEY, ScriptedDriver, SqlServerConnector,
    };
    use crate::connect::credentials::{Credential, MemoryCredentialStore};
    use crate::connect::engine::*;
    use crate::connect::query::AggFn;
    use crate::connect::value::{Column, DataType, Schema, Value};

    fn t(cols: &[&str], rows: Vec<Vec<Value>>) -> Table {
        Table::new(
            Schema::new(
                cols.iter()
                    .map(|c| Column::new(*c, DataType::Any))
                    .collect(),
            ),
            rows,
        )
    }

    fn setup() -> (Engine, Arc<ScriptedDriver>) {
        let drv = Arc::new(ScriptedDriver {
            responses: vec![
                (
                    Q_COLUMNS.into(),
                    t(
                        &["n", "t", "x"],
                        vec![
                            vec![
                                Value::text("Region"),
                                Value::text("nvarchar"),
                                Value::Logical(true),
                            ],
                            vec![
                                Value::text("Amount"),
                                Value::text("decimal"),
                                Value::Logical(true),
                            ],
                        ],
                    ),
                ),
                (Q_PRIMARY_KEY.into(), t(&["n"], vec![])),
                (
                    "select".into(),
                    t(
                        &["Region", "Total"],
                        vec![vec![Value::text("Sul"), Value::Decimal("10".into())]],
                    ),
                ),
            ],
            log: Default::default(),
        });
        let mut r = Registry::default();
        r.register(Arc::new(SqlServerConnector::new(drv.clone())))
            .unwrap();
        r.register(Arc::new(SampleConnector)).unwrap();
        let e = Engine::new(r, Arc::new(MemoryCredentialStore::default()));
        let params: ConnectionParams = [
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
                    username: "u".into(),
                    password: "p".into(),
                },
            )
            .unwrap();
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
        e.add_connection(ConnectionDef {
            id: "s".into(),
            kind: "Sample".into(),
            params: Default::default(),
        })
        .unwrap();
        e.upsert_query(QueryDef {
            name: "SampleSales".into(),
            source: QuerySource::Connection {
                connection: "s".into(),
                item: vec!["Sales".into()],
            },
            plan: QueryPlan::new(),
            load: true,
        })
        .unwrap();
        (e, drv)
    }

    #[test]
    fn visual_query_folds_to_one_statement_and_caches() {
        let (e, drv) = setup();
        let dq = DirectQuery::default();
        let vq = VisualQuery {
            group_by: vec!["Region".into()],
            measures: vec![Agg {
                name: "Total".into(),
                func: AggFn::Sum,
                column: Some("Amount".into()),
            }],
            filters: vec![Expr::bin(
                Expr::col("Region"),
                BinOp::Ne,
                Expr::lit(Value::text("Norte")),
            )],
            order_by: vec![("Total".into(), false)],
            top: Some(10),
        };
        let r = dq
            .run(&e, "Orders", &vq, &CancellationToken::new())
            .unwrap();
        let sql = r.native_query.unwrap();
        assert!(
            sql.contains("group by") && sql.contains("sum(") && sql.contains("top 10"),
            "{sql}"
        );
        let n = drv
            .log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len();
        let again = dq
            .run(&e, "Orders", &vq, &CancellationToken::new())
            .unwrap();
        assert!(again.from_cache);
        assert_eq!(
            drv.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len(),
            n,
            "served from cache"
        );
    }

    #[test]
    fn non_folding_source_is_rejected() {
        let (e, _) = setup();
        let r = DirectQuery::default().run(
            &e,
            "SampleSales",
            &VisualQuery::default(),
            &CancellationToken::new(),
        );
        assert!(matches!(r, Err(ConnectorError::NotSupported(_))));
    }
}
