pub mod azure_storage;
pub mod cloud_sql;
pub mod gsheets;
pub mod http_odata;
pub mod mysql;
pub mod postgres;
pub mod rest;
pub mod sharepoint;
pub mod sql;
pub mod xmla;

use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};
use chrono::NaiveDate;

/// Built-in offline sample source (like Power BI's bundled sample data), used
/// by the demo screen and the self-test. It does not fold: every plan step
/// runs in the local engine.
#[derive(Debug)]
pub struct SampleConnector;

pub fn sample_tables() -> Vec<(&'static str, Table)> {
    let regions = ["Norte", "Sul", "Sudeste", "Nordeste", "Centro-Oeste"];
    let products = [
        "Notebook", "Monitor", "Teclado", "Mouse", "Headset", "Webcam",
    ];
    let mut sales = vec![];
    let base_date = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap_or(NaiveDate::MIN);
    for i in 0..500i64 {
        let d = base_date + chrono::Duration::days(i % 365);
        sales.push(vec![
            Value::Int64(1000 + i),
            Value::Date(d),
            Value::text(regions[(i as usize * 7) % regions.len()]),
            Value::text(products[(i as usize * 3) % products.len()]),
            Value::Int64(1 + (i * 13) % 9),
            if i % 41 == 0 {
                Value::Null
            } else {
                Value::Decimal(format!("{}.{:02}", 50 + (i * 37) % 900, (i * 7) % 100))
            },
        ]);
    }
    let sales = Table::new(
        Schema {
            columns: vec![
                Column {
                    name: "OrderID".into(),
                    data_type: DataType::Int64,
                    nullable: false,
                },
                Column::new("OrderDate", DataType::Date),
                Column::new("Region", DataType::Text),
                Column::new("Product", DataType::Text),
                Column::new("Quantity", DataType::Int64),
                Column::new("UnitPrice", DataType::Decimal),
            ],
            keys: vec![vec!["OrderID".into()]],
        },
        sales,
    );
    let region_rows = regions
        .iter()
        .enumerate()
        .map(|(i, r)| {
            vec![
                Value::text(*r),
                Value::text(["N", "S", "SE", "NE", "CO"][i]),
                Value::Int64([18_000, 30_000, 89_000, 57_000, 16_000][i]),
            ]
        })
        .collect();
    let regions_t = Table::new(
        Schema::new(vec![
            Column::new("Region", DataType::Text),
            Column::new("Code", DataType::Text),
            Column::new("Population(k)", DataType::Int64),
        ]),
        region_rows,
    );
    vec![("Sales", sales), ("Regions", regions_t)]
}

impl Connector for SampleConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: "Sample".into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "Sample data".into(),
                category: "Other".into(),
                description: "Built-in offline sample tables".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::Anonymous],
            capabilities: Capabilities {
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![],
        }
    }
    fn resource(&self, _p: &ConnectionParams) -> Result<DataSourceRef> {
        Ok(DataSourceRef::new("Sample", "builtin"))
    }
    fn test_connection(&self, _p: &ConnectionParams, _c: &Context) -> Result<()> {
        Ok(())
    }
    fn navigate(&self, _p: &ConnectionParams, _c: &Context) -> Result<NavNode> {
        Ok(NavNode::folder(
            "Sample",
            vec![],
            ItemKind::Database,
            sample_tables()
                .iter()
                .map(|(n, _)| NavNode::leaf(n, vec![n.to_string()], ItemKind::Table))
                .collect(),
        ))
    }
    fn schema(&self, _p: &ConnectionParams, item: &[String], _c: &Context) -> Result<Schema> {
        let name = item.last().cloned().unwrap_or_default();
        sample_tables()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t.schema)
            .ok_or_else(|| ConnectorError::Expression(format!("no sample table {name}")))
    }
    fn execute(
        &self,
        _p: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context,
    ) -> Result<ExecOutcome> {
        ctx.cancel.check()?;
        let name = req.item.last().cloned().unwrap_or_default();
        let mut t = sample_tables()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t)
            .ok_or_else(|| ConnectorError::Expression(format!("no sample table {name}")))?;
        if req.plan.steps.is_empty()
            && let Some(l) = req.row_limit
        {
            t.rows.truncate(l);
        }
        Ok(ExecOutcome {
            table: t,
            folded_steps: 0,
            native_query: None,
            requests: 1,
            bytes: 0,
        })
    }
}
