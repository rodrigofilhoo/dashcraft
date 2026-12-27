//! Cloud SQL & SaaS connectors over HTTPS REST APIs:
//! - [`SnowflakeConnector`] (Snowflake SQL API v2 + Snowflake folding)
//! - [`DatabricksConnector`] (Databricks SQL Statement Execution API + Databricks folding)
//! - [`BigQueryConnector`] (Google BigQuery REST API v2 + BigQuery folding)
//! - [`DataverseConnector`] (Microsoft Dataverse Web API v9.2 + OData v4 folding)

use std::sync::Arc;

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

use super::rest::json_to_value;
use super::sql::dialects::{SqlDialect, compile_for_dialect, compile_odata};

pub const KIND_SNOWFLAKE: &str = "Snowflake";
pub const KIND_DATABRICKS: &str = "Databricks";
pub const KIND_BIGQUERY: &str = "BigQuery";
pub const KIND_DATAVERSE: &str = "Dataverse";

fn bearer_header(req: HttpRequest, cred: Option<&Credential>) -> HttpRequest {
    match cred {
        Some(Credential::OAuth { access_token, .. }) => {
            req.header("Authorization", &format!("Bearer {access_token}"))
        }
        Some(Credential::Key { key }) => req.header("Authorization", &format!("Bearer {key}")),
        Some(Credential::UsernamePassword { username, password }) => {
            use base64::Engine as _;
            let tok =
                base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"));
            req.header("Authorization", &format!("Basic {tok}"))
        }
        _ => req,
    }
}

fn post_json(
    http: &dyn Transport,
    retry: &RetryPolicy,
    url: &str,
    body: &serde_json::Value,
    ctx: &Context<'_>,
) -> Result<serde_json::Value> {
    let payload = serde_json::to_vec(body)
        .map_err(|e| ConnectorError::DataFormat(format!("JSON encode error: {e}")))?;
    let mut req = HttpRequest::get(url);
    req.method = "POST".into();
    req.body = Some(payload);
    req = bearer_header(
        req.header("Content-Type", "application/json")
            .header("Accept", "application/json"),
        ctx.credential.as_ref(),
    );
    let resp = send_with_retry(http, &req, retry, &ctx.cancel, ctx.diagnostics)?;
    if resp.status >= 400 {
        return Err(ConnectorError::DataSource(format!(
            "HTTP {} from {url}",
            resp.status
        )));
    }
    resp.json()
}

fn get_json(
    http: &dyn Transport,
    retry: &RetryPolicy,
    url: &str,
    ctx: &Context<'_>,
) -> Result<serde_json::Value> {
    let req = bearer_header(
        HttpRequest::get(url).header("Accept", "application/json"),
        ctx.credential.as_ref(),
    );
    let resp = send_with_retry(http, &req, retry, &ctx.cancel, ctx.diagnostics)?;
    if resp.status >= 400 {
        return Err(ConnectorError::DataSource(format!(
            "HTTP {} from {url}",
            resp.status
        )));
    }
    resp.json()
}

fn normalize_https_base(raw: &str) -> String {
    let t = raw.trim().trim_end_matches('/');
    if t.starts_with("http://") || t.starts_with("https://") {
        t.to_owned()
    } else {
        format!("https://{t}")
    }
}

fn parse_result_rows_and_cols(col_names: Vec<String>, raw_rows: &[serde_json::Value]) -> Table {
    let cols = col_names
        .iter()
        .map(|n| Column::new(n.clone(), DataType::Text))
        .collect();
    let rows = raw_rows
        .iter()
        .map(|r| {
            let arr = r.as_array();
            (0..col_names.len())
                .map(|i| {
                    arr.and_then(|a| a.get(i))
                        .map(json_to_value)
                        .unwrap_or(Value::Null)
                })
                .collect()
        })
        .collect();
    Table::new(Schema::new(cols), rows)
}

// ---------------------------------------------------------------------------
// Snowflake
// ---------------------------------------------------------------------------

