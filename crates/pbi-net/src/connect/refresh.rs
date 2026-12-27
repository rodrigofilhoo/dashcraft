//! Import pipeline, semantic-model stand-in and refresh engine.
//!
//! Power BI reference (docs/SPEC.md §9-10): every loaded query becomes a
//! table whose partition carries the M expression (`"source": {"type": "m",
//! "expression": …}` in TMSL/TMDL); refresh is a TMSL `refresh` command sent
//! to the local Analysis Services engine, which calls back into the Mashup
//! engine (`Microsoft.AnalysisServices.MInterop.dll`) to evaluate each
//! partition and encodes the rows into VertiPaq. Here the model is an
//! in-memory table store with the same partition/refresh semantics.

use crate::connect::engine::Engine;
use crate::connect::query::{BinOp, Expr, Step};
use crate::connect::sdk::{CancellationToken, ConnectorError, Result};
use crate::connect::value::{DataType, Schema, Table, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageMode {
    Import,
    DirectQuery,
}

/// A partition of a model table. Incremental refresh = several Import
/// partitions over one query, each restricted to a date range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Partition {
    pub name: String,
    pub query: String,
    pub mode: StorageMode,
    /// Optional `[column] >= start and [column] < end` filter (RangeStart/RangeEnd).
    pub range: Option<(String, Value, Value)>,
}

#[derive(Debug, Clone, Default)]
pub struct ModelTable {
    pub schema: Schema,
    pub partitions: Vec<Partition>,
    pub data: BTreeMap<String, Arc<Table>>, // partition name -> rows
    pub refreshed_at: Option<chrono::NaiveDateTime>,
}

