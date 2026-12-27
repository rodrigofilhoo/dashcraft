//! Shared connector SDK: the contract every connector implements.
//!
//! Mirrors the separation observed in Power BI (see docs/SPEC.md §3):
//! * a *data source kind* declaration (Power Query extensions declare
//!   `Type`, `MakeResourcePath`/`ParseResourcePath`, `TestConnection`,
//!   `Authentication` and a `Publish` record — verified in GoogleSheets.pq);
//! * a source function that returns a *navigation table* (name / key / data /
//!   item kind / is-leaf columns — `Table.ToNavigationTable` metadata);
//! * shared services the host provides (credentials, HTTP with retry,
//!   cancellation, diagnostics) — never re-implemented per connector.

use crate::connect::query::QueryPlan;
use crate::connect::value::{Schema, Table};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- errors

/// Normalized error categories, named after the Power Query error reasons the
/// engine raises (`DataSource.Error`, `DataFormat.Error`, `Expression.Error`,
/// credential errors surfaced as `DataSource.Error` with a credential payload).
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize, Deserialize)]
pub enum ConnectorError {
    #[error("DataSource.Error: {0}")]
    DataSource(String),
    #[error("Credentials are required or invalid for {0}")]
    Credential(String),
    #[error("Expression.Error: {0}")]
    Expression(String),
    #[error("DataFormat.Error: {0}")]
    DataFormat(String),
    #[error("Privacy (Formula.Firewall): {0}")]
    Firewall(String),
    #[error("The operation was cancelled")]
    Cancelled,
    #[error("Timeout: {0}")]
    Timeout(String),
    #[error("Transient: {0}")]
    Transient(String),
    #[error("Not supported: {0}")]
    NotSupported(String),
}

impl ConnectorError {
    pub fn reason(&self) -> &'static str {
        match self {
            ConnectorError::DataSource(_)
            | ConnectorError::Transient(_)
            | ConnectorError::Timeout(_) => "DataSource.Error",
            ConnectorError::Credential(_) => "DataSource.Error (credentials)",
            ConnectorError::Expression(_) | ConnectorError::NotSupported(_) => "Expression.Error",
            ConnectorError::DataFormat(_) => "DataFormat.Error",
            ConnectorError::Firewall(_) => "Formula.Firewall",
            ConnectorError::Cancelled => "Cancelled",
        }
    }
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            ConnectorError::Transient(_) | ConnectorError::Timeout(_)
        )
    }
}

pub type Result<T> = std::result::Result<T, ConnectorError>;

// ---------------------------------------------------------------- cancellation

#[derive(Clone, Default, Debug)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst)
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(ConnectorError::Cancelled)
        } else {
            Ok(())
        }
    }
    /// Sleep in small slices so a cancel interrupts a backoff wait promptly.
    pub fn sleep(&self, d: Duration) -> Result<()> {
        let end = Instant::now() + d;
        while Instant::now() < end {
            self.check()?;
            std::thread::sleep((end - Instant::now()).min(Duration::from_millis(20)));
        }
        self.check()
    }
}

// ---------------------------------------------------------------- identity

/// Authentication kinds (names follow the Power Query `Authentication` record keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuthKind {
    Anonymous,
    UsernamePassword,
    Windows,
    Key,
    OAuth,
    Aad,
}

/// Privacy levels (Power BI: None / Public / Organizational / Private).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PrivacyLevel {
    None,
    Public,
    Organizational,
    Private,
}

/// A data source identity = kind + resource path. Credentials and privacy
/// levels are scoped to this pair (in Power BI: `DataSource.Kind` + the
/// `MakeResourcePath` result, e.g. the full Google Sheets URL, or
/// "server;database" for SQL).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DataSourceRef {
    pub kind: String,
    pub path: String,
}

impl DataSourceRef {
    pub fn new(kind: &str, path: &str) -> Self {
        DataSourceRef {
            kind: kind.into(),
            path: path.into(),
        }
    }
    pub fn display(&self) -> String {
        format!("{}: {}", self.kind, self.path)
    }
}

