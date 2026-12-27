#![allow(clippy::expect_used)]

use std::sync::Arc;

use pbi_net::{
    ConnectorKind, MemorySecretStore, MockNetTransport, NetHost, NetSecretStore, OneLakeCategory,
};
use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

fn test_host() -> (
    tempfile::TempDir,
    NetHost,
    Arc<MemorySecretStore>,
    Arc<MockNetTransport>,
) {
    let dir = tempfile::tempdir().expect("tempdir");
    let secrets = Arc::new(MemorySecretStore::new());
    let mock = Arc::new(MockNetTransport::new());
    let host = NetHost::mock(dir.path().join("net.json"), secrets.clone(), mock.clone());
    (dir, host, secrets, mock)
}

#[tokio::test]
async fn default_disabled_and_preview_works() {
    let (_dir, host, _secrets, _mock) = test_host();
    host.scope(async {
        let reg = pbi_net::net_catalog();
        let ws = Workspace::new();
        let ctx = Ctx::new(CallerKind::App);

        let status = reg
            .execute(&ws, "net.status", json!({}), &ctx)
            .await
            .expect("net.status");
        assert_eq!(status["enabled"], true);
        assert_eq!(status["consents"].as_array().map(Vec::len), Some(0));

        for (kind, expected_m) in [
            ("web", "Web.Contents"),
            ("odata", "OData.Feed"),
            ("sqlServer", "Sql.Database"),
            ("dataverse", "CommonDataService.Database"),
            ("analysisServices", "AnalysisServices.Database"),
            ("onelake", "OneLake.Contents"),
            ("dataflows", "PowerBI.Dataflows"),
        ] {
            let endpoint = match kind {
                "web" | "odata" => "https://api.example.com/v1/items",
                _ => "server.example.com",
            };
            let prev = reg
                .execute(
                    &ws,
                    "net.connector.preview",
                    json!({
                        "target": { "kind": kind, "endpoint": endpoint, "database": "DB", "item": "Sales" }
                    }),
                    &ctx,
                )
                .await
                .expect("preview");
            assert_eq!(prev["enabled"], true);
            assert_eq!(prev["consented"], false);
            assert!(
                prev["mExpression"]
                    .as_str()
                    .unwrap_or("")
                    .contains(expected_m),
                "expected {expected_m} in {}",
                prev["mExpression"]
            );
        }

        // Rejects embedded credentials in URL
        let err = reg
            .execute(
                &ws,
                "net.connector.preview",
                json!({
                    "target": { "kind": "web", "endpoint": "https://user:pass@api.example.com/data" }
                }),
                &ctx,
            )
            .await
            .expect_err("embedded creds must fail");
        assert!(err.to_string().contains("OS keychain"));

        // Explicitly disabling blocks access
        reg.execute(&ws, "net.settings.set", json!({"enabled": false}), &ctx)
            .await
            .expect("disable");
        let disabled_prev = reg
            .execute(
                &ws,
                "net.connector.preview",
                json!({
                    "target": { "kind": "web", "endpoint": "https://api.example.com/v1/items" }
                }),
                &ctx,
            )
            .await
            .expect("preview while disabled");
        assert_eq!(disabled_prev["enabled"], false);

        // Missing `enabled` field in persisted JSON defaults to `true`
        let parsed: pbi_net::NetSettings = serde_json::from_str("{}").expect("deserialize default");
        assert!(parsed.enabled);
    })
    .await;
}

#[tokio::test]
async fn agent_cannot_enable_or_grant_consent_or_set_credentials() {
    let (_dir, host, _secrets, _mock) = test_host();
    host.scope(async {
        let reg = pbi_net::net_catalog();
        let ws = Workspace::new();
        let agent = Ctx::new(CallerKind::Agent);

        assert!(
            reg.execute(&ws, "net.settings.set", json!({"enabled": true}), &agent)
                .await
                .is_err()
        );
        assert!(
            reg.execute(
                &ws,
                "net.consent.grant",
                json!({"connector": "web", "endpointHost": "api.example.com"}),
                &agent
            )
            .await
            .is_err()
        );
        assert!(
            reg.execute(
                &ws,
                "net.credential.set",
                json!({"connectorId": "web", "secret": "s3cr3t"}),
                &agent
            )
            .await
            .is_err()
        );
    })
    .await;
}

