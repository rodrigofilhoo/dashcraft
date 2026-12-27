#![allow(clippy::expect_used)]

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn filters_crud_reorder_sort_values_undo_redo_and_save() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);
    let tmp = tempfile::tempdir().expect("tempdir");

    let created = reg
        .execute(&ws, "doc.new", json!({"name": "FiltersTest"}), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();

    reg.execute(
        &ws,
        "query.enterData",
        json!({
            "docId": doc_id,
            "tableName": "Sales",
            "columns": [
                {"name": "Region", "dataType": "string"},
                {"name": "Amount", "dataType": "int64"}
            ],
            "rows": [
                ["East", "100"],
                ["East", "200"],
                ["West", "300"],
                ["North", "50"]
            ]
        }),
        &ctx,
    )
    .await
    .expect("query.enterData");

    // 1. Distinct values with counts
    let vals = reg
        .execute(
            &ws,
            "report.filter.values",
            json!({
                "docId": doc_id,
                "table": "Sales",
                "column": "Region",
                "limit": 10
            }),
            &ctx,
        )
        .await
        .expect("report.filter.values");
    assert_eq!(vals["totalDistinct"], 3);
    assert_eq!(vals["hasMore"], false);

    // 2. Create two page-level filters (categorical & advanced)
    let f1 = reg
        .execute(
            &ws,
            "report.filter.create",
            json!({
                "docId": doc_id,
                "scope": "page",
                "page": "1",
                "table": "Sales",
                "field": "Region",
                "filterType": "categorical",
                "displayName": "Region Filter",
                "config": { "values": ["East"], "inverted": false }
            }),
            &ctx,
        )
        .await
        .expect("create f1");
    let f1_name = f1["filterName"].as_str().expect("filterName").to_owned();
    assert!(!f1_name.is_empty());

    let f2 = reg
        .execute(
            &ws,
            "report.filter.create",
            json!({
                "docId": doc_id,
                "scope": "page",
                "page": "1",
                "table": "Sales",
                "field": "Amount",
                "filterType": "advanced",
                "config": {
                    "logical": "and",
                    "clauses": [{"operator": "greaterThan", "value": 80}]
                }
            }),
            &ctx,
        )
        .await
        .expect("create f2");
    let f2_name = f2["filterName"].as_str().expect("filterName").to_owned();

    // 3. Update f1 (lock + hide)
    reg.execute(
        &ws,
        "report.filter.update",
        json!({
            "docId": doc_id,
            "scope": "page",
            "page": "1",
            "filterName": f1_name,
            "isLocked": true,
            "isHidden": true
        }),
        &ctx,
    )
    .await
    .expect("update f1");

    // 4. Reorder & set sort order
    reg.execute(
        &ws,
        "report.filter.reorder",
        json!({
            "docId": doc_id,
            "scope": "page",
            "page": "1",
            "orderedNames": [f2_name, f1_name]
        }),
        &ctx,
    )
    .await
    .expect("reorder");

    reg.execute(
        &ws,
        "report.filter.setSortOrder",
        json!({
            "docId": doc_id,
            "scope": "page",
            "page": "1",
            "sortOrder": "ascending"
        }),
        &ctx,
    )
    .await
    .expect("setSortOrder");

    // 5. ClearAll & Delete
    reg.execute(
        &ws,
        "report.filter.clearAll",
        json!({ "docId": doc_id, "scope": "page", "page": "1" }),
        &ctx,
    )
    .await
    .expect("clearAll");

    // Undo clearAll so filters remain active before save
    reg.execute(&ws, "doc.undo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("undo clearAll");

    // Save As PBIP & reload
    let saved = reg
        .execute(
            &ws,
            "doc.saveAs",
            json!({ "docId": doc_id, "outDir": tmp.path() }),
            &ctx,
        )
        .await
        .expect("doc.saveAs");
    let pbip_path = tmp
        .path()
        .join(saved["pbipFile"].as_str().expect("pbipFile"));

    let reopened = reg
        .execute(&ws, "doc.open", json!({ "path": pbip_path }), &ctx)
        .await
        .expect("doc.open");
    let doc2 = reopened["docId"].as_str().expect("doc2");

    let inspected = reg
        .execute(
            &ws,
            "report.filters",
            json!({ "docId": doc2, "page": "1" }),
            &ctx,
        )
        .await
        .expect("report.filters");
    assert!(inspected["page"].as_str().is_some());

    // Delete f2 and undo/redo
    reg.execute(
        &ws,
        "report.filter.delete",
        json!({
            "docId": doc_id,
            "scope": "page",
            "page": "1",
            "filterName": f2_name
        }),
        &ctx,
    )
    .await
    .expect("delete f2");
    reg.execute(&ws, "doc.undo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("undo delete");
    reg.execute(&ws, "doc.redo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("redo delete");
}