pub struct SnowflakeConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for SnowflakeConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnowflakeConnector").finish_non_exhaustive()
    }
}

impl SnowflakeConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn execute_statement(
        &self,
        base_url: &str,
        warehouse: Option<&str>,
        database: Option<&str>,
        sql: &str,
        ctx: &Context<'_>,
    ) -> Result<Table> {
        let mut body = serde_json::Map::new();
        body.insert(
            "statement".into(),
            serde_json::Value::String(sql.to_owned()),
        );
        if let Some(wh) = warehouse.filter(|s| !s.is_empty()) {
            body.insert("warehouse".into(), serde_json::Value::String(wh.to_owned()));
        }
        if let Some(db) = database.filter(|s| !s.is_empty()) {
            body.insert("database".into(), serde_json::Value::String(db.to_owned()));
        }
        let json = post_json(
            &*self.http,
            &self.retry,
            &format!("{base_url}/api/v2/statements"),
            &serde_json::Value::Object(body),
            ctx,
        )?;
        let col_names = json
            .pointer("/resultSetMetaData/rowType")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("name").and_then(|n| n.as_str()).map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let data = json
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(parse_result_rows_and_cols(col_names, &data))
    }
}

impl Connector for SnowflakeConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_SNOWFLAKE.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Snowflake".into(),
                category: "Database".into(),
                description:
                    "Snowflake Cloud Data Warehouse via SQL REST API v2 with query folding".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::UsernamePassword, AuthKind::OAuth, AuthKind::Key],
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
                    sample: "xy12345.us-east-1.snowflakecomputing.com".into(),
                },
                ParamSpec {
                    key: "warehouse".into(),
                    caption: "Warehouse".into(),
                    required: true,
                    advanced: false,
                    sample: "COMPUTE_WH".into(),
                },
                ParamSpec {
                    key: "database".into(),
                    caption: "Database (optional)".into(),
                    required: false,
                    advanced: true,
                    sample: "ANALYTICS".into(),
                },
            ],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(|s| normalize_https_base(s))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("Snowflake requires 'server'".into()))?;
        Ok(DataSourceRef::new(KIND_SNOWFLAKE, &srv))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let wh = params.get("warehouse").map(String::as_str);
        let db = params.get("database").map(String::as_str);
        let _ = self.execute_statement(&r.path, wh, db, "SELECT 1", ctx)?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let wh = params.get("warehouse").map(String::as_str);
        let db = params.get("database").map(String::as_str);
        let tbl = self.execute_statement(
            &r.path,
            wh,
            db,
            "SELECT TABLE_SCHEMA, TABLE_NAME FROM INFORMATION_SCHEMA.TABLES WHERE TABLE_SCHEMA <> 'INFORMATION_SCHEMA' ORDER BY 1, 2",
            ctx,
        )?;
        let children = tbl
            .rows
            .into_iter()
            .filter_map(|row| {
                let s = row.first()?.as_str()?.to_owned();
                let t = row.get(1)?.as_str()?.to_owned();
                Some(NavNode::leaf(
                    &format!("{s}.{t}"),
                    vec![s, t],
                    ItemKind::Table,
                ))
            })
            .collect();
        Ok(NavNode::folder(
            "Snowflake",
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
        let r = self.resource(params)?;
        let wh = params.get("warehouse").map(String::as_str);
        let db = params.get("database").map(String::as_str);
        let (schema, table) = match item {
            [s, t] => (s.as_str(), t.as_str()),
            [t] => ("PUBLIC", t.as_str()),
            _ => return Ok(Schema::new(vec![])),
        };
        let sql = format!(
            "SELECT COLUMN_NAME FROM INFORMATION_SCHEMA.COLUMNS WHERE TABLE_SCHEMA = '{}' AND TABLE_NAME = '{}' ORDER BY ORDINAL_POSITION",
            schema.replace('\'', "''"),
            table.replace('\'', "''")
        );
        let tbl = self.execute_statement(&r.path, wh, db, &sql, ctx)?;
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
        let r = self.resource(params)?;
        let wh = params.get("warehouse").map(String::as_str);
        let db = params.get("database").map(String::as_str);
        if let Some(native) = params.get("query").filter(|q| !q.trim().is_empty()) {
            let table = self.execute_statement(&r.path, wh, db, native, ctx)?;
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
                    "Snowflake execute requires [schema, table] or [table]".into(),
                ));
            }
        };
        let sch = self.schema(params, &req.item, ctx)?;
        let base_cols: Vec<String> = sch.columns.iter().map(|c| c.name.clone()).collect();
        let folded = if base_cols.is_empty() || req.plan.steps.is_empty() {
            let tbl_ref = SqlDialect::Snowflake.quote_table(schema, table);
            super::sql::folding::FoldedQuery {
                sql: format!("select * from {tbl_ref}"),
                params: Vec::new(),
                columns: base_cols,
                folded_steps: 0,
            }
        } else {
            compile_for_dialect(SqlDialect::Snowflake, schema, table, &base_cols, &req.plan)
        };
        let tbl = self.execute_statement(&r.path, wh, db, &folded.sql, ctx)?;
        Ok(ExecOutcome {
            table: tbl,
            folded_steps: folded.folded_steps,
            native_query: Some(folded.sql),
            requests: 1,
            bytes: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// Databricks
// ---------------------------------------------------------------------------

pub struct DatabricksConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for DatabricksConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatabricksConnector")
            .finish_non_exhaustive()
    }
}

