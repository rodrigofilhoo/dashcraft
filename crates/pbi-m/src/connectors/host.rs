//! Opt-in external data-source host contract and lightweight query-folding IR.
//!
//! `pbi-m` stays completely offline and free of network/TLS or workspace dependencies.
//! Higher layers (`pbi-net` via `pbi-session`) may inject an implementation of
//! [`DataSourceHost`] into [`crate::EvalOptions::data_source_host`] when the user has
//! explicitly enabled network connectors and granted consent.

use std::fmt;
use std::sync::Arc;

use crate::eval::interp::Interp;
use crate::merror::{DATA_ACCESS_HINT, MError};
use crate::stdlib::args::{arg, record_arg, text_arg};
use crate::value::{FunctionValue, Lazy, NativeImpl, TableValue, Value};

/// Target query language dialect for query folding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldDialect {
    /// SQL Server T-SQL (`Sql.Database`).
    TSql,
    /// PostgreSQL (`PostgreSQL.Database`).
    Postgres,
    /// MySQL / MariaDB (`MySQL.Database`).
    MySql,
    /// Snowflake (`Snowflake.Databases`).
    Snowflake,
    /// Google BigQuery (`GoogleBigQuery.Database`).
    BigQuery,
    /// Databricks SQL (`Databricks.Catalogs`).
    Databricks,
    /// OData v4 URL query options (`OData.Feed`, `CommonDataService.Database`).
    OData,
    /// Generic / source-defined folding.
    Generic,
}

/// Binary operator in a foldable expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldBinOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Add,
    Sub,
    Mul,
    Div,
    Concat,
}

/// Foldable scalar expression AST (mirrors `openbi-connect`'s `query::Expr`).
#[derive(Debug, Clone, PartialEq)]
pub enum FoldExpr {
    Col(String),
    Lit(Value),
    Bin(Box<FoldExpr>, FoldBinOp, Box<FoldExpr>),
    Not(Box<FoldExpr>),
    IsNull(Box<FoldExpr>),
    Contains(Box<FoldExpr>, String),
    StartsWith(Box<FoldExpr>, String),
    If(Box<FoldExpr>, Box<FoldExpr>, Box<FoldExpr>),
    Cast(Box<FoldExpr>, String),
    Upper(Box<FoldExpr>),
    Opaque(String, Box<FoldExpr>),
}

/// Aggregation function in a foldable `Table.Group` step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldAggFn {
    Sum,
    Count,
    CountRows,
    Min,
    Max,
    Avg,
    CountDistinct,
}

/// One aggregation specification inside [`FoldStep::Group`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldAgg {
    pub name: String,
    pub func: FoldAggFn,
    pub column: Option<String>,
}

/// Join kind for same-source foldable joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldJoinKind {
    Inner,
    LeftOuter,
}

/// A single relational transformation step that may fold to a data source.
#[derive(Debug, Clone, PartialEq)]
pub enum FoldStep {
    SelectColumns(Vec<String>),
    RenameColumns(Vec<(String, String)>),
    Filter(FoldExpr),
    Sort(Vec<(String, bool)>),
    Skip(usize),
    Take(usize),
    Distinct,
    AddColumn(String, FoldExpr),
    TransformTypes(Vec<(String, String)>),
    Group(Vec<String>, Vec<FoldAgg>),
    Join {
        right_item: Vec<String>,
        left_keys: Vec<String>,
        right_keys: Vec<String>,
        kind: FoldJoinKind,
        prefix: String,
    },
    StopFolding,
}

/// Ordered sequence of foldable steps accumulated on a source table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldPlan {
    pub steps: Vec<FoldStep>,
}

impl FoldPlan {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, step: FoldStep) {
        self.steps.push(step);
    }
}

/// Metadata attached to a [`TableValue`] that originated from a foldable data source.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldHandle {
    /// Connector identifier (`"sql"`, `"gsheets"`, `"rest"`, …).
    pub source_kind: String,
    /// Canonical resource address (e.g. `server/database` or URL).
    pub resource_path: String,
    /// Navigation item path (e.g. `["dbo", "Sales"]`).
    pub item_path: Vec<String>,
    /// Target folding dialect.
    pub dialect: FoldDialect,
    /// Current projected column names (used for schema-aware folding inspection).
    pub columns: Vec<String>,
    /// Accumulated foldable steps.
    pub plan: FoldPlan,
    /// If folding was broken by a non-foldable step, the human-readable reason.
    pub broken_reason: Option<String>,
}