impl ModelTable {
    pub fn row_count(&self) -> usize {
        self.data.values().map(|t| t.row_count()).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SchemaChange {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub type_changed: Vec<(String, DataType, DataType)>,
}

impl SchemaChange {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.type_changed.is_empty()
    }
}

pub fn diff_schema(old: &Schema, new: &Schema) -> SchemaChange {
    let added = new
        .columns
        .iter()
        .filter(|c| old.index_of(&c.name).is_none())
        .map(|c| c.name.clone())
        .collect();
    let removed = old
        .columns
        .iter()
        .filter(|c| new.index_of(&c.name).is_none())
        .map(|c| c.name.clone())
        .collect();
    let type_changed = new
        .columns
        .iter()
        .filter_map(|c| old.index_of(&c.name).map(|i| (c, &old.columns[i])))
        .filter(|(n, o)| {
            n.data_type != o.data_type
                && o.data_type != DataType::Any
                && n.data_type != DataType::Any
        })
        .map(|(n, o)| (n.name.clone(), o.data_type, n.data_type))
        .collect();
    SchemaChange {
        added,
        removed,
        type_changed,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TableRefreshResult {
    pub table: String,
    pub partitions: usize,
    pub rows: usize,
    pub millis: u128,
    pub schema_change: Option<SchemaChange>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitMode {
    /// All tables commit together or none do (one refresh transaction).
    Transactional,
    /// Successful tables commit even if others fail.
    BestEffort,
}

#[derive(Debug, Default)]
pub struct Model {
    pub tables: Mutex<BTreeMap<String, ModelTable>>,
}

impl Model {
    /// Create (or replace) a model table with a single partition for `query`.
    pub fn add_table(&self, name: &str, query: &str, mode: StorageMode) {
        self.tables
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                name.into(),
                ModelTable {
                    partitions: vec![Partition {
                        name: format!("{name}-p0"),
                        query: query.into(),
                        mode,
                        range: None,
                    }],
                    ..Default::default()
                },
            );
    }
    /// Incremental refresh policy: one partition per [start, end) date window.
    pub fn add_incremental_table(
        &self,
        name: &str,
        query: &str,
        column: &str,
        windows: &[(chrono::NaiveDate, chrono::NaiveDate)],
    ) {
        let partitions = windows
            .iter()
            .map(|(s, e)| Partition {
                name: format!("{name}-{s}"),
                query: query.into(),
                mode: StorageMode::Import,
                range: Some((column.into(), Value::Date(*s), Value::Date(*e))),
            })
            .collect();
        self.tables
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                name.into(),
                ModelTable {
                    partitions,
                    ..Default::default()
                },
            );
    }
    pub fn table(&self, name: &str) -> Option<ModelTable> {
        self.tables
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(name)
            .cloned()
    }
    /// All rows of a table across partitions.
    pub fn rows(&self, name: &str) -> Option<Table> {
        let t = self.table(name)?;
        let mut out = Table::new(t.schema.clone(), vec![]);
        for p in t.data.values() {
            out.rows.extend(p.rows.iter().cloned());
        }
        Some(out)
    }
}

#[derive(Debug, Clone)]
pub struct RefreshOptions {
    pub max_parallel: usize,
    pub commit: CommitMode,
    /// Only these partitions (by name); None = all Import partitions.
    pub partitions: Option<Vec<String>>,
}

impl Default for RefreshOptions {
    fn default() -> Self {
        // Power BI Desktop's "maximum number of simultaneous evaluations" defaults
        // to the number of logical processors (documented Options setting).
        RefreshOptions {
            max_parallel: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4),
            commit: CommitMode::Transactional,
            partitions: None,
        }
    }
}

fn evaluate_partition(engine: &Engine, p: &Partition, cancel: &CancellationToken) -> Result<Table> {
    match &p.range {
        None => Ok((*engine.evaluate(&p.query, None, cancel)?.table).clone()),
        Some((col, start, end)) => {
            // Append the range filter to the query's plan so it folds to the source when possible.
            let mut q = engine.query(&p.query)?;
            q.name = format!("{}#{}", p.query, p.name);
            q.load = false;
            q.plan.steps.push(Step::Filter(Expr::bin(
                Expr::bin(Expr::col(col), BinOp::Ge, Expr::lit(start.clone())),
                BinOp::And,
                Expr::bin(Expr::col(col), BinOp::Lt, Expr::lit(end.clone())),
            )));
            let name = q.name.clone();
            engine
                .queries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain(|x| x.name != name);
            engine
                .queries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(q);
            let r = engine
                .evaluate(&name, None, cancel)
                .map(|r| (*r.table).clone());
            engine
                .queries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain(|x| x.name != name);
            r
        }
    }
}

/// Refresh model tables. Clears the evaluation cache first (new refresh
/// session), evaluates partitions in parallel (bounded), detects schema
/// changes, then commits according to `CommitMode`.
pub fn refresh(
    engine: &Engine,
    model: &Model,
    tables: &[String],
    opts: &RefreshOptions,
    cancel: &CancellationToken,
) -> Vec<TableRefreshResult> {
    engine.clear_cache();
    let snapshot = model
        .tables
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    // Work list: (table, partition)
    let mut work: Vec<(String, Partition)> = vec![];
    for t in tables {
        if let Some(mt) = snapshot.get(t) {
            for p in &mt.partitions {
                if p.mode == StorageMode::Import
                    && opts
                        .partitions
                        .as_ref()
                        .map(|ps| ps.contains(&p.name))
                        .unwrap_or(true)
                {
                    work.push((t.clone(), p.clone()));
                }
            }
        }
    }
    type PartitionResult = (String, String, Result<Table>, u128);
    let results: Mutex<Vec<PartitionResult>> = Mutex::new(vec![]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..opts.max_parallel.max(1).min(work.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some((t, p)) = work.get(i) else { break };
                    let start = Instant::now();
                    let r = if cancel.is_cancelled() {
                        Err(ConnectorError::Cancelled)
                    } else {
                        evaluate_partition(engine, p, cancel)
                    };
                    results
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push((t.clone(), p.name.clone(), r, start.elapsed().as_millis()));
                }
            });
        }
    });
    let results = results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut per_table: BTreeMap<String, TableRefreshResult> = BTreeMap::new();
    let mut staged: BTreeMap<String, ModelTable> = BTreeMap::new();
    for t in tables {
        if let Some(mt) = snapshot.get(t) {
            staged.insert(t.clone(), mt.clone());
            per_table.insert(
                t.clone(),
                TableRefreshResult {
                    table: t.clone(),
                    partitions: 0,
                    rows: 0,
                    millis: 0,
                    schema_change: None,
                    error: None,
                },
            );
        } else {
            per_table.insert(
                t.clone(),
                TableRefreshResult {
                    table: t.clone(),
                    partitions: 0,
                    rows: 0,
                    millis: 0,
                    schema_change: None,
                    error: Some(format!("table '{t}' is not in the model")),
                },
            );
        }
    }
    for (t, pname, r, ms) in results {
        let Some(entry) = per_table.get_mut(&t) else {
            continue;
        };
        entry.millis = entry.millis.max(ms);
        match r {
            Ok(table) => {
                let Some(mt) = staged.get_mut(&t) else {
                    continue;
                };
                if !mt.schema.columns.is_empty() {
                    let ch = diff_schema(&mt.schema, &table.schema);
                    if !ch.is_empty() {
                        entry.schema_change = Some(ch);
                    }
                }
                mt.schema = table.schema.clone();
                entry.partitions += 1;
                mt.data.insert(pname, Arc::new(table));
            }
            Err(e) => {
                entry.error = Some(format!("{}: {e}", e.reason()));
            }
        }
    }
    for (t, mt) in staged.iter_mut() {
        if let Some(entry) = per_table.get_mut(t) {
            entry.rows = mt.row_count();
        }
        mt.refreshed_at = Some(chrono::Local::now().naive_local());
    }
    let any_error = per_table.values().any(|r| r.error.is_some());
    let mut live = model
        .tables
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (t, mt) in staged {
        let failed = per_table[&t].error.is_some();
        let commit = match opts.commit {
            CommitMode::Transactional => !any_error,
            CommitMode::BestEffort => !failed,
        };
        if commit {
            live.insert(t, mt);
        }
    }
    if any_error && opts.commit == CommitMode::Transactional {
        for r in per_table.values_mut() {
            if r.error.is_none() {
                r.error = Some("rolled back: another table failed in the same refresh".into());
            }
        }
    }
    engine.diagnostics.trace(
        "Refresh/Done",
        format!("tables={} errors={}", per_table.len(), any_error),
    );
    per_table.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::connectors::SampleConnector;
    use crate::connect::credentials::MemoryCredentialStore;
    use crate::connect::engine::*;
    use crate::connect::query::QueryPlan;
    use crate::connect::value::Column;
    use chrono::NaiveDate;

    fn setup() -> (Engine, Model) {
        let mut r = Registry::default();
        r.register(Arc::new(SampleConnector)).unwrap();
        let e = Engine::new(r, Arc::new(MemoryCredentialStore::default()));
        e.add_connection(ConnectionDef {
            id: "s".into(),
            kind: "Sample".into(),
            params: Default::default(),
        })
        .unwrap();
        e.upsert_query(QueryDef {
            name: "Sales".into(),
            source: QuerySource::Connection {
                connection: "s".into(),
                item: vec!["Sales".into()],
            },
            plan: QueryPlan::new(),
            load: true,
        })
        .unwrap();
        e.upsert_query(QueryDef {
            name: "Broken".into(),
            source: QuerySource::Connection {
                connection: "s".into(),
                item: vec!["Nope".into()],
            },
            plan: QueryPlan::new(),
            load: true,
        })
        .unwrap();
        let m = Model::default();
        m.add_table("Sales", "Sales", StorageMode::Import);
        m.add_table("Broken", "Broken", StorageMode::Import);
        (e, m)
    }

    #[test]
    fn import_refresh_and_repeat() {
        let (e, m) = setup();
        let r = refresh(
            &e,
            &m,
            &["Sales".into()],
            &RefreshOptions::default(),
            &CancellationToken::new(),
        );
        assert_eq!(r[0].rows, 500);
        assert!(r[0].error.is_none());
        let r2 = refresh(
            &e,
            &m,
            &["Sales".into()],
            &RefreshOptions::default(),
            &CancellationToken::new(),
        );
        assert_eq!(r2[0].rows, 500);
        assert!(r2[0].schema_change.is_none());
        assert_eq!(
            e.source_calls.load(std::sync::atomic::Ordering::Relaxed),
            2,
            "cache cleared between refreshes"
        );
    }

    #[test]
    fn transactional_rollback_vs_best_effort() {
        let (e, m) = setup();
        let r = refresh(
            &e,
            &m,
            &["Sales".into(), "Broken".into()],
            &RefreshOptions::default(),
            &CancellationToken::new(),
        );
        assert!(r.iter().all(|x| x.error.is_some()));
        assert_eq!(m.table("Sales").unwrap().row_count(), 0, "rolled back");
        let opts = RefreshOptions {
            commit: CommitMode::BestEffort,
            ..Default::default()
        };
        let r = refresh(
            &e,
            &m,
            &["Sales".into(), "Broken".into()],
            &opts,
            &CancellationToken::new(),
        );
        assert!(
            r.iter()
                .find(|x| x.table == "Sales")
                .unwrap()
                .error
                .is_none()
        );
        assert_eq!(m.table("Sales").unwrap().row_count(), 500);
    }

    #[test]
    fn incremental_partitions_and_schema_change() {
        let (e, m) = setup();
        let d = |mo| NaiveDate::from_ymd_opt(2024, mo, 1).unwrap();
        m.add_incremental_table(
            "SalesInc",
            "Sales",
            "OrderDate",
            &[
                (d(1), d(7)),
                (d(7), NaiveDate::from_ymd_opt(2025, 1, 1).unwrap()),
            ],
        );
        let r = refresh(
            &e,
            &m,
            &["SalesInc".into()],
            &RefreshOptions::default(),
            &CancellationToken::new(),
        );
        assert_eq!(r[0].partitions, 2);
        assert_eq!(r[0].rows, 500);
        // refresh only the latest partition
        let opts = RefreshOptions {
            partitions: Some(vec![format!("SalesInc-{}", d(7))]),
            ..Default::default()
        };
        let r = refresh(
            &e,
            &m,
            &["SalesInc".into()],
            &opts,
            &CancellationToken::new(),
        );
        assert_eq!(r[0].partitions, 1);
        assert_eq!(r[0].rows, 500);
        let old = Schema::new(vec![
            Column::new("a", DataType::Text),
            Column::new("b", DataType::Int64),
        ]);
        let new = Schema::new(vec![
            Column::new("b", DataType::Text),
            Column::new("c", DataType::Date),
        ]);
        let ch = diff_schema(&old, &new);
        assert_eq!(ch.added, vec!["c"]);
        assert_eq!(ch.removed, vec!["a"]);
        assert_eq!(
            ch.type_changed,
            vec![("b".to_string(), DataType::Int64, DataType::Text)]
        );
    }

    #[test]
    fn cancelled_refresh_keeps_old_data() {
        let (e, m) = setup();
        refresh(
            &e,
            &m,
            &["Sales".into()],
            &RefreshOptions::default(),
            &CancellationToken::new(),
        );
        let c = CancellationToken::new();
        c.cancel();
        let r = refresh(&e, &m, &["Sales".into()], &RefreshOptions::default(), &c);
        assert!(r[0].error.as_deref().unwrap().contains("Cancelled"));
        assert_eq!(m.table("Sales").unwrap().row_count(), 500);
    }
}