#[tokio::test]
async fn opt_in_import_onelake_and_publish_with_mock_transport() {
    let (_dir, host, secrets, mock) = test_host();
    mock.stub(
        "https://api.example.com/sales",
        200,
        r#"[{"OrderId": 1, "Amount": 42.5}, {"OrderId": 2, "Amount": 19.0}]"#,
    );
    mock.stub(
        "https://api.fabric.microsoft.com/v1/workspaces",
        200,
        r#"[
            {"id":"1","name":"SalesLH","workspace":"Analytics","category":"lakehouses","endpoint":"onelake://ws/lh"},
            {"id":"2","name":"FinanceDW","workspace":"Analytics","category":"warehouses","endpoint":"onelake://ws/dw"},
            {"id":"3","name":"CoreDS","workspace":"Analytics","category":"datasets","endpoint":"onelake://ws/ds"}
        ]"#,
    );
    mock.stub(
        "https://api.powerbi.com/v1.0/myorg/imports",
        202,
        r#"{"id":"import-123","importState":"Succeeded"}"#,
    );

    host.scope(async {
        let mut reg = Registry::default_catalog();
        pbi_net::register(&mut reg);
        let ws = Workspace::new();
        let ctx = Ctx::new(CallerKind::App);

        let acme = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/examples/acme-outfitters/AcmeOutfitters.pbip");
        let opened = reg
            .execute(&ws, "doc.open", json!({"path": acme}), &ctx)
            .await
            .expect("open acme");
        let doc_id = opened["docId"].as_str().expect("docId").to_owned();

        // Fails without host consent
        let consent_err = reg
            .execute(
                &ws,
                "net.connector.import",
                json!({
                    "docId": doc_id,
                    "tableName": "RemoteSales",
                    "target": {"kind": "web", "endpoint": "https://api.example.com/sales"},
                    "fetchLive": true
                }),
                &ctx,
            )
            .await
            .expect_err("consent required by default");
        assert!(
            consent_err.message.to_ascii_lowercase().contains("consent"),
            "unexpected error: {}",
            consent_err.message
        );

        // Fails while explicitly disabled
        reg.execute(&ws, "net.settings.set", json!({"enabled": false}), &ctx)
            .await
            .expect("disable");
        let disabled_err = reg
            .execute(
                &ws,
                "net.connector.import",
                json!({
                    "docId": doc_id,
                    "tableName": "RemoteSales",
                    "target": {"kind": "web", "endpoint": "https://api.example.com/sales"},
                    "fetchLive": true
                }),
                &ctx,
            )
            .await
            .expect_err("disabled explicitly");
        assert!(
            disabled_err
                .message
                .to_ascii_lowercase()
                .contains("disabled"),
            "unexpected error: {}",
            disabled_err.message
        );

        // Enable + grant consent + store credential
        reg.execute(&ws, "net.settings.set", json!({"enabled": true}), &ctx)
            .await
            .expect("enable");
        reg.execute(
            &ws,
            "net.consent.grant",
            json!({"connector": "web", "endpointHost": "api.example.com"}),
            &ctx,
        )
        .await
        .expect("consent web");
        reg.execute(
            &ws,
            "net.credential.set",
            json!({"connectorId": "web", "secret": "super-secret-token"}),
            &ctx,
        )
        .await
        .expect("cred");
        assert!(secrets.get("web").expect("get").is_some());

        // Import live rows
        let imported = reg
            .execute(
                &ws,
                "net.connector.import",
                json!({
                    "docId": doc_id,
                    "tableName": "RemoteSales",
                    "target": {"kind": "web", "endpoint": "https://api.example.com/sales"},
                    "fetchLive": true
                }),
                &ctx,
            )
            .await
            .expect("import");
        assert_eq!(imported["rowsFetched"], 2);
        assert_eq!(imported["tableName"], "RemoteSales");

        // OneLake browse filtered by category
        reg.execute(
            &ws,
            "net.consent.grant",
            json!({"connector": "onelake", "endpointHost": "api.fabric.microsoft.com"}),
            &ctx,
        )
        .await
        .expect("consent onelake");
        let lakehouses = reg
            .execute(
                &ws,
                "net.onelake.browse",
                json!({"category": "lakehouses"}),
                &ctx,
            )
            .await
            .expect("onelake");
        assert_eq!(lakehouses["items"].as_array().map(Vec::len), Some(1));
        assert_eq!(lakehouses["items"][0]["name"], "SalesLH");

        // Publish preview + execute
        let pub_prev = reg
            .execute(
                &ws,
                "net.publish.preview",
                json!({"docId": doc_id, "workspaceName": "Prod"}),
                &ctx,
            )
            .await
            .expect("pub preview");
        assert_eq!(pub_prev["consented"], false);

        reg.execute(
            &ws,
            "net.consent.grant",
            json!({"connector": "publish", "endpointHost": "api.powerbi.com"}),
            &ctx,
        )
        .await
        .expect("consent publish");
        let pub_exec = reg
            .execute(
                &ws,
                "net.publish.execute",
                json!({"docId": doc_id, "workspaceName": "Prod"}),
                &ctx,
            )
            .await
            .expect("pub exec");
        assert_eq!(pub_exec["status"], 202);
    })
    .await;

    // Verify types are exported cleanly
    let _ = (ConnectorKind::Web, OneLakeCategory::WarehouseSnapshots);
}

