//! Bridge between `pbi-m`'s offline [`pbi_m::DataSourceHost`] trait and `pbi-net`'s
//! `openbi-connect` engine ([`crate::connect`]), gated by DashCraft's opt-in consent
//! policy (`net.json`) and OS keychain credentials.

use std::collections::BTreeMap;
use std::sync::Arc;

use pbi_m::{
    DataSourceHost, FoldAggFn, FoldBinOp, FoldDialect, FoldExpr, FoldHandle, FoldInspection,
    FoldJoinKind, FoldPlan, FoldStatus, FoldStep, Lazy, MError, NativeQueryResult, TableValue,
    Value as MValue,
};

use crate::connect::connectors::http_odata::parse_html_tables;
use crate::connect::connectors::sql::dialects::{SqlDialect, compile_for_dialect, compile_odata};
use crate::connect::connectors::sql::folding;
use crate::connect::credentials::{CredentialStore, KeychainCredentialStore};
use crate::connect::diagnostics::Diagnostics;
use crate::connect::engine::Registry as ConnectRegistry;
use crate::connect::query::{
    Agg, AggFn, BinOp, Expr as QExpr, JoinKind as QJoinKind, QueryPlan, Step as QStep,
};
use crate::connect::sdk::{CancellationToken, Context as ConnectContext, ExecRequest};
use crate::connect::value::{DataType, Table as CTable, Value as CValue};
use crate::connectors::{ConnectorKind, parse_endpoint_host};
use crate::settings::NetHost;

/// Implements [`pbi_m::DataSourceHost`] on top of [`ConnectRegistry`] with opt-in consent
/// enforcement via [`NetHost`] and keychain credentials via [`CredentialStore`].
pub struct ConnectDataSourceHost {
    registry: Arc<ConnectRegistry>,
    credentials: Arc<dyn CredentialStore>,
    net_host: NetHost,
}

impl std::fmt::Debug for ConnectDataSourceHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectDataSourceHost")
            .field("net_host", &self.net_host)
            .finish_non_exhaustive()
    }
}

impl ConnectDataSourceHost {
    /// Creates a new bridge using the provided `registry`, `credentials`, and `net_host`.
    #[must_use]
    pub fn new(
        registry: Arc<ConnectRegistry>,
        credentials: Arc<dyn CredentialStore>,
        net_host: NetHost,
    ) -> Self {
        Self {
            registry,
            credentials,
            net_host,
        }
    }

    /// Creates a bridge backed by `crate::connect::default_registry()`, the current
    /// [`NetHost`], and [`KeychainCredentialStore`].
    #[must_use]
    pub fn from_current_host() -> Self {
        let net_host = NetHost::current();
        let credentials: Arc<dyn CredentialStore> =
            Arc::new(KeychainCredentialStore::new(net_host.secrets_arc()));
        Self::new(net_host.connect_registry(), credentials, net_host)
    }

