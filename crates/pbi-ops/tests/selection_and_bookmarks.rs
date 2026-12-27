#![allow(clippy::expect_used)]

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn selection_pane_and_bookmarks_capture_options_reorder_ungroup_and_save() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);
    let tmp = tempfile::tempdir().expect("tempdir");

    let created = reg
        .execute(&ws, "doc.new", json!({"name": "SelBmk"}), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();

    // Create two visuals
    let v1 = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "page": "1",
                "visualType": "cardVisual",
                "x": 20,
                "y": 20,
                "width": 200,
                "height": 120
            }),
            &ctx,
        )
        .await
        .expect("create v1");
    let v1_id = v1["visualId"].as_u64().expect("v1_id");

    let v2 = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "page": "1",
                "visualType": "tableEx",
                "x": 250,
                "y": 20,
                "width": 300,
                "height": 200
            }),
            &ctx,
        )
        .await
        .expect("create v2");
    let v2_id = v2["visualId"].as_u64().expect("v2_id");

    // Selection: rename, hide, z-order, tab-order, group, moveInTree
    reg.execute(
        &ws,
        "report.selection.rename",
        json!({
            "docId": doc_id,
            "page": "1",
            "visualId": v1_id,
            "displayName": "KPI Card"
        }),
        &ctx,
    )
    .await
    .expect("selection.rename");

    reg.execute(
        &ws,
        "report.selection.setVisibility",
        json!({
            "docId": doc_id,
            "page": "1",
            "visualIds": [v1_id],
            "hidden": true
        }),
        &ctx,
    )
    .await
    .expect("selection.setVisibility");

    reg.execute(
        &ws,
        "report.selection.setZOrder",
        json!({
            "docId": doc_id,
            "page": "1",
            "orderedVisualIds": [v2_id, v1_id]
        }),
        &ctx,
    )
    .await
    .expect("selection.setZOrder");

    reg.execute(
        &ws,
        "report.selection.setTabOrder",
        json!({
            "docId": doc_id,
            "page": "1",
            "entries": [{"visualId": v1_id, "tabOrder": -1}]
        }),
        &ctx,
    )
    .await
    .expect("selection.setTabOrder");

    reg.execute(
        &ws,
        "report.visual.group",
        json!({
            "docId": doc_id,
            "page": "1",
            "visualIds": [v1_id, v2_id]
        }),
        &ctx,
    )
    .await
    .expect("visual.group");

    reg.execute(
        &ws,
        "report.selection.moveInTree",
        json!({
            "docId": doc_id,
            "page": "1",
            "visualIds": [v1_id]
        }),
        &ctx,
    )
    .await
    .expect("selection.moveInTree to root");

    // Bookmarks: create (auto-capture), setOptions, create 2nd, group, reorder, ungroup
    reg.execute(
        &ws,
        "report.bookmark.create",
        json!({
            "docId": doc_id,
            "page": "1"
        }),
        &ctx,
    )
    .await
    .expect("bookmark.create 1");

    reg.execute(
        &ws,
        "report.bookmark.create",
        json!({
            "docId": doc_id,
            "displayName": "Second View",
            "page": "1"
        }),
        &ctx,
    )
    .await
    .expect("bookmark.create 2");

    let list1 = reg
        .execute(&ws, "report.bookmarks", json!({"docId": doc_id}), &ctx)
        .await
        .expect("report.bookmarks");
    let bmks = list1["bookmarks"].as_array().expect("bookmarks array");
    assert_eq!(bmks.len(), 2);
    let b1_name = bmks[0]["name"].as_str().expect("b1 name").to_owned();
    let b2_name = bmks[1]["name"].as_str().expect("b2 name").to_owned();
    assert_eq!(bmks[0]["displayName"], "Bookmark 1");
    assert_eq!(bmks[0]["currentPage"], true);
    assert_eq!(bmks[0]["applyOnlyToTargetVisuals"], false);

    reg.execute(
        &ws,
        "report.bookmark.setOptions",
        json!({
            "docId": doc_id,
            "bookmark": b1_name,
            "captureDisplay": false,
            "captureCurrentPage": false
        }),
        &ctx,
    )
    .await
    .expect("bookmark.setOptions");

    reg.execute(
        &ws,
        "report.bookmark.reorder",
        json!({
            "docId": doc_id,
            "orderedIds": [b2_name, b1_name]
        }),
        &ctx,
    )
    .await
    .expect("bookmark.reorder");

    reg.execute(
        &ws,
        "report.bookmark.group",
        json!({
            "docId": doc_id,
            "groupName": "Views",
            "bookmarks": [b2_name, b1_name]
        }),
        &ctx,
    )
    .await
    .expect("bookmark.group");

    let grouped = reg
        .execute(&ws, "report.bookmarks", json!({"docId": doc_id}), &ctx)
        .await
        .expect("grouped bookmarks");
    let group_id = grouped["bookmarks"][0]["groupId"]
        .as_str()
        .expect("groupId")
        .to_owned();

    reg.execute(
        &ws,
        "report.bookmark.ungroup",
        json!({
            "docId": doc_id,
            "groupId": group_id
        }),
        &ctx,
    )
    .await
    .expect("bookmark.ungroup");

    // Save & reopen to verify lossless bookmark persistence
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

    let list2 = reg
        .execute(&ws, "report.bookmarks", json!({"docId": doc2}), &ctx)
        .await
        .expect("reopened bookmarks");
    let bmks2 = list2["bookmarks"].as_array().expect("bmks2");
    assert_eq!(bmks2.len(), 2);
    assert_eq!(bmks2[0]["name"], b2_name);
    assert_eq!(bmks2[1]["name"], b1_name);
    assert_eq!(bmks2[1]["display"], false);
    assert_eq!(bmks2[1]["currentPage"], false);
}