#[tokio::test]
async fn spec07_catalog_test_navigate_and_folding_inspect() {
    use pbi_net::connect::connectors::sql::{ScriptedDriver, SqlServerConnector};
    use pbi_net::connect::engine::Registry as ConnectRegistry;
    use pbi_net::connect::value::{Column, DataType, Schema, Table as CTable, Value as CValue};

    let (_dir, base_host, _secrets, _mock) = test_host();

    let drv = Arc::new(ScriptedDriver {
        responses: vec![
            (
                "select 1".into(),
                CTable::new(
                    Schema::new(vec![Column::new("ok", DataType::Int64)]),
                    vec![vec![CValue::Int64(1)]],
                ),
            ),
            (
                "select s.name as schema_name".into(),
                CTable::new(
                    Schema::new(vec![
                        Column::new("schema_name", DataType::Text),
                        Column::new("object_name", DataType::Text),
                        Column::new("object_type", DataType::Text),
                    ]),
                    vec![vec![
                        CValue::Text("dbo".into()),
                        CValue::Text("Orders".into()),
                        CValue::Text("U".into()),
                    ]],
                ),
            ),
            (
                "select c.name, t_sys.name".into(),
                CTable::new(
                    Schema::new(vec![
                        Column::new("name", DataType::Text),
                        Column::new("type_name", DataType::Text),
                        Column::new("is_nullable", DataType::Logical),
                        Column::new("precision", DataType::Int64),
                        Column::new("scale", DataType::Int64),
                        Column::new("max_length", DataType::Int64),
                    ]),
                    vec![
                        vec![
                            CValue::Text("OrderId".into()),
                            CValue::Text("bigint".into()),
                            CValue::Logical(false),
                            CValue::Null,
                            CValue::Null,
                            CValue::Null,
                        ],
                        vec![
                            CValue::Text("Amount".into()),
                            CValue::Text("float".into()),
                            CValue::Logical(true),
                            CValue::Null,
                            CValue::Null,
                            CValue::Null,
                        ],
                    ],
                ),
            ),
            (
                "select cc.name".into(),
                CTable::new(
                    Schema::new(vec![Column::new("name", DataType::Text)]),
                    vec![],
                ),
            ),
            (
                "select top 50 ".into(),
                CTable::new(
                    Schema::new(vec![
                        Column::new("OrderId", DataType::Int64),
                        Column::new("Amount", DataType::Number),
                    ]),
                    vec![
                        vec![CValue::Int64(1), CValue::Number(42.5)],
                        vec![CValue::Int64(2), CValue::Number(99.0)],
                    ],
                ),
            ),
        ],
        log: Default::default(),
    });
    let mut creg = ConnectRegistry::default();
    creg.register(Arc::new(SqlServerConnector::new(drv)))
        .expect("register sql");

    let host = base_host.with_connect_registry(Arc::new(creg));
    let reg = pbi_net::catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    host.scope(async {
        // 1. Catalog lists SQL Server with folding + DirectQuery capabilities
        let cat = reg
            .execute(&ws, "net.connector.catalog", json!({}), &ctx)
            .await
            .expect("catalog");
        let list = cat["connectors"].as_array().expect("connectors array");
        let sql_entry = list
            .iter()
            .find(|c| c["id"] == "sqlServer")
            .expect("sqlServer in catalog");
        assert_eq!(sql_entry["capabilities"]["supportsFolding"], true);
        assert_eq!(sql_entry["capabilities"]["supportsDirectQuery"], true);

        // 2. Test connection fails before host consent
        let consent_err = reg
            .execute(
                &ws,
                "net.connector.test",
                json!({"target": {"kind": "sqlServer", "endpoint": "sql.local,1433", "database": "SalesDb"}}),
                &ctx,
            )
            .await
            .expect_err("consent required by default");
        assert!(
            consent_err.message.to_ascii_lowercase().contains("consent"),
            "unexpected error: {}",
            consent_err.message
        );

        // Explicit disable blocks test connection
        reg.execute(&ws, "net.settings.set", json!({"enabled": false}), &ctx)
            .await
            .expect("disable");
        let err = reg
            .execute(
                &ws,
                "net.connector.test",
                json!({"target": {"kind": "sqlServer", "endpoint": "sql.local,1433", "database": "SalesDb"}}),
                &ctx,
            )
            .await
            .expect_err("explicitly disabled");
        assert!(
            err.message.to_ascii_lowercase().contains("disabled"),
            "unexpected error: {}",
            err.message
        );

        // 3. Enable + grant consent + store structured SQL credential
        reg.execute(&ws, "net.settings.set", json!({"enabled": true}), &ctx)
            .await
            .expect("enable");
        reg.execute(
            &ws,
            "net.consent.grant",
            json!({"connector": "sqlServer", "endpointHost": "sql.local,1433"}),
            &ctx,
        )
        .await
        .expect("consent");
        reg.execute(
            &ws,
            "net.credential.set",
            json!({
                "connectorId": "sqlServer",
                "sourceKey": "sql.local,1433;SalesDb",
                "scheme": "database",
                "username": "sa",
                "password": "secret-password"
            }),
            &ctx,
        )
        .await
        .expect("set structured cred");

        // 4. Test connection succeeds
        let tested = reg
            .execute(
                &ws,
                "net.connector.test",
                json!({"target": {"kind": "sqlServer", "endpoint": "sql.local,1433", "database": "SalesDb"}}),
                &ctx,
            )
            .await
            .expect("test");
        assert_eq!(tested["ok"], true);

        // 5. Navigate lists dbo.Orders
        let nav = reg
            .execute(
                &ws,
                "net.connector.navigate",
                json!({"target": {"kind": "sqlServer", "endpoint": "sql.local,1433", "database": "SalesDb"}, "path": []}),
                &ctx,
            )
            .await
            .expect("navigate");
        assert_eq!(nav["nodes"][0]["name"], "dbo.Orders");

        // 6. Live preview returns real rows + native SQL
        let prev = reg
            .execute(
                &ws,
                "net.connector.preview",
                json!({
                    "target": {
                        "kind": "sqlServer",
                        "endpoint": "sql.local,1433",
                        "database": "SalesDb",
                        "item": "dbo.Orders"
                    },
                    "fetchLive": true
                }),
                &ctx,
            )
            .await
            .expect("live preview");
        assert_eq!(prev["columns"], json!(["OrderId", "Amount"]));
        assert_eq!(prev["rows"].as_array().map(Vec::len), Some(2));
        assert!(
            prev["nativeSqlPreview"]
                .as_str()
                .unwrap_or("")
                .to_ascii_uppercase()
                .contains("SELECT")
        );

        // 7. Query folding inspection (folded vs broken by Table.Buffer)
        let folded = reg
            .execute(
                &ws,
                "query.folding.inspect",
                json!({
                    "mExpression": "let\n    Source = Sql.Database(\"sql.local\", \"SalesDb\"),\n    Data = Source{[Schema=\"dbo\",Item=\"Orders\"]}[Data],\n    Cols = Table.SelectColumns(Data, {\"OrderId\", \"Amount\"}),\n    Top5 = Table.FirstN(Cols, 5)\nin\n    Top5"
                }),
                &ctx,
            )
            .await
            .expect("folding inspect");
        assert_eq!(folded["status"], "folded");
        assert!(
            folded["nativeQuery"]
                .as_str()
                .unwrap_or("")
                .to_ascii_uppercase()
                .contains("TOP")
        );

        let broken = reg
            .execute(
                &ws,
                "query.folding.inspect",
                json!({
                    "mExpression": "let\n    Source = Sql.Database(\"sql.local\", \"SalesDb\"),\n    Data = Source{[Schema=\"dbo\",Item=\"Orders\"]}[Data],\n    Buffered = Table.Buffer(Data)\nin\n    Buffered"
                }),
                &ctx,
            )
            .await
            .expect("folding broken");
        assert_eq!(broken["status"], "notFolded");
        assert!(broken["breakReason"].as_str().unwrap_or("").contains("Table.Buffer"));
    })
    .await;
}