    fn check_consent(&self, kind: &str, params: &BTreeMap<String, String>) -> Result<(), MError> {
        let settings = self
            .net_host
            .load_settings()
            .map_err(|e| MError::expression(e.to_string()))?;
        let (connector_kind, endpoint, require_http) = match kind {
            "sql" => (
                ConnectorKind::SqlServer,
                params.get("server").cloned().unwrap_or_default(),
                false,
            ),
            "postgres" => (
                ConnectorKind::PostgreSql,
                params.get("server").cloned().unwrap_or_default(),
                false,
            ),
            "mysql" => (
                ConnectorKind::MySql,
                params.get("server").cloned().unwrap_or_default(),
                false,
            ),
            "snowflake" => (
                ConnectorKind::Snowflake,
                params.get("server").cloned().unwrap_or_default(),
                false,
            ),
            "databricks" => (
                ConnectorKind::Databricks,
                params.get("host").cloned().unwrap_or_default(),
                false,
            ),
            "bigquery" => (
                ConnectorKind::BigQuery,
                "bigquery.googleapis.com".to_owned(),
                false,
            ),
            "odata" => (
                ConnectorKind::Odata,
                params.get("url").cloned().unwrap_or_default(),
                true,
            ),
            "dataverse" => (
                ConnectorKind::Dataverse,
                params.get("server").cloned().unwrap_or_default(),
                false,
            ),
            "xmla" => (
                ConnectorKind::AnalysisServices,
                params.get("server").cloned().unwrap_or_default(),
                false,
            ),
            "sharepoint" => (
                ConnectorKind::SharePoint,
                params.get("url").cloned().unwrap_or_default(),
                true,
            ),
            "azure_blobs" | "azure_datalake" => (
                ConnectorKind::AzureStorage,
                params.get("url").cloned().unwrap_or_default(),
                true,
            ),
            "gsheets" => (
                ConnectorKind::GoogleSheets,
                params.get("url").cloned().unwrap_or_default(),
                true,
            ),
            "rest" => (
                ConnectorKind::Web,
                params.get("url").cloned().unwrap_or_default(),
                true,
            ),
            "webpage" => return Ok(()),
            other => {
                return Err(MError::expression(format!(
                    "unsupported external connector '{other}'"
                )));
            }
        };
        let host = parse_endpoint_host(&endpoint, settings.allow_http, require_http)
            .map_err(|e| MError::expression(e.to_string()))?;
        settings
            .check_access(connector_kind.as_str(), &host)
            .map_err(|e| MError::expression(e.to_string()))
    }
}

impl DataSourceHost for ConnectDataSourceHost {
    fn open_source(&self, kind: &str, params: &[(String, String)]) -> Result<MValue, MError> {
        let map: BTreeMap<String, String> = params.iter().cloned().collect();
        if kind == "webpage" {
            let html = map.get("html").map(String::as_str).unwrap_or("");
            let tables = parse_html_tables(html);
            let names: Vec<Arc<str>> = vec![
                Arc::from("Caption"),
                Arc::from("Source"),
                Arc::from("ClassName"),
                Arc::from("Id"),
                Arc::from("Data"),
            ];
            let mut rows = Vec::with_capacity(tables.len());
            for (idx, t) in tables.into_iter().enumerate() {
                let col_names: Vec<Arc<str>> = t.headers.into_iter().map(Arc::from).collect();
                let data_rows: Vec<Vec<Lazy>> = t
                    .rows
                    .into_iter()
                    .map(|r| {
                        r.into_iter()
                            .map(|c| Lazy::Value(MValue::text(c)))
                            .collect()
                    })
                    .collect();
                let tv = TableValue::from_rows(col_names, data_rows)?;
                rows.push(vec![
                    Lazy::Value(t.caption.map(MValue::text).unwrap_or(MValue::Null)),
                    Lazy::Value(MValue::text("Table")),
                    Lazy::Value(MValue::Null),
                    Lazy::Value(MValue::text(format!("Table{}", idx + 1))),
                    Lazy::Value(MValue::Table(tv)),
                ]);
            }
            return Ok(MValue::Table(TableValue::from_rows(names, rows)?));
        }
        self.check_consent(kind, &map)?;

        let reg_key = connect_key_for_m_kind(kind);
        let connector = self
            .registry
            .get(reg_key)
            .map_err(|e| MError::expression(e.to_string()))?;
        let resource = connector
            .resource(&map)
            .map_err(|e| MError::expression(e.to_string()))?;
        let cred = self.credentials.get(&resource);
        let cancel = CancellationToken::default();
        let diag = Diagnostics::default();
        let ctx = ConnectContext {
            credential: cred,
            cancel,
            diagnostics: &diag,
        };

        // If an explicit SQL Query option is provided, execute immediately via empty item + query.
        if kind == "sql"
            && let Some(query) = map
                .get("Query")
                .or_else(|| map.get("query"))
                .filter(|q| !q.trim().is_empty())
        {
            let res = self.execute_native_query("sql", &resource.path, query, &[])?;
            return Ok(MValue::Table(res.into_table()?));
        }

        // Navigate the root of the source and return a Power Query navigation table.
        let root = connector
            .navigate(&map, &ctx)
            .map_err(|e| MError::expression(e.to_string()))?;
        let leaves = root.leaves();
        let names: Vec<Arc<str>> = vec![
            Arc::from("Name"),
            Arc::from("Data"),
            Arc::from("Item"),
            Arc::from("Kind"),
            Arc::from("IsLeaf"),
        ];
        let mut rows = Vec::with_capacity(leaves.len());
        for node in leaves {
            let item_label = node.key.join(".");
            let kind_label = format!("{:?}", node.kind);
            let data_val = if node.is_leaf {
                let handle = FoldHandle {
                    source_kind: kind.to_owned(),
                    resource_path: resource.path.clone(),
                    item_path: node.key.clone(),
                    dialect: fold_dialect_for_m_kind(kind),
                    columns: Vec::new(),
                    plan: FoldPlan::new(),
                    broken_reason: None,
                };
                let empty = TableValue::empty(Vec::new())?.with_fold(Some(handle));
                MValue::Table(empty)
            } else {
                MValue::Null
            };
            rows.push(vec![
                Lazy::Value(MValue::text(node.name.clone())),
                Lazy::Value(data_val),
                Lazy::Value(MValue::text(item_label)),
                Lazy::Value(MValue::text(kind_label)),
                Lazy::Value(MValue::Logical(node.is_leaf)),
            ]);
        }
        Ok(MValue::Table(TableValue::from_rows(names, rows)?))
    }