impl FoldHandle {
    #[must_use]
    pub fn with_step(&self, step: FoldStep) -> Self {
        let mut next = self.clone();
        if next.broken_reason.is_none() {
            next.plan.push(step);
        }
        next
    }

    #[must_use]
    pub fn with_broken(&self, reason: impl Into<String>) -> Self {
        let mut next = self.clone();
        if next.broken_reason.is_none() {
            next.broken_reason = Some(reason.into());
        }
        next
    }
}

/// High-level query folding status returned by [`DataSourceHost::inspect_folding`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldStatus {
    /// Every step in the plan folds to the data source.
    Folded,
    /// A prefix of steps folds; remaining steps execute locally.
    Partial,
    /// No steps fold (or folding was explicitly broken).
    NotFolded,
    /// Folding could not be determined (e.g., offline or non-foldable source).
    Unknown,
}

impl FoldStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Folded => "folded",
            Self::Partial => "partial",
            Self::NotFolded => "notFolded",
            Self::Unknown => "unknown",
        }
    }
}

/// Result of inspecting query folding on a [`FoldHandle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldInspection {
    pub status: FoldStatus,
    pub folded_steps: usize,
    pub total_steps: usize,
    pub native_query: Option<String>,
    pub break_reason: Option<String>,
}

/// Materialized result returned by [`DataSourceHost::execute_folded`] or
/// [`DataSourceHost::execute_native_query`].
#[derive(Debug, Clone)]
pub struct NativeQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub folded_steps: usize,
    pub native_query: Option<String>,
}

impl NativeQueryResult {
    /// Converts the result into a [`TableValue`].
    pub fn into_table(self) -> Result<TableValue, MError> {
        let names: Vec<Arc<str>> = self.columns.into_iter().map(Arc::from).collect();
        let rows: Vec<Vec<Lazy>> = self
            .rows
            .into_iter()
            .map(|r| r.into_iter().map(Lazy::Value).collect())
            .collect();
        TableValue::from_rows(names, rows)
    }
}

/// External data-source execution and query-folding host injected by higher layers (`pbi-net`).
pub trait DataSourceHost: Send + Sync + fmt::Debug {
    /// Opens a data source (`"sql"`, `"gsheets"`, `"rest"`, …) and returns either a
    /// navigation table, a binary payload (`Web.Contents`), or a foldable [`TableValue`].
    fn open_source(&self, kind: &str, params: &[(String, String)]) -> Result<Value, MError>;

    /// Materializes a [`FoldHandle`] by executing its folded plan against the data source.
    fn execute_folded(
        &self,
        handle: &FoldHandle,
        row_limit: Option<usize>,
    ) -> Result<NativeQueryResult, MError>;

    /// Executes an explicit native query (`Value.NativeQuery`).
    fn execute_native_query(
        &self,
        kind: &str,
        resource_path: &str,
        query: &str,
        params: &[(String, Value)],
    ) -> Result<NativeQueryResult, MError> {
        let _ = (kind, resource_path, query, params);
        Err(MError::Unsupported {
            function: "Value.NativeQuery".to_owned(),
            hint: DATA_ACCESS_HINT.to_owned(),
            location: None,
        })
    }

    /// Inspects how many steps in `handle` fold and returns the compiled native query if any.
    fn inspect_folding(&self, handle: &FoldHandle) -> Result<FoldInspection, MError>;
}

/// Offline default host that always refuses external data access with [`MError::Unsupported`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NoDataSourceHost;

impl DataSourceHost for NoDataSourceHost {
    fn open_source(&self, kind: &str, _params: &[(String, String)]) -> Result<Value, MError> {
        Err(MError::Unsupported {
            function: kind.to_owned(),
            hint: DATA_ACCESS_HINT.to_owned(),
            location: None,
        })
    }

    fn execute_folded(
        &self,
        handle: &FoldHandle,
        _row_limit: Option<usize>,
    ) -> Result<NativeQueryResult, MError> {
        Err(MError::Unsupported {
            function: handle.source_kind.clone(),
            hint: DATA_ACCESS_HINT.to_owned(),
            location: None,
        })
    }

    fn inspect_folding(&self, handle: &FoldHandle) -> Result<FoldInspection, MError> {
        Ok(FoldInspection {
            status: FoldStatus::Unknown,
            folded_steps: 0,
            total_steps: handle.plan.steps.len(),
            native_query: None,
            break_reason: handle
                .broken_reason
                .clone()
                .or_else(|| Some("Offline mode: no data source host configured.".to_owned())),
        })
    }
}