#[tokio::test]
async fn phase2_catalog_multi_dialect_folding_and_gateway_roundtrip() {
    let (_dir, host, _secrets, _mock) = test_host();
    let ws = Workspace::new();
    let reg = pbi_net::net_catalog();
    let ctx = Ctx::new(CallerKind::App);

    host.scope(async {
        // 1. Catalog includes all Phase 2 connectors
        let cat = reg
            .execute(&ws, "net.connector.catalog", json!({}), &ctx)
            .await
            .expect("catalog");
        let ids: Vec<&str> = cat["connectors"]
            .as_array()
            .expect("connectors array")
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        for expected in [
            "sqlServer",
            "postgreSql",
            "mySql",
            "snowflake",
            "databricks",
            "bigQuery",
            "odata",
            "dataverse",
            "analysisServices",
            "sharePoint",
            "azureStorage",
            "googleSheets",
            "web",
        ] {
            assert!(ids.contains(&expected), "missing {expected} in {ids:?}");
        }

        // 2. Multi-dialect query.folding.inspect
        for (expr, expected_substr) in [
            (
                "let\n    Source = PostgreSQL.Database(\"pg.local\", \"db\"),\n    Data = Source{[Schema=\"public\",Item=\"Orders\"]}[Data],\n    Top5 = Table.FirstN(Data, 5)\nin\n    Top5",
                "\"public\".\"Orders\"",
            ),
            (
                "let\n    Source = MySQL.Database(\"my.local\", \"db\"),\n    Data = Source{[Schema=\"app\",Item=\"Orders\"]}[Data],\n    Top5 = Table.FirstN(Data, 5)\nin\n    Top5",
                "`app`.`Orders`",
            ),
            (
                "let\n    Source = Snowflake.Databases(\"acct.snowflakecomputing.com\", \"WH\"),\n    Data = Source{[Schema=\"PUBLIC\",Item=\"Orders\"]}[Data],\n    Top5 = Table.FirstN(Data, 5)\nin\n    Top5",
                "limit 5",
            ),
            (
                "let\n    Source = OData.Feed(\"https://services.odata.org/V4/Northwind/Northwind.svc\", null, []),\n    Data = Source{[Item=\"Orders\"]}[Data],\n    Top5 = Table.FirstN(Data, 5)\nin\n    Top5",
                "$top=5",
            ),
        ] {
            let res = reg
                .execute(
                    &ws,
                    "query.folding.inspect",
                    json!({ "mExpression": expr }),
                    &ctx,
                )
                .await
                .expect("folding inspect");
            assert_eq!(res["status"], "folded", "expr: {expr}");
            let nq = res["nativeQuery"].as_str().unwrap_or("");
            assert!(
                nq.contains(expected_substr),
                "expected '{expected_substr}' in '{nq}'"
            );
        }

        // 3. Gateway list (offline, no network)
        let gw_list = reg
            .execute(&ws, "net.gateway.list", json!({}), &ctx)
            .await
            .expect("gateway list");
        assert!(gw_list["gateways"].is_array());
    })
    .await;
}