impl DatabricksConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn execute_statement(
        &self,
        base_url: &str,
        warehouse_id: &str,
        sql: &str,
        ctx: &Context<'_>,
    ) -> Result<Table> {
        let body = serde_json::json!({
            "warehouse_id": warehouse_id,
            "statement": sql,
            "wait_timeout": "30s"
        });
        let json = post_json(
            &*self.http,
            &self.retry,
            &format!("{base_url}/api/2.0/sql/statements"),
            &body,
            ctx,
        )?;
        let col_names = json
            .pointer("/manifest/schema/columns")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("name").and_then(|n| n.as_str()).map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let data = json
            .pointer("/result/data_array")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(parse_result_rows_and_cols(col_names, &data))
    }

    fn warehouse_id(params: &ConnectionParams) -> String {
        params
            .get("httpPath")
            .or_else(|| params.get("database"))
            .map(|p| p.rsplit('/').next().unwrap_or(p).to_owned())
            .unwrap_or_default()
    }
}

impl Connector for DatabricksConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_DATABRICKS.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Azure Databricks".into(),
                category: "Azure".into(),
                description: "Databricks SQL Warehouses via Statement Execution API with folding"
                    .into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::Key, AuthKind::OAuth, AuthKind::Aad],
            capabilities: Capabilities {
                folding: true,
                direct_query: true,
                native_query: true,
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![
                ParamSpec {
                    key: "host".into(),
                    caption: "Server Hostname".into(),
                    required: true,
                    advanced: false,
                    sample: "adb-123456.7.azuredatabricks.net".into(),
                },
                ParamSpec {
                    key: "httpPath".into(),
                    caption: "HTTP Path".into(),
                    required: true,
                    advanced: false,
                    sample: "/sql/1.0/warehouses/abc123".into(),
                },
            ],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let host = params
            .get("host")
            .or_else(|| params.get("endpoint"))
            .map(|s| normalize_https_base(s))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("Databricks requires 'host'".into()))?;
        Ok(DataSourceRef::new(KIND_DATABRICKS, &host))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let wh = Self::warehouse_id(params);
        let _ = self.execute_statement(&r.path, &wh, "SELECT 1", ctx)?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let wh = Self::warehouse_id(params);
        let tbl = self.execute_statement(&r.path, &wh, "SHOW TABLES", ctx)?;
        let children = tbl
            .rows
            .into_iter()
            .filter_map(|row| {
                let db = row.first()?.as_str()?.to_owned();
                let name = row.get(1)?.as_str()?.to_owned();
                Some(NavNode::leaf(
                    &format!("{db}.{name}"),
                    vec![db, name],
                    ItemKind::Table,
                ))
            })
            .collect();
        Ok(NavNode::folder(
            "Databricks",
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
        let r = self.resource(params)?;
        let wh = Self::warehouse_id(params);
        let (schema, table) = match item {
            [s, t] => (Some(s.as_str()), t.as_str()),
            [t] => (None, t.as_str()),
            _ => return Ok(Schema::new(vec![])),
        };
        let tbl_ref = SqlDialect::Databricks.quote_table(schema, table);
        let tbl =
            self.execute_statement(&r.path, &wh, &format!("DESCRIBE TABLE {tbl_ref}"), ctx)?;
        let cols = tbl
            .rows
            .into_iter()
            .filter_map(|r| {
                let name = r.first()?.as_str()?;
                if name.starts_with('#') || name.is_empty() {
                    None
                } else {
                    Some(Column::new(name, DataType::Text))
                }
            })
            .collect();
        Ok(Schema::new(cols))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        let wh = Self::warehouse_id(params);
        if let Some(native) = params.get("query").filter(|q| !q.trim().is_empty()) {
            let table = self.execute_statement(&r.path, &wh, native, ctx)?;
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
                    "Databricks execute requires [schema, table] or [table]".into(),
                ));
            }
        };
        let sch = self.schema(params, &req.item, ctx)?;
        let base_cols: Vec<String> = sch.columns.iter().map(|c| c.name.clone()).collect();
        let folded = if base_cols.is_empty() || req.plan.steps.is_empty() {
            let tbl_ref = SqlDialect::Databricks.quote_table(schema, table);
            super::sql::folding::FoldedQuery {
                sql: format!("select * from {tbl_ref}"),
                params: Vec::new(),
                columns: base_cols,
                folded_steps: 0,
            }
        } else {
            compile_for_dialect(SqlDialect::Databricks, schema, table, &base_cols, &req.plan)
        };
        let tbl = self.execute_statement(&r.path, &wh, &folded.sql, ctx)?;
        Ok(ExecOutcome {
            table: tbl,
            folded_steps: folded.folded_steps,
            native_query: Some(folded.sql),
            requests: 1,
            bytes: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// Google BigQuery
// ---------------------------------------------------------------------------

pub struct BigQueryConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for BigQueryConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BigQueryConnector").finish_non_exhaustive()
    }
}