/// What a connector can do. Used by the engine to decide what to fold and by
/// the UI to decide what to offer (DirectQuery radio button, native query box…).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Capabilities {
    pub folding: bool,
    pub direct_query: bool,
    pub native_query: bool,
    pub schema_discovery: bool,
    pub relationships: bool,
    pub parallel_partitions: bool,
}

/// UI metadata (the `Publish` record in a Power Query extension).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishInfo {
    pub name: String,
    pub category: String,
    pub description: String,
    pub beta: bool,
}

/// One field of a connector's connection dialog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamSpec {
    pub key: String,
    pub caption: String,
    pub required: bool,
    pub advanced: bool,
    pub sample: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorInfo {
    pub kind: String,
    pub version: String,
    pub publish: PublishInfo,
    pub auth_kinds: Vec<AuthKind>,
    pub capabilities: Capabilities,
    pub params: Vec<ParamSpec>,
}

/// Connection parameters as entered in the dialog (never contains secrets).
pub type ConnectionParams = BTreeMap<String, String>;

// ---------------------------------------------------------------- navigation

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Server,
    Database,
    Schema,
    Folder,
    Table,
    View,
    Function,
    Sheet,
    DefinedName,
}

/// A navigator node (row of a navigation table).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavNode {
    pub name: String,
    /// Path segments from the source root, used as the stable key.
    pub key: Vec<String>,
    pub kind: ItemKind,
    pub is_leaf: bool,
    #[serde(default)]
    pub children: Vec<NavNode>,
}

impl NavNode {
    pub fn leaf(name: &str, key: Vec<String>, kind: ItemKind) -> Self {
        NavNode {
            name: name.into(),
            key,
            kind,
            is_leaf: true,
            children: vec![],
        }
    }
    pub fn folder(name: &str, key: Vec<String>, kind: ItemKind, children: Vec<NavNode>) -> Self {
        NavNode {
            name: name.into(),
            key,
            kind,
            is_leaf: false,
            children,
        }
    }
    pub fn leaves(&self) -> Vec<&NavNode> {
        if self.is_leaf {
            return vec![self];
        }
        self.children.iter().flat_map(|c| c.leaves()).collect()
    }
}

// ---------------------------------------------------------------- execution

/// Execution request handed to a connector.
#[derive(Debug, Clone)]
pub struct ExecRequest {
    pub item: Vec<String>,
    pub plan: QueryPlan,
    /// Preview requests ask for at most this many rows (the original Navigator
    /// shows a bounded preview; the folded SQL uses `top n`).
    pub row_limit: Option<usize>,
}

/// What the connector actually did with the plan.
#[derive(Debug, Clone, Default)]
pub struct ExecOutcome {
    pub table: Table,
    /// Number of plan steps executed by the source (the rest run locally).
    pub folded_steps: usize,
    pub native_query: Option<String>,
    pub requests: usize,
    pub bytes: usize,
}

/// Everything a connector receives from the host for one operation.
#[derive(Debug)]
pub struct Context<'a> {
    pub credential: Option<crate::connect::credentials::Credential>,
    pub cancel: CancellationToken,
    pub diagnostics: &'a crate::connect::diagnostics::Diagnostics,
}

/// The connector contract.
pub trait Connector: Send + Sync {
    fn info(&self) -> ConnectorInfo;
    /// Normalize dialog parameters into the source identity (credential scope).
    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef>;
    /// Cheap call used by "Test connection" / credential validation.
    fn test_connection(&self, params: &ConnectionParams, ctx: &Context) -> Result<()>;
    fn navigate(&self, params: &ConnectionParams, ctx: &Context) -> Result<NavNode>;
    fn schema(&self, params: &ConnectionParams, item: &[String], ctx: &Context) -> Result<Schema>;
    /// Execute a plan. Connectors fold the prefix of the plan they support and
    /// return how many steps they consumed; the engine runs the rest locally.
    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context,
    ) -> Result<ExecOutcome>;
}