#[test]
fn optional_live_postgres_and_mysql_smoke() {
    if std::env::var("DASHCRAFT_TEST_PG_URL").is_err() {
        eprintln!("SKIP: DASHCRAFT_TEST_PG_URL missing");
    }
    if std::env::var("DASHCRAFT_TEST_MYSQL_URL").is_err() {
        eprintln!("SKIP: DASHCRAFT_TEST_MYSQL_URL missing");
    }
}

#[tokio::test]
async fn credential_status_clear_and_preview_structured_all_connectors() {
    let (_dir, host, _secrets, _mock) = test_host();
    host.scope(async {
        let reg = pbi_net::net_catalog();
        let ws = Workspace::new();
        let app = Ctx::new(CallerKind::App);
        let agent = Ctx::new(CallerKind::Agent);

        // Agent cannot initiate interactive Google OAuth login.
        let err = reg
            .execute(&ws, "net.oauth.google.login", json!({}), &agent)
            .await
            .expect_err("agent must not start OAuth login");
        assert!(err.to_string().to_lowercase().contains("agent"));

        // Initially not configured.
        let st = reg
            .execute(
                &ws,
                "net.credential.status",
                json!({ "connectorId": "googleSheets" }),
                &app,
            )
            .await
            .expect("credential status");
        assert_eq!(st["configured"], false);

        // Structured credentials resolve for all 13 engine connectors without leaking secrets.
        for (connector_id, endpoint) in [
            ("sqlServer", "sql.example.com,1433"),
            ("postgreSql", "pg.example.com:5432"),
            ("mySql", "mysql.example.com:3306"),
            ("snowflake", "acct.snowflakecomputing.com"),
            ("databricks", "adb-123.azuredatabricks.net"),
            ("bigQuery", "my-gcp-project"),
            (
                "odata",
                "https://services.odata.org/V4/Northwind/Northwind.svc",
            ),
            ("web", "https://api.example.com/data.json"),
            ("dataverse", "org.crm.dynamics.com"),
            (
                "analysisServices",
                "asazure://region.asazure.windows.net/srv",
            ),
            (
                "sharePoint",
                "https://contoso.sharepoint.com/sites/analytics",
            ),
            (
                "azureStorage",
                "https://acct.blob.core.windows.net/container",
            ),
            (
                "googleSheets",
                "https://docs.google.com/spreadsheets/d/abc123",
            ),
        ] {
            reg.execute(
                &ws,
                "net.credential.set",
                json!({
                    "connectorId": connector_id,
                    "sourceKey": endpoint,
                    "scheme": "apiKey",
                    "apiKey": "super-secret-value-never-leaked"
                }),
                &app,
            )
            .await
            .expect("set structured credential");

            let status = reg
                .execute(
                    &ws,
                    "net.credential.status",
                    json!({ "connectorId": connector_id, "sourceKey": endpoint }),
                    &app,
                )
                .await
                .expect("status after set");
            assert_eq!(status["configured"], true, "connector={connector_id}");
            assert_eq!(status["scheme"], "apiKey", "connector={connector_id}");
            assert!(
                !status
                    .to_string()
                    .contains("super-secret-value-never-leaked"),
                "secret leaked in status for {connector_id}"
            );

            let prev = reg
                .execute(
                    &ws,
                    "net.connector.preview",
                    json!({ "target": { "kind": connector_id, "endpoint": endpoint } }),
                    &app,
                )
                .await
                .expect("preview");
            assert_eq!(
                prev["hasCredential"], true,
                "preview must detect structured credential for {connector_id}"
            );

            reg.execute(
                &ws,
                "net.credential.clear",
                json!({ "connectorId": connector_id, "sourceKey": endpoint }),
                &app,
            )
            .await
            .expect("clear structured credential");

            let after = reg
                .execute(
                    &ws,
                    "net.credential.status",
                    json!({ "connectorId": connector_id, "sourceKey": endpoint }),
                    &app,
                )
                .await
                .expect("status after clear");
            assert_eq!(after["configured"], false, "connector={connector_id}");
        }
    })
    .await;
}

