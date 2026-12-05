#![allow(clippy::expect_used)]

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn sensitivity_and_change_detection_roundtrip_and_undo() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    let acme = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../reference/examples/acme-outfitters/AcmeOutfitters.pbip");
    let opened = reg
        .execute(&ws, "doc.open", json!({"path": acme}), &ctx)
        .await
        .expect("open acme");
    let doc_id = opened["docId"].as_str().expect("docId").to_owned();

    // Initially empty
    let s0 = reg
        .execute(&ws, "model.sensitivity.get", json!({"docId": doc_id}), &ctx)
        .await
        .expect("get sensitivity");
    assert!(s0["labelName"].is_null());

    // Set sensitivity label
    let s1 = reg
        .execute(
            &ws,
            "model.sensitivity.set",
            json!({
                "docId": doc_id,
                "labelId": "confidential-internal",
                "labelName": "Confidential - Internal"
            }),
            &ctx,
        )
        .await
        .expect("set sensitivity");
    assert_eq!(s1["labelName"], "Confidential - Internal");

    let s2 = reg
        .execute(&ws, "model.sensitivity.get", json!({"docId": doc_id}), &ctx)
        .await
        .expect("get sensitivity after set");
    assert_eq!(s2["labelId"], "confidential-internal");

    // Set change detection
    let cd1 = reg
        .execute(
            &ws,
            "model.changeDetection.set",
            json!({
                "docId": doc_id,
                "enabled": true,
                "measure": "Total Sales",
                "refreshIntervalSeconds": 30
            }),
            &ctx,
        )
        .await
        .expect("set changeDetection");
    assert_eq!(cd1["enabled"], true);
    assert_eq!(cd1["refreshIntervalSeconds"], 30);

    // Undo change detection
    reg.execute(&ws, "doc.undo", json!({"docId": doc_id}), &ctx)
        .await
        .expect("undo");
    let cd2 = reg
        .execute(
            &ws,
            "model.changeDetection.get",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("get after undo");
    assert_eq!(cd2["enabled"], false);
}

#[tokio::test]
async fn enable_local_modeling_converts_by_connection_and_undoes() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    // Create a temporary PBIR-only report with byConnection
    let dir = tempfile::tempdir().expect("tempdir");
    let report_dir = dir.path().join("LiveReport.Report");
    std::fs::create_dir_all(report_dir.join("definition")).expect("mkdir");
    std::fs::write(
        report_dir.join("definition.pbir"),
        r#"{
  "version": "4.0",
  "datasetReference": {
    "byConnection": {
      "connectionString": "Data Source=powerbi://api.powerbi.com/v1.0/myorg/Demo;Initial Catalog=Sales",
      "pbiServiceModelId": null,
      "pbiModelVirtualServerName": "sobe_wowvirtualserver",
      "pbiModelDatabaseName": "00000000-0000-0000-0000-000000000001",
      "name": "EntityDataSource",
      "connectionType": "pbiServiceXmlaStyleLive"
    }
  }
}"#,
    )
    .expect("write pbir");
    std::fs::write(
        report_dir.join("definition/report.json"),
        r#"{"$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/report/1.0.0/schema.json"}"#,
    )
    .expect("write report.json");

    let opened = reg
        .execute(&ws, "doc.open", json!({"path": report_dir}), &ctx)
        .await
        .expect("open live report");
    let doc_id = opened["docId"].as_str().expect("docId").to_owned();

    let converted = reg
        .execute(
            &ws,
            "model.enableLocalModeling",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("enableLocalModeling");
    assert_eq!(converted["hasLocalModel"], true);
    assert_eq!(converted["convertedReports"], 1);

    // Undo restores connection-only state
    reg.execute(&ws, "doc.undo", json!({"docId": doc_id}), &ctx)
        .await
        .expect("undo");
    let entry = ws.get(&doc_id).expect("entry");
    assert!(entry.session().document().model.is_none());
}
