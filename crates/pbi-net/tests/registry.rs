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
        assert_eq!(status["enabled"], false);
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
            assert_eq!(prev["enabled"], false);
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

        // Fails while disabled
        assert!(
            reg.execute(
                &ws,
                "net.connector.import",
                json!({
                    "docId": doc_id,
                    "tableName": "RemoteSales",
                    "target": {"kind": "web", "endpoint": "https://api.example.com/sales"},
                    "fetchLive": true
                }),
                &ctx
            )
            .await
            .is_err()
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