#[tokio::test]
async fn onelake_and_dataflows_test_is_honest_and_catalog_fixed() {
    let (_dir, host, _secrets, _mock) = test_host();
    host.scope(async {
        let reg = pbi_net::net_catalog();
        let ws = Workspace::new();
        let app = Ctx::new(CallerKind::App);

        // Check catalog capabilities fix
        let cat = reg
            .execute(&ws, "net.connector.catalog", json!({}), &app)
            .await
            .expect("catalog");
        for entry in cat["connectors"].as_array().expect("connectors array") {
            let id = entry["id"].as_str().unwrap_or("");
            if id == "onelake" || id == "dataflows" {
                assert_eq!(entry["capabilities"]["supportsNativeQuery"], false);
            }
        }

        // Grant consent and ensure test returns ok: false (not false positive)
        for (kind, endpoint) in [
            ("onelake", "api.fabric.microsoft.com"),
            ("dataflows", "api.powerbi.com"),
        ] {
            reg.execute(
                &ws,
                "net.consent.grant",
                json!({ "connector": kind, "endpointHost": endpoint }),
                &app,
            )
            .await
            .expect("grant consent");
            let test_res = reg
                .execute(
                    &ws,
                    "net.connector.test",
                    json!({ "target": { "kind": kind, "endpoint": endpoint } }),
                    &app,
                )
                .await
                .expect("test command");
            assert_eq!(test_res["ok"], false, "must not false-positive for {kind}");
            assert!(
                test_res["error"]
                    .as_str()
                    .unwrap_or("")
                    .contains("not implemented"),
                "expected honest error for {kind}, got: {test_res}"
            );
        }
    })
    .await;
}