/// Resolves opt-in host-backed M intrinsics when [`crate::EvalOptions::data_source_host`] is set.
pub(crate) fn host_function(name: &str) -> Option<Value> {
    let (fn_name, params, f): (
        &'static str,
        &[(&'static str, bool)],
        crate::value::NativeFn,
    ) = match name {
        "Sql.Database" => (
            "Sql.Database",
            &[("server", false), ("database", false), ("options", true)],
            sql_database,
        ),
        "Sql.Databases" => (
            "Sql.Databases",
            &[("server", false), ("options", true)],
            sql_databases,
        ),
        "PostgreSQL.Database" => (
            "PostgreSQL.Database",
            &[("server", false), ("database", false), ("options", true)],
            postgres_database,
        ),
        "MySQL.Database" => (
            "MySQL.Database",
            &[("server", false), ("database", false), ("options", true)],
            mysql_database,
        ),
        "Snowflake.Databases" => (
            "Snowflake.Databases",
            &[("server", false), ("warehouse", false), ("options", true)],
            snowflake_databases,
        ),
        "Databricks.Catalogs" => (
            "Databricks.Catalogs",
            &[("host", false), ("httpPath", false), ("options", true)],
            databricks_catalogs,
        ),
        "GoogleBigQuery.Database" => (
            "GoogleBigQuery.Database",
            &[("options", true)],
            bigquery_database,
        ),
        "OData.Feed" => (
            "OData.Feed",
            &[("serviceUri", false), ("headers", true), ("options", true)],
            odata_feed,
        ),
        "Web.Contents" => (
            "Web.Contents",
            &[("url", false), ("options", true)],
            web_contents,
        ),
        "Web.Page" => ("Web.Page", &[("html", false)], web_page),
        "GoogleSheets.Contents" => (
            "GoogleSheets.Contents",
            &[("url", false)],
            google_sheets_contents,
        ),
        "SharePoint.Files" => (
            "SharePoint.Files",
            &[("url", false), ("options", true)],
            sharepoint_files,
        ),
        "SharePoint.Tables" => (
            "SharePoint.Tables",
            &[("url", false), ("options", true)],
            sharepoint_tables,
        ),
        "AzureStorage.DataLake" => (
            "AzureStorage.DataLake",
            &[("url", false), ("options", true)],
            azure_datalake,
        ),
        "CommonDataService.Database" => (
            "CommonDataService.Database",
            &[("server", false), ("options", true)],
            dataverse_database,
        ),
        "AnalysisServices.Database" => (
            "AnalysisServices.Database",
            &[("server", false), ("database", false), ("options", true)],
            analysis_services_database,
        ),
        "PowerBI.Dataflows" => ("PowerBI.Dataflows", &[("options", true)], powerbi_dataflows),
        "Lakehouse.Contents" => (
            "Lakehouse.Contents",
            &[("options", true)],
            lakehouse_contents,
        ),
        "Value.NativeQuery" => (
            "Value.NativeQuery",
            &[
                ("target", false),
                ("query", false),
                ("parameters", true),
                ("options", true),
            ],
            value_native_query,
        ),
        _ => return None,
    };
    Some(Value::Function(FunctionValue::native(
        fn_name,
        params,
        NativeImpl::Static(f),
    )))
}

fn require_host<'a>(it: &'a Interp, fn_name: &str) -> Result<&'a Arc<dyn DataSourceHost>, MError> {
    it.opts
        .data_source_host
        .as_ref()
        .ok_or_else(|| MError::Unsupported {
            function: fn_name.to_owned(),
            hint: DATA_ACCESS_HINT.to_owned(),
            location: None,
        })
}

fn extract_string_options(
    it: &Interp,
    args: &[Value],
    idx: usize,
    out: &mut Vec<(String, String)>,
) -> Result<(), MError> {
    if let Some(rec) = record_arg(args, idx)? {
        for (k, lazy_v) in rec.iter() {
            let v = lazy_v.force(it)?;
            match v.plain() {
                Value::Text(s) => out.push((k.to_string(), s.to_string())),
                Value::Logical(b) => out.push((k.to_string(), b.to_string())),
                Value::Number(n) => out.push((k.to_string(), n.to_string())),
                _ => {}
            }
        }
    }
    Ok(())
}