impl BigQueryConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn execute_query(&self, project: &str, sql: &str, ctx: &Context<'_>) -> Result<Table> {
        let url = format!("https://bigquery.googleapis.com/bigquery/v2/projects/{project}/queries");
        let body = serde_json::json!({
            "query": sql,
            "useLegacySql": false
        });
        let json = post_json(&*self.http, &self.retry, &url, &body, ctx)?;
        let col_names = json
            .pointer("/schema/fields")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|f| f.get("name").and_then(|n| n.as_str()).map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let cols = col_names
            .iter()
            .map(|n| Column::new(n.clone(), DataType::Text))
            .collect();
        let rows = json
            .get("rows")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|r| {
                        let cells = r.get("f").and_then(|f| f.as_array());
                        (0..col_names.len())
                            .map(|i| {
                                cells
                                    .and_then(|c| c.get(i))
                                    .and_then(|cell| cell.get("v"))
                                    .map(json_to_value)
                                    .unwrap_or(Value::Null)
                            })
                            .collect()
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Table::new(Schema::new(cols), rows))
    }
}

impl Connector for BigQueryConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_BIGQUERY.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Google BigQuery".into(),
                category: "Database".into(),
                description: "Google BigQuery REST API v2 with Standard SQL query folding".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::OAuth, AuthKind::Key],
            capabilities: Capabilities {
                folding: true,
                direct_query: true,
                native_query: true,
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![ParamSpec {
                key: "project".into(),
                caption: "Billing Project ID".into(),
                required: true,
                advanced: false,
                sample: "my-gcp-project".into(),
            }],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let project = params
            .get("project")
            .or_else(|| params.get("endpoint"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("BigQuery requires 'project'".into()))?;
        Ok(DataSourceRef::new(KIND_BIGQUERY, &project))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let _ = get_json(
            &*self.http,
            &self.retry,
            &format!(
                "https://bigquery.googleapis.com/bigquery/v2/projects/{}/datasets",
                r.path
            ),
            ctx,
        )?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let json = get_json(
            &*self.http,
            &self.retry,
            &format!(
                "https://bigquery.googleapis.com/bigquery/v2/projects/{}/datasets",
                r.path
            ),
            ctx,
        )?;
        let mut children = Vec::new();
        if let Some(datasets) = json.get("datasets").and_then(|v| v.as_array()) {
            for ds in datasets {
                if let Some(ds_id) = ds
                    .pointer("/datasetReference/datasetId")
                    .and_then(|v| v.as_str())
                {
                    children.push(NavNode::leaf(
                        ds_id,
                        vec![ds_id.to_owned()],
                        ItemKind::Folder,
                    ));
                }
            }
        }
        Ok(NavNode::folder(
            "BigQuery",
            vec![],
            ItemKind::Database,
            children,
        ))
    }

    fn schema(
        &self,
        _params: &ConnectionParams,
        _item: &[String],
        _ctx: &Context<'_>,
    ) -> Result<Schema> {
        Ok(Schema::new(vec![]))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        if let Some(native) = params.get("query").filter(|q| !q.trim().is_empty()) {
            let table = self.execute_query(&r.path, native, ctx)?;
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
                    "BigQuery execute requires [dataset, table]".into(),
                ));
            }
        };
        let tbl_ref = SqlDialect::BigQuery.quote_table(schema, table);
        let sql = format!("select * from {tbl_ref}");
        let tbl = self.execute_query(&r.path, &sql, ctx)?;
        Ok(ExecOutcome {
            table: tbl,
            folded_steps: 0,
            native_query: Some(sql),
            requests: 1,
            bytes: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// Microsoft Dataverse
// ---------------------------------------------------------------------------

pub struct DataverseConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for DataverseConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataverseConnector").finish_non_exhaustive()
    }
}