    fn execute_folded(
        &self,
        handle: &FoldHandle,
        row_limit: Option<usize>,
    ) -> Result<NativeQueryResult, MError> {
        let mut params = BTreeMap::new();
        match handle.source_kind.as_str() {
            "sql" | "postgres" | "mysql" => {
                let mut parts = handle.resource_path.splitn(2, ['/', ';']);
                if let Some(srv) = parts.next() {
                    params.insert("server".to_owned(), srv.to_owned());
                }
                if let Some(db) = parts.next() {
                    params.insert("database".to_owned(), db.to_owned());
                }
            }
            "snowflake" | "dataverse" | "xmla" => {
                params.insert("server".to_owned(), handle.resource_path.clone());
            }
            "databricks" => {
                params.insert("host".to_owned(), handle.resource_path.clone());
            }
            "bigquery" => {
                params.insert("project".to_owned(), handle.resource_path.clone());
            }
            _ => {
                params.insert("url".to_owned(), handle.resource_path.clone());
            }
        }
        self.check_consent(&handle.source_kind, &params)?;

        let reg_key = connect_key_for_m_kind(&handle.source_kind);
        let connector = self
            .registry
            .get(reg_key)
            .map_err(|e| MError::expression(e.to_string()))?;
        let resource = connector
            .resource(&params)
            .map_err(|e| MError::expression(e.to_string()))?;
        let cred = self.credentials.get(&resource);
        let cancel = CancellationToken::default();
        let diag = Diagnostics::default();
        let ctx = ConnectContext {
            credential: cred,
            cancel,
            diagnostics: &diag,
        };
        let mut plan = to_connect_plan(&handle.plan);
        if let Some(limit) = row_limit {
            plan.steps.push(QStep::Take(limit));
        }
        let req = ExecRequest {
            item: handle.item_path.clone(),
            plan,
            row_limit,
        };
        let res = connector
            .execute(&params, &req, &ctx)
            .map_err(|e| MError::expression(e.to_string()))?;
        Ok(from_connect_table(
            &res.table,
            res.folded_steps,
            res.native_query,
        ))
    }

    fn inspect_folding(&self, handle: &FoldHandle) -> Result<FoldInspection, MError> {
        Ok(inspect_handle_offline(handle))
    }
}

fn connect_key_for_m_kind(kind: &str) -> &str {
    match kind {
        "sql" => "SQL",
        "postgres" => "PostgreSQL",
        "mysql" => "MySQL",
        "snowflake" => "Snowflake",
        "databricks" => "Databricks",
        "bigquery" => "BigQuery",
        "odata" => "OData",
        "dataverse" => "Dataverse",
        "xmla" => "AnalysisServices",
        "sharepoint" => "SharePoint",
        "azure_blobs" | "azure_datalake" => "AzureStorage",
        "gsheets" => "GoogleSheets",
        "rest" => "Web",
        other => other,
    }
}