fn sql_database(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Sql.Database")?;
    let server = text_arg(args, 0, "Sql.Database")?
        .ok_or_else(|| MError::expression("Sql.Database: server must be text."))?;
    let database = text_arg(args, 1, "Sql.Database")?
        .ok_or_else(|| MError::expression("Sql.Database: database must be text."))?;
    let mut params = vec![
        ("server".to_owned(), server.to_string()),
        ("database".to_owned(), database.to_string()),
    ];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("sql", &params)
}

fn sql_databases(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Sql.Databases")?;
    let server = text_arg(args, 0, "Sql.Databases")?
        .ok_or_else(|| MError::expression("Sql.Databases: server must be text."))?;
    let mut params = vec![("server".to_owned(), server.to_string())];
    extract_string_options(it, args, 1, &mut params)?;
    host.open_source("sql", &params)
}

fn google_sheets_contents(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "GoogleSheets.Contents")?;
    let url = text_arg(args, 0, "GoogleSheets.Contents")?
        .ok_or_else(|| MError::expression("GoogleSheets.Contents: url must be text."))?;
    host.open_source("gsheets", &[("url".to_owned(), url.to_string())])
}

fn web_contents(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Web.Contents")?;
    let url = text_arg(args, 0, "Web.Contents")?
        .ok_or_else(|| MError::expression("Web.Contents: url must be text."))?;
    let mut params = vec![("url".to_owned(), url.to_string())];
    extract_string_options(it, args, 1, &mut params)?;
    host.open_source("rest", &params)
}

fn web_page(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Web.Page")?;
    let html = match arg(args, 0).plain() {
        Value::Text(s) => s.to_string(),
        Value::Binary(b) => {
            let bytes = b.bytes(it.opts.limits.max_binary_bytes)?;
            String::from_utf8_lossy(&bytes).into_owned()
        }
        _ => {
            return Err(MError::expression("Web.Page: html must be text or binary."));
        }
    };
    host.open_source("webpage", &[("html".to_owned(), html)])
}

fn postgres_database(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "PostgreSQL.Database")?;
    let server = text_arg(args, 0, "PostgreSQL.Database")?
        .ok_or_else(|| MError::expression("PostgreSQL.Database: server must be text."))?;
    let database = text_arg(args, 1, "PostgreSQL.Database")?
        .ok_or_else(|| MError::expression("PostgreSQL.Database: database must be text."))?;
    let mut params = vec![
        ("server".to_owned(), server.to_string()),
        ("database".to_owned(), database.to_string()),
    ];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("postgres", &params)
}

fn mysql_database(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "MySQL.Database")?;
    let server = text_arg(args, 0, "MySQL.Database")?
        .ok_or_else(|| MError::expression("MySQL.Database: server must be text."))?;
    let database = text_arg(args, 1, "MySQL.Database")?
        .ok_or_else(|| MError::expression("MySQL.Database: database must be text."))?;
    let mut params = vec![
        ("server".to_owned(), server.to_string()),
        ("database".to_owned(), database.to_string()),
    ];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("mysql", &params)
}

fn snowflake_databases(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Snowflake.Databases")?;
    let server = text_arg(args, 0, "Snowflake.Databases")?
        .ok_or_else(|| MError::expression("Snowflake.Databases: server must be text."))?;
    let warehouse = text_arg(args, 1, "Snowflake.Databases")?
        .ok_or_else(|| MError::expression("Snowflake.Databases: warehouse must be text."))?;
    let mut params = vec![
        ("server".to_owned(), server.to_string()),
        ("warehouse".to_owned(), warehouse.to_string()),
    ];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("snowflake", &params)
}

fn databricks_catalogs(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Databricks.Catalogs")?;
    let host_url = text_arg(args, 0, "Databricks.Catalogs")?
        .ok_or_else(|| MError::expression("Databricks.Catalogs: host must be text."))?;
    let http_path = text_arg(args, 1, "Databricks.Catalogs")?
        .ok_or_else(|| MError::expression("Databricks.Catalogs: httpPath must be text."))?;
    let mut params = vec![
        ("host".to_owned(), host_url.to_string()),
        ("httpPath".to_owned(), http_path.to_string()),
    ];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("databricks", &params)
}

fn bigquery_database(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "GoogleBigQuery.Database")?;
    let mut params = Vec::new();
    extract_string_options(it, args, 0, &mut params)?;
    host.open_source("bigquery", &params)
}