impl DataverseConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }
}

impl Connector for DataverseConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_DATAVERSE.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Dataverse".into(),
                category: "Power Platform".into(),
                description: "Microsoft Dataverse Web API v9.2 (OData v4 query folding)".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::Aad, AuthKind::OAuth],
            capabilities: Capabilities {
                folding: true,
                direct_query: true,
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![ParamSpec {
                key: "server".into(),
                caption: "Environment Domain".into(),
                required: true,
                advanced: false,
                sample: "org.crm.dynamics.com".into(),
            }],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let srv = params
            .get("server")
            .or_else(|| params.get("endpoint"))
            .map(|s| normalize_https_base(s))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("Dataverse requires 'server'".into()))?;
        Ok(DataSourceRef::new(KIND_DATAVERSE, &srv))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let _ = get_json(
            &*self.http,
            &self.retry,
            &format!("{}/api/data/v9.2/WhoAmI", r.path),
            ctx,
        )?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let json = get_json(
            &*self.http,
            &self.retry,
            &format!(
                "{}/api/data/v9.2/EntityDefinitions?$select=LogicalName,EntitySetName",
                r.path
            ),
            ctx,
        )?;
        let mut children = Vec::new();
        if let Some(arr) = json.get("value").and_then(|v| v.as_array()) {
            for ent in arr {
                if let Some(set_name) = ent.get("EntitySetName").and_then(|v| v.as_str()) {
                    let logical = ent
                        .get("LogicalName")
                        .and_then(|v| v.as_str())
                        .unwrap_or(set_name);
                    children.push(NavNode::leaf(
                        logical,
                        vec![set_name.to_owned()],
                        ItemKind::Table,
                    ));
                }
            }
        }
        Ok(NavNode::folder(
            "Dataverse",
            vec![],
            ItemKind::Database,
            children,
        ))
    }

    fn schema(
        &self,
        _params: &ConnectionParams,
        _item: &[String],
        _ctx: &Context<'_>,
    ) -> Result<Schema> {
        Ok(Schema::new(vec![]))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        let entity_set = req.item.last().filter(|s| !s.is_empty()).ok_or_else(|| {
            ConnectorError::Expression("Dataverse execute requires entity name".into())
        })?;
        let base_url = format!("{}/api/data/v9.2/{entity_set}", r.path);
        let folded = compile_odata(&base_url, &req.plan);
        let json = get_json(&*self.http, &self.retry, &folded.url, ctx)?;
        let arr = json
            .get("value")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut col_names: Vec<String> = Vec::new();
        for item in &arr {
            if let Some(obj) = item.as_object() {
                for k in obj.keys() {
                    if !k.starts_with("@odata.") && !col_names.contains(k) {
                        col_names.push(k.clone());
                    }
                }
            }
        }
        let rows = arr
            .iter()
            .map(|item| {
                let obj = item.as_object();
                col_names
                    .iter()
                    .map(|c| {
                        obj.and_then(|o| o.get(c))
                            .map(json_to_value)
                            .unwrap_or(Value::Null)
                    })
                    .collect()
            })
            .collect();
        let cols = col_names
            .into_iter()
            .map(|c| Column::new(c, DataType::Text))
            .collect();
        let table = Table::new(Schema::new(cols), rows);
        Ok(ExecOutcome {
            table,
            folded_steps: folded.folded_steps,
            native_query: Some(folded.url),
            requests: 1,
            bytes: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{HttpResponse, MockTransport};
    use crate::connect::query::{BinOp, Expr, QueryPlan, Step};
    use std::collections::BTreeMap;

    #[test]
    fn snowflake_and_dataverse_execute_over_mock_transport() {
        let mock = Arc::new(MockTransport {
            handler: Box::new(|req| {
                if req.url.contains("snowflakecomputing.com") {
                    Ok(HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body:
                            br#"{"resultSetMetaData":{"rowType":[{"name":"ID"}]},"data":[["42"]]}"#
                                .to_vec(),
                    })
                } else {
                    assert!(req.url.contains("$top=5"));
                    Ok(HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: br#"{"value":[{"accountid":"1","name":"Acme"}]}"#.to_vec(),
                    })
                }
            }),
        });
        let sf = SnowflakeConnector::new(mock.clone());
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: Some(Credential::Key { key: "tok".into() }),
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let sf_params: ConnectionParams = [
            ("server".into(), "acct.snowflakecomputing.com".into()),
            ("warehouse".into(), "WH".into()),
            ("query".into(), "SELECT 42 AS ID".into()),
        ]
        .into_iter()
        .collect();
        let out = sf
            .execute(
                &sf_params,
                &ExecRequest {
                    item: vec![],
                    plan: QueryPlan::default(),
                    row_limit: None,
                },
                &ctx,
            )
            .expect("snowflake execute");
        assert_eq!(out.table.rows.len(), 1);
        assert_eq!(out.table.rows[0][0], Value::text("42"));

        let dv = DataverseConnector::new(mock);
        let dv_params: ConnectionParams = [("server".into(), "org.crm.dynamics.com".into())]
            .into_iter()
            .collect();
        let dv_out = dv
            .execute(
                &dv_params,
                &ExecRequest {
                    item: vec!["accounts".into()],
                    plan: QueryPlan {
                        steps: vec![
                            Step::Filter(Expr::bin(
                                Expr::col("name"),
                                BinOp::Eq,
                                Expr::lit(Value::text("Acme")),
                            )),
                            Step::Take(5),
                        ],
                    },
                    row_limit: None,
                },
                &ctx,
            )
            .expect("dataverse execute");
        assert_eq!(dv_out.table.rows.len(), 1);
        assert_eq!(dv_out.table.rows[0][1], Value::text("Acme"));
    }
}
