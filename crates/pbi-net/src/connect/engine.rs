//! Connector registry, connection manager, query dependency graph, evaluation
//! with caching, and the privacy firewall.
//!
//! Power BI reference architecture (docs/SPEC.md §3, §7): the desktop UI hosts
//! `Microsoft.Data.Mashup.MashupConnection`; evaluations run in separate
//! `Microsoft.Mashup.Container.NetFX45.exe` processes; connectors are M
//! functions (built-in modules in MashupEngine.dll or `.mez` extensions);
//! credentials/privacy are host services (`ICredentialService`,
//! `IFirewallService`); the firewall partitions a query graph
//! (`FirewallPlanGrouper`, `FirewallPlanAnnotator`…). This module reproduces
//! the same responsibilities in-process.

use crate::connect::credentials::{Credential, CredentialStore};
use crate::connect::diagnostics::Diagnostics;
use crate::connect::query::{QUERY_REF, QueryPlan, Step, run_local};
use crate::connect::sdk::*;
use crate::connect::value::Table;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::Mutex;

// ---------------------------------------------------------------- registry

#[derive(Default)]
pub struct Registry {
    connectors: BTreeMap<String, Arc<dyn Connector>>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("count", &self.connectors.len())
            .finish()
    }
}

impl Registry {
    pub fn register(&mut self, c: Arc<dyn Connector>) -> Result<()> {
        let info = c.info();
        if info.kind.trim().is_empty() {
            return Err(ConnectorError::Expression(
                "connector kind must not be empty".into(),
            ));
        }
        if self.connectors.contains_key(&info.kind) {
            return Err(ConnectorError::Expression(format!(
                "connector kind '{}' already registered",
                info.kind
            )));
        }
        self.connectors.insert(info.kind, c);
        Ok(())
    }
    pub fn get(&self, kind: &str) -> Result<Arc<dyn Connector>> {
        self.connectors
            .get(kind)
            .cloned()
            .ok_or_else(|| ConnectorError::Expression(format!("unknown data source kind '{kind}'")))
    }
    pub fn list(&self) -> Vec<ConnectorInfo> {
        self.connectors.values().map(|c| c.info()).collect()
    }
    /// Get Data search: case-insensitive match on name, kind or category.
    pub fn search(&self, text: &str) -> Vec<ConnectorInfo> {
        let t = text.to_lowercase();
        self.list()
            .into_iter()
            .filter(|i| {
                t.is_empty()
                    || i.publish.name.to_lowercase().contains(&t)
                    || i.kind.to_lowercase().contains(&t)
                    || i.publish.category.to_lowercase().contains(&t)
            })
            .collect()
    }
}