fn odata_feed(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "OData.Feed")?;
    let url = text_arg(args, 0, "OData.Feed")?
        .ok_or_else(|| MError::expression("OData.Feed: serviceUri must be text."))?;
    let mut params = vec![("url".to_owned(), url.to_string())];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("odata", &params)
}

fn sharepoint_files(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "SharePoint.Files")?;
    let url = text_arg(args, 0, "SharePoint.Files")?
        .ok_or_else(|| MError::expression("SharePoint.Files: url must be text."))?;
    let mut params = vec![
        ("url".to_owned(), url.to_string()),
        ("mode".to_owned(), "files".to_owned()),
    ];
    extract_string_options(it, args, 1, &mut params)?;
    host.open_source("sharepoint", &params)
}

fn sharepoint_tables(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "SharePoint.Tables")?;
    let url = text_arg(args, 0, "SharePoint.Tables")?
        .ok_or_else(|| MError::expression("SharePoint.Tables: url must be text."))?;
    let mut params = vec![
        ("url".to_owned(), url.to_string()),
        ("mode".to_owned(), "tables".to_owned()),
    ];
    extract_string_options(it, args, 1, &mut params)?;
    host.open_source("sharepoint", &params)
}

fn azure_datalake(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "AzureStorage.DataLake")?;
    let url = text_arg(args, 0, "AzureStorage.DataLake")?
        .ok_or_else(|| MError::expression("AzureStorage.DataLake: url must be text."))?;
    let mut params = vec![("url".to_owned(), url.to_string())];
    extract_string_options(it, args, 1, &mut params)?;
    host.open_source("azure_datalake", &params)
}

fn dataverse_database(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "CommonDataService.Database")?;
    let server = text_arg(args, 0, "CommonDataService.Database")?
        .ok_or_else(|| MError::expression("CommonDataService.Database: server must be text."))?;
    let mut params = vec![("server".to_owned(), server.to_string())];
    extract_string_options(it, args, 1, &mut params)?;
    host.open_source("dataverse", &params)
}

fn analysis_services_database(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "AnalysisServices.Database")?;
    let server = text_arg(args, 0, "AnalysisServices.Database")?
        .ok_or_else(|| MError::expression("AnalysisServices.Database: server must be text."))?;
    let database = text_arg(args, 1, "AnalysisServices.Database")?
        .ok_or_else(|| MError::expression("AnalysisServices.Database: database must be text."))?;
    let mut params = vec![
        ("server".to_owned(), server.to_string()),
        ("database".to_owned(), database.to_string()),
    ];
    extract_string_options(it, args, 2, &mut params)?;
    host.open_source("xmla", &params)
}

fn powerbi_dataflows(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "PowerBI.Dataflows")?;
    let mut params = Vec::new();
    extract_string_options(it, args, 0, &mut params)?;
    host.open_source("dataflows", &params)
}

fn lakehouse_contents(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Lakehouse.Contents")?;
    let mut params = Vec::new();
    extract_string_options(it, args, 0, &mut params)?;
    host.open_source("onelake", &params)
}