fn fold_dialect_for_m_kind(kind: &str) -> FoldDialect {
    match kind {
        "sql" => FoldDialect::TSql,
        "postgres" => FoldDialect::Postgres,
        "mysql" => FoldDialect::MySql,
        "snowflake" => FoldDialect::Snowflake,
        "bigquery" => FoldDialect::BigQuery,
        "databricks" => FoldDialect::Databricks,
        "odata" | "dataverse" => FoldDialect::OData,
        _ => FoldDialect::Generic,
    }
}

/// Inspects query folding on `handle` purely offline (no network call) using the
/// multi-dialect SQL & OData folding compilers from `openbi-connect`.
#[must_use]
pub fn inspect_handle_offline(handle: &FoldHandle) -> FoldInspection {
    let total_steps = handle.plan.steps.len();
    let plan = to_connect_plan(&handle.plan);

    if handle.dialect == FoldDialect::OData {
        let base_url = if handle.resource_path.is_empty() {
            "https://service/EntitySet".to_owned()
        } else {
            let entity = handle
                .item_path
                .last()
                .map(String::as_str)
                .unwrap_or("EntitySet");
            format!("{}/{entity}", handle.resource_path.trim_end_matches('/'))
        };
        let compiled = compile_odata(&base_url, &plan);
        let status = if handle.broken_reason.is_some() {
            if compiled.folded_steps > 0 {
                FoldStatus::Partial
            } else {
                FoldStatus::NotFolded
            }
        } else if total_steps == 0 || compiled.folded_steps == total_steps {
            FoldStatus::Folded
        } else if compiled.folded_steps > 0 {
            FoldStatus::Partial
        } else {
            FoldStatus::NotFolded
        };
        let break_reason = handle.broken_reason.clone().or_else(|| {
            if compiled.folded_steps < total_steps {
                Some(format!(
                    "Step {} cannot be folded to OData v4; remaining steps execute locally.",
                    compiled.folded_steps + 1
                ))
            } else {
                None
            }
        });
        return FoldInspection {
            status,
            folded_steps: compiled.folded_steps,
            total_steps,
            native_query: Some(compiled.url),
            break_reason,
        };
    }

    let sql_dialect = match handle.dialect {
        FoldDialect::TSql => SqlDialect::TSql,
        FoldDialect::Postgres => SqlDialect::Postgres,
        FoldDialect::MySql => SqlDialect::MySql,
        FoldDialect::Snowflake => SqlDialect::Snowflake,
        FoldDialect::BigQuery => SqlDialect::BigQuery,
        FoldDialect::Databricks => SqlDialect::Databricks,
        FoldDialect::OData | FoldDialect::Generic => {
            return FoldInspection {
                status: FoldStatus::NotFolded,
                folded_steps: 0,
                total_steps,
                native_query: None,
                break_reason: handle.broken_reason.clone().or_else(|| {
                    Some(format!(
                        "Connector '{}' does not support native query folding.",
                        handle.source_kind
                    ))
                }),
            };
        }
    };

    let default_schema = match sql_dialect {
        SqlDialect::TSql => "dbo",
        SqlDialect::Postgres | SqlDialect::Snowflake => "public",
        _ => "default",
    };
    let (schema_name, table_name) = match handle.item_path.as_slice() {
        [s, t] => (s.clone(), t.clone()),
        [t] => (default_schema.to_owned(), t.clone()),
        _ => (default_schema.to_owned(), "Table".to_owned()),
    };
    let cols: Vec<String> = if handle.columns.is_empty() {
        vec!["Id".to_owned()]
    } else {
        handle.columns.clone()
    };
    let compiled = if sql_dialect == SqlDialect::TSql {
        folding::fold(&schema_name, &table_name, &cols, &plan, None, &|_| None)
    } else {
        compile_for_dialect(sql_dialect, Some(&schema_name), &table_name, &cols, &plan)
    };

    let status = if handle.broken_reason.is_some() {
        if compiled.folded_steps > 0 {
            FoldStatus::Partial
        } else {
            FoldStatus::NotFolded
        }
    } else if total_steps == 0 || compiled.folded_steps == total_steps {
        FoldStatus::Folded
    } else if compiled.folded_steps > 0 {
        FoldStatus::Partial
    } else {
        FoldStatus::NotFolded
    };

    let break_reason = handle.broken_reason.clone().or_else(|| {
        if compiled.folded_steps < total_steps {
            Some(format!(
                "Step {} cannot be folded to T-SQL; remaining steps execute locally.",
                compiled.folded_steps + 1
            ))
        } else {
            None
        }
    });

    FoldInspection {
        status,
        folded_steps: compiled.folded_steps,
        total_steps,
        native_query: Some(compiled.sql),
        break_reason,
    }
}