// ---------------------------------------------------------------- definitions (persisted)

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectionDef {
    pub id: String,
    pub kind: String,
    pub params: ConnectionParams,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum QuerySource {
    Connection {
        connection: String,
        item: Vec<String>,
    },
    Reference(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueryDef {
    pub name: String,
    pub source: QuerySource,
    pub plan: QueryPlan,
    /// "Enable load": loaded into the model on refresh.
    pub load: bool,
}

#[derive(Debug, Clone)]
pub struct EvalResult {
    pub table: Arc<Table>,
    pub folded_steps: usize,
    pub total_steps: usize,
    pub native_query: Option<String>,
    pub from_cache: bool,
}

/// Hook used to renew expiring OAuth credentials (wired to `oauth::refresh`).
pub type CredentialRefresher =
    Box<dyn Fn(&DataSourceRef, &Credential) -> Result<Credential> + Send + Sync>;

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("ignore_privacy", &self.ignore_privacy)
            .finish_non_exhaustive()
    }
}

pub struct Engine {
    pub registry: Registry,
    pub credentials: Arc<dyn CredentialStore>,
    pub privacy: Mutex<HashMap<DataSourceRef, PrivacyLevel>>,
    pub ignore_privacy: bool,
    pub connections: Mutex<Vec<ConnectionDef>>,
    pub queries: Mutex<Vec<QueryDef>>,
    pub diagnostics: Diagnostics,
    cache: Mutex<HashMap<String, Arc<Table>>>,
    pub refresher: Option<CredentialRefresher>,
    /// Count of source executions (used to verify request de-duplication).
    pub source_calls: std::sync::atomic::AtomicUsize,
}

impl Engine {
    pub fn new(registry: Registry, credentials: Arc<dyn CredentialStore>) -> Self {
        Engine {
            registry,
            credentials,
            privacy: Mutex::new(HashMap::new()),
            ignore_privacy: false,
            connections: Mutex::new(vec![]),
            queries: Mutex::new(vec![]),
            diagnostics: Diagnostics::default(),
            cache: Mutex::new(HashMap::new()),
            refresher: None,
            source_calls: Default::default(),
        }
    }

    pub fn add_connection(&self, c: ConnectionDef) -> Result<DataSourceRef> {
        let conn = self.registry.get(&c.kind)?;
        let r = conn.resource(&c.params)?;
        let mut cs = self
            .connections
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cs.retain(|x| x.id != c.id);
        cs.push(c);
        Ok(r)
    }

    pub fn connection(&self, id: &str) -> Result<ConnectionDef> {
        self.connections
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| ConnectorError::Expression(format!("unknown connection '{id}'")))
    }

    pub fn upsert_query(&self, q: QueryDef) -> Result<()> {
        let mut qs = self
            .queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        qs.retain(|x| x.name != q.name);
        qs.push(q);
        drop(qs);
        self.dependency_order(None).map(|_| ())
    }

    pub fn query(&self, name: &str) -> Result<QueryDef> {
        self.queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|q| q.name == name)
            .cloned()
            .ok_or_else(|| {
                ConnectorError::Expression(format!("The name '{name}' wasn't recognized."))
            })
    }

    pub fn set_privacy(&self, src: DataSourceRef, level: PrivacyLevel) {
        self.privacy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(src, level);
    }

    /// Credential for a source, renewing OAuth tokens that are about to expire.
    pub fn credential_for(
        &self,
        src: &DataSourceRef,
        kinds: &[AuthKind],
    ) -> Result<Option<Credential>> {
        match self.credentials.get(src) {
            Some(c) => {
                if c.needs_refresh(
                    crate::connect::oauth::now_unix(),
                    crate::connect::oauth::REFRESH_SKEW_SECS,
                ) {
                    if let Some(r) = &self.refresher {
                        let renewed = r(src, &c)?;
                        self.credentials.put(src, renewed.clone())?;
                        self.diagnostics
                            .trace("Credential/Refreshed", src.display());
                        return Ok(Some(renewed));
                    }
                    return Err(ConnectorError::Credential(format!(
                        "credentials for {} expired; sign in again",
                        src.display()
                    )));
                }
                Ok(Some(c))
            }
            None if kinds.contains(&AuthKind::Anonymous) => Ok(Some(Credential::Anonymous)),
            None => Err(ConnectorError::Credential(format!(
                "Please specify how to connect to {}",
                src.display()
            ))),
        }
    }

    fn deps_of(q: &QueryDef) -> Vec<String> {
        let mut d = vec![];
        if let QuerySource::Reference(r) = &q.source {
            d.push(r.clone());
        }
        for s in &q.plan.steps {
            match s {
                Step::MergeQuery { query, .. } | Step::AppendQuery(query) => d.push(query.clone()),
                _ => {}
            }
        }
        d
    }

    /// Topological order (dependencies first) for `roots` (or all queries).
    pub fn dependency_order(&self, roots: Option<&[String]>) -> Result<Vec<String>> {
        let qs: HashMap<String, QueryDef> = self
            .queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|q| (q.name.clone(), q.clone()))
            .collect();
        let mut order = vec![];
        let mut state: HashMap<String, u8> = HashMap::new(); // 1 visiting, 2 done
        fn visit(
            n: &str,
            qs: &HashMap<String, QueryDef>,
            st: &mut HashMap<String, u8>,
            out: &mut Vec<String>,
            path: &mut Vec<String>,
        ) -> Result<()> {
            match st.get(n) {
                Some(2) => return Ok(()),
                Some(1) => {
                    path.push(n.to_string());
                    return Err(ConnectorError::Expression(format!(
                        "A cyclic reference was encountered during evaluation: {}",
                        path.join(" -> ")
                    )));
                }
                _ => {}
            }
            let q = qs.get(n).ok_or_else(|| {
                ConnectorError::Expression(format!("The name '{n}' wasn't recognized."))
            })?;
            st.insert(n.to_string(), 1);
            path.push(n.to_string());
            for d in Engine::deps_of(q) {
                visit(&d, qs, st, out, path)?;
            }
            path.pop();
            st.insert(n.to_string(), 2);
            out.push(n.to_string());
            Ok(())
        }
        let names: Vec<String> = match roots {
            Some(r) => r.to_vec(),
            None => {
                let mut v: Vec<String> = qs.keys().cloned().collect();
                v.sort();
                v
            }
        };
        for n in names {
            visit(&n, &qs, &mut state, &mut order, &mut vec![])?;
        }
        Ok(order)
    }

    /// Data sources a query touches (directly or through references).
    pub fn sources_of(&self, name: &str) -> Result<HashSet<DataSourceRef>> {
        let mut out = HashSet::new();
        for n in self.dependency_order(Some(&[name.to_string()]))? {
            let q = self.query(&n)?;
            if let QuerySource::Connection { connection, .. } = &q.source {
                let c = self.connection(connection)?;
                out.insert(self.registry.get(&c.kind)?.resource(&c.params)?);
            }
        }
        Ok(out)
    }

    /// Privacy firewall: combining data from different sources requires known
    /// privacy levels, and Private data may not be combined with any other source.
    pub fn check_firewall(&self, name: &str) -> Result<()> {
        if self.ignore_privacy {
            return Ok(());
        }
        let sources = self.sources_of(name)?;
        if sources.len() < 2 {
            return Ok(());
        }
        let levels = self
            .privacy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for s in &sources {
            match levels.get(s).copied().unwrap_or(PrivacyLevel::None) {
                PrivacyLevel::None => {
                    return Err(ConnectorError::Firewall(format!(
                        "Information is needed about data privacy for {}. Set its privacy level to combine it with other sources.",
                        s.display()
                    )));
                }
                PrivacyLevel::Private => {
                    return Err(ConnectorError::Firewall(format!(
                        "Query '{name}' references other queries or steps, so it may not directly access a data source. {} is Private and cannot be combined with other sources.",
                        s.display()
                    )));
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn clear_cache(&self) {
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    fn cache_key(&self, q: &QueryDef, limit: Option<usize>) -> String {
        format!(
            "{}|{:?}|{}|{:?}",
            q.name,
            q.source,
            serde_json::to_string(&q.plan).unwrap_or_default(),
            limit
        )
    }

    /// Evaluate a query (full or preview). Results are cached until `clear_cache`
    /// (refresh), so several queries referencing the same base query share one
    /// source request within a refresh.
    pub fn evaluate(
        &self,
        name: &str,
        limit: Option<usize>,
        cancel: &CancellationToken,
    ) -> Result<EvalResult> {
        self.check_firewall(name)?;
        self.evaluate_inner(name, limit, cancel, &mut vec![])
    }

    fn evaluate_inner(
        &self,
        name: &str,
        limit: Option<usize>,
        cancel: &CancellationToken,
        stack: &mut Vec<String>,
    ) -> Result<EvalResult> {
        cancel.check()?;
        if stack.iter().any(|s| s == name) {
            return Err(ConnectorError::Expression(format!(
                "A cyclic reference was encountered during evaluation: {} -> {name}",
                stack.join(" -> ")
            )));
        }
        let q = self.query(name)?;
        let key = self.cache_key(&q, limit);
        if let Some(t) = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
            .cloned()
        {
            self.diagnostics.trace("Cache/Hit", name);
            return Ok(EvalResult {
                table: t,
                folded_steps: 0,
                total_steps: q.plan.steps.len(),
                native_query: None,
                from_cache: true,
            });
        }
        stack.push(name.to_string());
        let result = self.evaluate_uncached(&q, limit, cancel, stack);
        stack.pop();
        let r = result?;
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, r.table.clone());
        Ok(r)
    }

    fn evaluate_uncached(
        &self,
        q: &QueryDef,
        limit: Option<usize>,
        cancel: &CancellationToken,
        stack: &mut Vec<String>,
    ) -> Result<EvalResult> {
        let start = std::time::Instant::now();
        let stack_cell = std::cell::RefCell::new(std::mem::take(stack));
        let out = (|| {
            let (base, folded, native, conn_ctx) = match &q.source {
                QuerySource::Reference(r) => {
                    let t = self.evaluate_inner(r, None, cancel, &mut stack_cell.borrow_mut())?;
                    ((*t.table).clone(), 0usize, None, None)
                }
                QuerySource::Connection { connection, item } => {
                    let c = self.connection(connection)?;
                    let connector = self.registry.get(&c.kind)?;
                    let src = connector.resource(&c.params)?;
                    let info = connector.info();
                    let cred = self.credential_for(&src, &info.auth_kinds)?;
                    let ctx = Context {
                        credential: cred.clone(),
                        cancel: cancel.clone(),
                        diagnostics: &self.diagnostics,
                    };
                    // Only bound the source when every step will fold or there are no steps.
                    let req = ExecRequest {
                        item: item.clone(),
                        plan: q.plan.clone(),
                        row_limit: limit,
                    };
                    self.source_calls
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let out = connector.execute(&c.params, &req, &ctx)?;
                    (
                        out.table,
                        out.folded_steps,
                        out.native_query,
                        Some((connector, c, cred)),
                    )
                }
            };
            let rest = q.plan.suffix(folded);
            let resolve = |key: &[String]| -> Result<Table> {
                if key.first().map(|s| s.as_str()) == Some(QUERY_REF) {
                    let name = key.get(1).cloned().unwrap_or_default();
                    return Ok((*self
                        .evaluate_inner(&name, None, cancel, &mut stack_cell.borrow_mut())?
                        .table)
                        .clone());
                }
                let (connector, c, cred) = conn_ctx
                    .as_ref()
                    .ok_or_else(|| ConnectorError::Expression("join needs a source".into()))?;
                let ctx = Context {
                    credential: cred.clone(),
                    cancel: cancel.clone(),
                    diagnostics: &self.diagnostics,
                };
                Ok(connector
                    .execute(
                        &c.params,
                        &ExecRequest {
                            item: key.to_vec(),
                            plan: QueryPlan::new(),
                            row_limit: None,
                        },
                        &ctx,
                    )?
                    .table)
            };
            let mut table = run_local(base, &rest, &resolve)?;
            if let Some(l) = limit {
                table.rows.truncate(l);
            }
            Ok(EvalResult {
                table: Arc::new(table),
                folded_steps: folded,
                total_steps: q.plan.steps.len(),
                native_query: native,
                from_cache: false,
            })
        })();
        *stack = stack_cell.into_inner();
        if let Ok(r) = &out {
            self.diagnostics.trace(
                "Evaluate/Done",
                format!(
                    "{} rows={} folded={}/{} {} ms",
                    q.name,
                    r.table.row_count(),
                    r.folded_steps,
                    r.total_steps,
                    start.elapsed().as_millis()
                ),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::connectors::SampleConnector;
    use crate::connect::credentials::MemoryCredentialStore;
    use crate::connect::query::{Agg, AggFn, BinOp, Expr, JoinKind};
    use crate::connect::value::Value;

    pub fn engine() -> Engine {
        let mut r = Registry::default();
        r.register(Arc::new(SampleConnector)).unwrap();
        let e = Engine::new(r, Arc::new(MemoryCredentialStore::default()));
        e.add_connection(ConnectionDef {
            id: "s".into(),
            kind: "Sample".into(),
            params: Default::default(),
        })
        .unwrap();
        e
    }

    #[test]
    fn registry_rejects_duplicates_and_searches() {
        let mut r = Registry::default();
        r.register(Arc::new(SampleConnector)).unwrap();
        assert!(r.register(Arc::new(SampleConnector)).is_err());
        assert_eq!(r.search("sample").len(), 1);
        assert_eq!(r.search("zzz").len(), 0);
    }

    #[test]
    fn references_share_one_source_call_and_cycles_fail() {
        let e = engine();
        e.upsert_query(QueryDef {
            name: "Base".into(),
            source: QuerySource::Connection {
                connection: "s".into(),
                item: vec!["Sales".into()],
            },
            plan: QueryPlan::new(),
            load: false,
        })
        .unwrap();
        e.upsert_query(QueryDef {
            name: "ByRegion".into(),
            source: QuerySource::Reference("Base".into()),
            plan: QueryPlan::new().then(Step::Group(
                vec!["Region".into()],
                vec![Agg {
                    name: "Qty".into(),
                    func: AggFn::Sum,
                    column: Some("Quantity".into()),
                }],
            )),
            load: true,
        })
        .unwrap();
        e.upsert_query(QueryDef {
            name: "Big".into(),
            source: QuerySource::Reference("Base".into()),
            plan: QueryPlan::new().then(Step::Filter(Expr::bin(
                Expr::col("Quantity"),
                BinOp::Ge,
                Expr::lit(Value::Int64(8)),
            ))),
            load: true,
        })
        .unwrap();
        let c = CancellationToken::new();
        assert_eq!(
            e.evaluate("ByRegion", None, &c).unwrap().table.row_count(),
            5
        );
        assert!(e.evaluate("Big", None, &c).unwrap().table.row_count() > 0);
        assert_eq!(
            e.source_calls.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "Base evaluated once for both references"
        );
        assert_eq!(
            e.dependency_order(Some(&["Big".into()])).unwrap(),
            vec!["Base", "Big"]
        );
        let bad = QueryDef {
            name: "Base".into(),
            source: QuerySource::Reference("Big".into()),
            plan: QueryPlan::new(),
            load: false,
        };
        assert!(e.upsert_query(bad).is_err());
    }

    #[test]
    fn merge_across_queries_and_cancellation() {
        let e = engine();
        e.upsert_query(QueryDef {
            name: "Regions".into(),
            source: QuerySource::Connection {
                connection: "s".into(),
                item: vec!["Regions".into()],
            },
            plan: QueryPlan::new(),
            load: false,
        })
        .unwrap();
        e.upsert_query(QueryDef {
            name: "SalesX".into(),
            source: QuerySource::Connection {
                connection: "s".into(),
                item: vec!["Sales".into()],
            },
            plan: QueryPlan::new().then(Step::MergeQuery {
                query: "Regions".into(),
                left_keys: vec!["Region".into()],
                right_keys: vec!["Region".into()],
                kind: JoinKind::LeftOuter,
                prefix: "R.".into(),
            }),
            load: true,
        })
        .unwrap();
        let t = e
            .evaluate("SalesX", Some(10), &CancellationToken::new())
            .unwrap()
            .table;
        assert_eq!(t.row_count(), 10);
        assert!(t.schema.index_of("R.Code").is_some());
        let c = CancellationToken::new();
        c.cancel();
        e.clear_cache();
        assert_eq!(
            e.evaluate("SalesX", None, &c).unwrap_err(),
            ConnectorError::Cancelled
        );
    }

    #[test]
    fn credential_required_and_expired_tokens() {
        let e = engine();
        let src = DataSourceRef::new("Web", "https://x/");
        assert!(matches!(
            e.credential_for(&src, &[AuthKind::Key]),
            Err(ConnectorError::Credential(_))
        ));
        e.credentials
            .put(
                &src,
                Credential::OAuth {
                    access_token: "old".into(),
                    refresh_token: Some("r".into()),
                    expires_at_unix: Some(0),
                },
            )
            .unwrap();
        assert!(matches!(
            e.credential_for(&src, &[AuthKind::OAuth]),
            Err(ConnectorError::Credential(_))
        ));
        let mut e = e;
        e.refresher = Some(Box::new(|_, _| {
            Ok(Credential::OAuth {
                access_token: "new".into(),
                refresh_token: Some("r".into()),
                expires_at_unix: Some(i64::MAX / 2),
            })
        }));
        assert!(
            matches!(e.credential_for(&src, &[AuthKind::OAuth]).unwrap(), Some(Credential::OAuth { access_token, .. }) if access_token == "new")
        );
    }
}
