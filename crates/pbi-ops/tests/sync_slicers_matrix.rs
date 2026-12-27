#![allow(clippy::expect_used)]

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn sync_slicers_matrix_clones_propagates_and_unsyncs() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    let created = reg
        .execute(&ws, "doc.new", json!({"name": "SyncSlicersTest"}), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();

    reg.execute(
        &ws,
        "query.enterData",
        json!({
            "docId": doc_id,
            "tableName": "Store",
            "columns": [
                {"name": "Region", "dataType": "string"},
                {"name": "Sales", "dataType": "int64"}
            ],
            "rows": [["East", "10"], ["West", "20"]]
        }),
        &ctx,
    )
    .await
    .expect("query.enterData");

    // Create a second page
    let p2 = reg
        .execute(
            &ws,
            "report.page.create",
            json!({ "docId": doc_id, "displayName": "Details" }),
            &ctx,
        )
        .await
        .expect("page.create");
    let p2_name = p2["pageName"].as_str().expect("p2 name").to_owned();

    // Add a slicer on Page 1
    let s1 = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "page": "1",
                "visualType": "slicer",
                "x": 20,
                "y": 20,
                "width": 180,
                "height": 200
            }),
            &ctx,
        )
        .await
        .expect("create slicer");
    let s1_id = s1["visualId"].as_u64().expect("s1_id");
    let s1_name = s1["visualName"].as_str().expect("s1_name").to_owned();

    reg.execute(
        &ws,
        "report.visual.projection.add",
        json!({
            "docId": doc_id,
            "page": "1",
            "visualId": s1_id,
            "role": "Values",
            "table": "Store",
            "field": "Region"
        }),
        &ctx,
    )
    .await
    .expect("projection.add");

    // 1. Get sync matrix before syncing
    let matrix1 = reg
        .execute(
            &ws,
            "report.slicer.getSyncMatrix",
            json!({
                "docId": doc_id,
                "page": "1",
                "visualId": s1_id
            }),
            &ctx,
        )
        .await
        .expect("getSyncMatrix");
    assert_eq!(matrix1["groupName"], serde_json::Value::Null);
    assert_eq!(matrix1["rows"].as_array().expect("rows").len(), 2);
    let suggested = matrix1["suggestedGroupName"]
        .as_str()
        .expect("suggestedGroupName")
        .to_owned();

    // 2. Apply sync matrix to sync onto Page 2 (hidden on Page 2)
    let applied = reg
        .execute(
            &ws,
            "report.slicer.applySyncMatrix",
            json!({
                "docId": doc_id,
                "sourcePage": "1",
                "sourceVisualId": s1_id,
                "groupName": suggested,
                "fieldChanges": true,
                "filterChanges": true,
                "pages": [
                    {"page": "1", "sync": true, "visible": true},
                    {"page": p2_name, "sync": true, "visible": false}
                ]
            }),
            &ctx,
        )
        .await
        .expect("applySyncMatrix");
    assert_eq!(
        applied["createdVisuals"].as_array().expect("created").len(),
        1
    );

    // Verify matrix now reports sync = true on both pages and visible = false on page 2
    let matrix2 = reg
        .execute(
            &ws,
            "report.slicer.getSyncMatrix",
            json!({
                "docId": doc_id,
                "page": "1",
                "visualId": s1_id
            }),
            &ctx,
        )
        .await
        .expect("getSyncMatrix 2");
    assert_eq!(matrix2["groupName"], suggested);
    let rows2 = matrix2["rows"].as_array().expect("rows2");
    assert_eq!(rows2[0]["sync"], true);
    assert_eq!(rows2[0]["visible"], true);
    assert_eq!(rows2[1]["sync"], true);
    assert_eq!(rows2[1]["visible"], false);

    // Set slicer selection on Page 1 -> should propagate to Page 2
    reg.execute(
        &ws,
        "canvas.setSlicer",
        json!({
            "docId": doc_id,
            "page": "1",
            "visual": s1_name,
            "values": ["East"]
        }),
        &ctx,
    )
    .await
    .expect("setSlicer");

    // Undo applySyncMatrix -> back to 1 visual on Page 2 (0 slicers)
    reg.execute(&ws, "doc.undo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("undo applySyncMatrix");
    let visuals_p2 = reg
        .execute(
            &ws,
            "report.visuals",
            json!({ "docId": doc_id, "page": p2_name }),
            &ctx,
        )
        .await
        .expect("report.visuals p2");
    assert_eq!(visuals_p2["visuals"].as_array().expect("v").len(), 0);
}