/// Converts a `pbi_m::FoldPlan` into an `openbi-connect` [`QueryPlan`].
#[must_use]
pub fn to_connect_plan(plan: &FoldPlan) -> QueryPlan {
    let steps = plan
        .steps
        .iter()
        .map(|s| match s {
            FoldStep::SelectColumns(cols) => QStep::SelectColumns(cols.clone()),
            FoldStep::RenameColumns(pairs) => QStep::RenameColumns(pairs.clone()),
            FoldStep::Filter(expr) => QStep::Filter(to_connect_expr(expr)),
            FoldStep::Sort(keys) => QStep::Sort(keys.clone()),
            FoldStep::Skip(n) => QStep::Skip(*n),
            FoldStep::Take(n) => QStep::Take(*n),
            FoldStep::Distinct => QStep::Distinct,
            FoldStep::AddColumn(name, expr) => {
                QStep::AddColumn(name.clone(), to_connect_expr(expr))
            }
            FoldStep::TransformTypes(pairs) => QStep::TransformType(
                pairs
                    .iter()
                    .map(|(c, t)| (c.clone(), parse_connect_type(t)))
                    .collect(),
            ),
            FoldStep::Group(keys, aggs) => QStep::Group(
                keys.clone(),
                aggs.iter()
                    .map(|a| Agg {
                        name: a.name.clone(),
                        func: match a.func {
                            FoldAggFn::Sum => AggFn::Sum,
                            FoldAggFn::Count => AggFn::Count,
                            FoldAggFn::CountRows => AggFn::CountRows,
                            FoldAggFn::Min => AggFn::Min,
                            FoldAggFn::Max => AggFn::Max,
                            FoldAggFn::Avg => AggFn::Avg,
                            FoldAggFn::CountDistinct => AggFn::CountDistinct,
                        },
                        column: a.column.clone(),
                    })
                    .collect(),
            ),
            FoldStep::Join {
                right_item,
                left_keys,
                right_keys,
                kind,
                prefix,
            } => QStep::Join {
                right_item: right_item.clone(),
                left_keys: left_keys.clone(),
                right_keys: right_keys.clone(),
                kind: match kind {
                    FoldJoinKind::Inner => QJoinKind::Inner,
                    FoldJoinKind::LeftOuter => QJoinKind::LeftOuter,
                },
                prefix: prefix.clone(),
            },
            FoldStep::StopFolding => QStep::StopFolding,
        })
        .collect();
    QueryPlan { steps }
}