fn value_native_query(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let host = require_host(it, "Value.NativeQuery")?;
    let query = text_arg(args, 1, "Value.NativeQuery")?
        .ok_or_else(|| MError::expression("Value.NativeQuery: query must be text."))?;
    let (kind, resource_path) = match arg(args, 0) {
        Value::Table(t) => match t.fold_handle() {
            Some(h) => (h.source_kind.clone(), h.resource_path.clone()),
            None => ("sql".to_owned(), String::new()),
        },
        _ => ("sql".to_owned(), String::new()),
    };
    let mut q_params = Vec::new();
    if let Some(rec) = record_arg(args, 2)? {
        for (k, lazy_v) in rec.iter() {
            let v = lazy_v.force(it)?;
            q_params.push((k.to_string(), v));
        }
    }
    let result = host.execute_native_query(&kind, &resource_path, query, &q_params)?;
    Ok(Value::Table(result.into_table()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, EvalOptions};

    #[derive(Debug)]
    struct MockHost;

    impl DataSourceHost for MockHost {
        fn open_source(&self, kind: &str, params: &[(String, String)]) -> Result<Value, MError> {
            let server = params
                .iter()
                .find(|(k, _)| k == "server")
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            let handle = FoldHandle {
                source_kind: kind.to_owned(),
                resource_path: server.to_owned(),
                item_path: vec!["dbo".to_owned(), "Orders".to_owned()],
                dialect: FoldDialect::TSql,
                columns: vec!["Id".to_owned(), "Amount".to_owned()],
                plan: FoldPlan::new(),
                broken_reason: None,
            };
            let tbl = TableValue::from_rows(
                vec![Arc::from("Id"), Arc::from("Amount")],
                vec![
                    vec![
                        Lazy::Value(Value::Number(1.0)),
                        Lazy::Value(Value::Number(10.0)),
                    ],
                    vec![
                        Lazy::Value(Value::Number(2.0)),
                        Lazy::Value(Value::Number(20.0)),
                    ],
                ],
            )?
            .with_fold(Some(handle));
            Ok(Value::Table(tbl))
        }

        fn execute_folded(
            &self,
            _handle: &FoldHandle,
            _row_limit: Option<usize>,
        ) -> Result<NativeQueryResult, MError> {
            Ok(NativeQueryResult {
                columns: vec!["Id".to_owned()],
                rows: vec![vec![Value::Number(1.0)]],
                folded_steps: 1,
                native_query: Some("SELECT [Id] FROM [dbo].[Orders]".to_owned()),
            })
        }

        fn inspect_folding(&self, handle: &FoldHandle) -> Result<FoldInspection, MError> {
            Ok(FoldInspection {
                status: if handle.broken_reason.is_some() {
                    FoldStatus::NotFolded
                } else {
                    FoldStatus::Folded
                },
                folded_steps: handle.plan.steps.len(),
                total_steps: handle.plan.steps.len(),
                native_query: Some("SELECT TOP (1) [Id] FROM [dbo].[Orders]".to_owned()),
                break_reason: handle.broken_reason.clone(),
            })
        }
    }

    #[test]
    fn sql_database_is_unsupported_offline_and_foldable_with_host() {
        let offline = Engine::default().evaluate(r#"Sql.Database("srv", "db")"#);
        assert!(matches!(offline, Err(MError::Unsupported { .. })));

        let engine = Engine::new(EvalOptions {
            data_source_host: Some(Arc::new(MockHost)),
            ..EvalOptions::default()
        });
        let val = engine
            .evaluate(
                r#"let
                    Source = Sql.Database("srv", "db"),
                    Cols = Table.SelectColumns(Source, {"Id"}),
                    Top1 = Table.FirstN(Cols, 1)
                in
                    Top1"#,
            )
            .expect("eval with host");
        let Value::Table(tbl) = val.plain() else {
            panic!("expected table");
        };
        let handle = tbl.fold_handle().expect("fold handle preserved");
        assert_eq!(handle.plan.steps.len(), 2);
        assert!(handle.broken_reason.is_none());
    }

    #[test]
    fn phase2_intrinsics_are_unsupported_offline_and_delegate_with_host() {
        for expr in [
            r#"PostgreSQL.Database("pg", "db")"#,
            r#"MySQL.Database("my", "db")"#,
            r#"Snowflake.Databases("acct.snowflakecomputing.com", "WH")"#,
            r#"Databricks.Catalogs("adb.azuredatabricks.net", "/sql/1.0/warehouses/1")"#,
            r#"GoogleBigQuery.Database()"#,
            r#"OData.Feed("https://example.com/odata")"#,
            r#"SharePoint.Files("https://contoso.sharepoint.com/sites/bi")"#,
            r#"SharePoint.Tables("https://contoso.sharepoint.com/sites/bi")"#,
            r#"AzureStorage.DataLake("https://acct.dfs.core.windows.net/fs")"#,
            r#"CommonDataService.Database("org.crm.dynamics.com")"#,
            r#"AnalysisServices.Database("asazure://eastus.asazure.windows.net/srv", "Model")"#,
            r#"PowerBI.Dataflows()"#,
            r#"Lakehouse.Contents()"#,
            r#"Web.Page("<table><tr><th>A</th></tr><tr><td>1</td></tr></table>")"#,
        ] {
            let offline = Engine::default().evaluate(expr);
            assert!(
                matches!(offline, Err(MError::Unsupported { .. })),
                "expected Unsupported offline for {expr}, got {offline:?}"
            );

            let engine = Engine::new(EvalOptions {
                data_source_host: Some(Arc::new(MockHost)),
                ..EvalOptions::default()
            });
            let online = engine.evaluate(expr);
            assert!(
                online.is_ok(),
                "expected Ok with MockHost for {expr}, got {online:?}"
            );
        }
    }
}