fn to_connect_expr(expr: &FoldExpr) -> QExpr {
    match expr {
        FoldExpr::Col(c) => QExpr::Col(c.clone()),
        FoldExpr::Lit(v) => QExpr::Lit(to_connect_value(v)),
        FoldExpr::Bin(a, op, b) => QExpr::Bin(
            Box::new(to_connect_expr(a)),
            match op {
                FoldBinOp::Eq => BinOp::Eq,
                FoldBinOp::Ne => BinOp::Ne,
                FoldBinOp::Lt => BinOp::Lt,
                FoldBinOp::Le => BinOp::Le,
                FoldBinOp::Gt => BinOp::Gt,
                FoldBinOp::Ge => BinOp::Ge,
                FoldBinOp::And => BinOp::And,
                FoldBinOp::Or => BinOp::Or,
                FoldBinOp::Add => BinOp::Add,
                FoldBinOp::Sub => BinOp::Sub,
                FoldBinOp::Mul => BinOp::Mul,
                FoldBinOp::Div => BinOp::Div,
                FoldBinOp::Concat => BinOp::Concat,
            },
            Box::new(to_connect_expr(b)),
        ),
        FoldExpr::Not(a) => QExpr::Not(Box::new(to_connect_expr(a))),
        FoldExpr::IsNull(a) => QExpr::IsNull(Box::new(to_connect_expr(a))),
        FoldExpr::Contains(a, s) => QExpr::Contains(Box::new(to_connect_expr(a)), s.clone()),
        FoldExpr::StartsWith(a, s) => QExpr::StartsWith(Box::new(to_connect_expr(a)), s.clone()),
        FoldExpr::If(c, t, e) => QExpr::If(
            Box::new(to_connect_expr(c)),
            Box::new(to_connect_expr(t)),
            Box::new(to_connect_expr(e)),
        ),
        FoldExpr::Cast(a, t) => QExpr::Cast(Box::new(to_connect_expr(a)), parse_connect_type(t)),
        FoldExpr::Upper(a) => QExpr::Upper(Box::new(to_connect_expr(a))),
        FoldExpr::Opaque(name, a) => QExpr::Opaque(name.clone(), Box::new(to_connect_expr(a))),
    }
}

fn parse_connect_type(t: &str) -> DataType {
    match t.trim().to_ascii_lowercase().as_str() {
        "int64" | "integer" | "whole number" => DataType::Int64,
        "number" | "double" | "float64" | "decimal" => DataType::Number,
        "logical" | "boolean" | "bool" => DataType::Logical,
        "text" | "string" => DataType::Text,
        "date" => DataType::Date,
        "time" => DataType::Time,
        "datetime" => DataType::DateTime,
        "binary" => DataType::Binary,
        _ => DataType::Any,
    }
}

fn to_connect_value(v: &MValue) -> CValue {
    match v.plain() {
        MValue::Null => CValue::Null,
        MValue::Logical(b) => CValue::Logical(*b),
        MValue::Number(n) => CValue::Number(*n),
        MValue::Text(s) => CValue::Text(s.to_string()),
        MValue::Date(d) => CValue::Date(*d),
        MValue::DateTime(dt) => CValue::DateTime(*dt),
        other => CValue::Text(format!("{other:?}")),
    }
}

fn from_connect_value(v: &CValue) -> MValue {
    match v {
        CValue::Null => MValue::Null,
        CValue::Logical(b) => MValue::Logical(*b),
        CValue::Int64(n) => MValue::Number(*n as f64),
        CValue::Number(n) => MValue::Number(*n),
        CValue::Decimal(s) => MValue::Number(s.parse().unwrap_or(0.0)),
        CValue::Text(s) => MValue::text(s.clone()),
        CValue::Date(d) => MValue::Date(*d),
        CValue::Time(t) => MValue::Time(*t),
        CValue::DateTime(dt) => MValue::DateTime(*dt),
        CValue::Binary(b) => MValue::Binary(pbi_m::BinaryValue::from_bytes(b.clone())),
        CValue::Error(_) => MValue::Null,
    }
}

/// Converts an `openbi-connect` [`CTable`] into a [`NativeQueryResult`].
#[must_use]
pub fn from_connect_table(
    table: &CTable,
    folded_steps: usize,
    native_query: Option<String>,
) -> NativeQueryResult {
    let columns = table
        .schema
        .columns
        .iter()
        .map(|c| c.name.clone())
        .collect();
    let rows = table
        .rows
        .iter()
        .map(|row| row.iter().map(from_connect_value).collect())
        .collect();
    NativeQueryResult {
        columns,
        rows,
        folded_steps,
        native_query,
    }
}
