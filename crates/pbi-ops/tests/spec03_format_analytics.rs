#![allow(clippy::expect_used, clippy::unwrap_used)]

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn spec03_analytics_list_upsert_delete_and_undo() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    let created = reg
        .execute(&ws, "doc.new", json!({ "name": "Spec03Analytics" }), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();

    let v = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "visualType": "lineChart",
                "x": 20.0,
                "y": 20.0,
                "width": 500.0,
                "height": 300.0
            }),
            &ctx,
        )
        .await
        .expect("create lineChart");
    let visual = v["visualName"].as_str().expect("visualName").to_owned();

    let listed = reg
        .execute(
            &ws,
            "report.visual.analytics.list",
            json!({ "docId": doc_id, "visual": visual }),
            &ctx,
        )
        .await
        .expect("analytics.list");
    let kinds = listed["supportedKinds"].as_array().expect("supportedKinds");
    assert!(kinds.iter().any(|k| k == "constant"));
    assert!(kinds.iter().any(|k| k == "trend"));
    assert!(kinds.iter().any(|k| k == "forecast"));
    assert!(kinds.iter().any(|k| k == "anomalies"));

    let up_const = reg
        .execute(
            &ws,
            "report.visual.analytics.upsert",
            json!({
                "docId": doc_id,
                "visual": visual,
                "kind": "constant",
                "config": { "show": true, "value": 100.0, "color": "#FF0000" }
            }),
            &ctx,
        )
        .await
        .expect("upsert constant");
    let const_id = up_const["itemId"].as_str().expect("itemId").to_owned();

    let up_forecast = reg
        .execute(
            &ws,
            "report.visual.analytics.upsert",
            json!({
                "docId": doc_id,
                "visual": visual,
                "kind": "forecast",
                "config": { "show": true, "forecastLength": 6, "confidenceLevel": 0.95 }
            }),
            &ctx,
        )
        .await
        .expect("upsert forecast");
    let forecast_id = up_forecast["itemId"]
        .as_str()
        .expect("forecast itemId")
        .to_owned();

    let up_anomalies = reg
        .execute(
            &ws,
            "report.visual.analytics.upsert",
            json!({
                "docId": doc_id,
                "visual": visual,
                "kind": "anomalies",
                "config": { "show": true, "sensitivity": 75 }
            }),
            &ctx,
        )
        .await
        .expect("upsert anomalies");
    assert!(up_anomalies["itemId"].as_str().is_some());

    // Invalid forecastLength (0) must be rejected.
    let invalid_forecast = reg
        .execute(
            &ws,
            "report.visual.analytics.upsert",
            json!({
                "docId": doc_id,
                "visual": visual,
                "kind": "forecast",
                "config": { "show": true, "forecastLength": 0 }
            }),
            &ctx,
        )
        .await;
    assert!(
        invalid_forecast.is_err(),
        "forecastLength=0 should fail validation"
    );

    let after_upsert = reg
        .execute(
            &ws,
            "report.visual.analytics.list",
            json!({ "docId": doc_id, "visual": visual }),
            &ctx,
        )
        .await
        .expect("analytics.list after upsert");
    assert_eq!(after_upsert["lines"].as_array().unwrap().len(), 1);
    assert!(after_upsert["forecast"].is_object());
    assert!(after_upsert["anomalies"].is_object());

    // Delete constant line and forecast, then verify list and undo.
    reg.execute(
        &ws,
        "report.visual.analytics.delete",
        json!({ "docId": doc_id, "visual": visual, "kind": "constant", "id": const_id }),
        &ctx,
    )
    .await
    .expect("delete constant");

    reg.execute(
        &ws,
        "report.visual.analytics.delete",
        json!({ "docId": doc_id, "visual": visual, "kind": "forecast", "id": forecast_id }),
        &ctx,
    )
    .await
    .expect("delete forecast");

    let after_delete = reg
        .execute(
            &ws,
            "report.visual.analytics.list",
            json!({ "docId": doc_id, "visual": visual }),
            &ctx,
        )
        .await
        .expect("analytics.list after delete");
    assert_eq!(after_delete["lines"].as_array().unwrap().len(), 0);
    assert!(after_delete["forecast"].is_null());

    // Undo restores forecast.
    reg.execute(&ws, "doc.undo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("doc.undo");
    let after_undo = reg
        .execute(
            &ws,
            "report.visual.analytics.list",
            json!({ "docId": doc_id, "visual": visual }),
            &ctx,
        )
        .await
        .expect("analytics.list after undo");
    assert!(after_undo["forecast"].is_object());
}

#[tokio::test]
async fn spec03_page_set_canvas_and_format_catalog_and_conditional() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    let created = reg
        .execute(&ws, "doc.new", json!({ "name": "Spec03Format" }), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();

    // 1. report.page.setCanvas (preset + background + wallpaper + custom)
    let set_preset = reg
        .execute(
            &ws,
            "report.page.setCanvas",
            json!({
                "docId": doc_id,
                "preset": "4:3",
                "background": { "color": "#F5F7FA", "transparency": 10.0 },
                "wallpaper": { "color": "#1E293B", "transparency": 20.0 }
            }),
            &ctx,
        )
        .await
        .expect("setCanvas 4:3");
    assert_eq!(set_preset["changed"], true);

    let set_custom = reg
        .execute(
            &ws,
            "report.page.setCanvas",
            json!({
                "docId": doc_id,
                "preset": "custom",
                "width": 1440.0,
                "height": 900.0
            }),
            &ctx,
        )
        .await
        .expect("setCanvas custom");
    assert_eq!(set_custom["changed"], true);

    reg.execute(&ws, "doc.undo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("undo setCanvas");
    reg.execute(&ws, "doc.redo", json!({ "docId": doc_id }), &ctx)
        .await
        .expect("redo setCanvas");

    // 2. report.visual.format.catalog includes controlKind metadata
    let catalog = reg
        .execute(
            &ws,
            "report.visual.format.catalog",
            json!({ "visualType": "clusteredColumnChart" }),
            &ctx,
        )
        .await
        .expect("format.catalog");
    let visual_cards = catalog["visual"].as_array().expect("visual cards");
    assert!(!visual_cards.is_empty());
    let has_control_kind = visual_cards.iter().any(|card| {
        card["properties"]
            .as_array()
            .is_some_and(|props| props.iter().any(|p| p.get("controlKind").is_some()))
    });
    assert!(
        has_control_kind,
        "catalog properties should include controlKind"
    );

    // 3. report.visual.format.setConditional for icons, webUrl, textExpression, scopeId & seriesSelector
    let tbl = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "visualType": "tableEx",
                "x": 20.0,
                "y": 20.0,
                "width": 400.0,
                "height": 250.0
            }),
            &ctx,
        )
        .await
        .expect("create tableEx");
    let tbl_name = tbl["visualName"]
        .as_str()
        .expect("tbl visualName")
        .to_owned();

    reg.execute(
        &ws,
        "report.visual.format.setConditional",
        json!({
            "docId": doc_id,
            "visual": tbl_name,
            "card": "values",
            "property": "icon",
            "mode": "icons",
            "table": "Sales",
            "field": "Margin",
            "isMeasure": true,
            "iconLayout": "leftOfData",
            "iconAlignment": "middle",
            "iconRules": [
                { "operator": ">=", "value": 0.2, "icon": "GreenCircle" },
                { "operator": "<", "value": 0.2, "icon": "RedCircle" }
            ]
        }),
        &ctx,
    )
    .await
    .expect("setConditional icons");

    reg.execute(
        &ws,
        "report.visual.format.setConditional",
        json!({
            "docId": doc_id,
            "visual": tbl_name,
            "card": "values",
            "property": "webUrl",
            "mode": "webUrl",
            "table": "Stores",
            "field": "StoreUrl",
            "isMeasure": false,
            "urlField": "Stores[StoreUrl]"
        }),
        &ctx,
    )
    .await
    .expect("setConditional webUrl");

    reg.execute(
        &ws,
        "report.visual.format.setConditional",
        json!({
            "docId": doc_id,
            "visual": tbl_name,
            "container": true,
            "card": "title",
            "property": "text",
            "mode": "textExpression",
            "table": "Sales",
            "field": "DynamicTitle",
            "isMeasure": true,
            "textField": "Sales[DynamicTitle]"
        }),
        &ctx,
    )
    .await
    .expect("setConditional textExpression");

    let chart = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "visualType": "clusteredColumnChart",
                "x": 440.0,
                "y": 20.0,
                "width": 400.0,
                "height": 250.0
            }),
            &ctx,
        )
        .await
        .expect("create clusteredColumnChart");
    let chart_name = chart["visualName"]
        .as_str()
        .expect("chart visualName")
        .to_owned();

    reg.execute(
        &ws,
        "report.visual.format.setConditional",
        json!({
            "docId": doc_id,
            "visual": chart_name,
            "card": "dataPoint",
            "property": "fill",
            "mode": "rules",
            "table": "Sales",
            "field": "Revenue",
            "isMeasure": true,
            "seriesSelector": "Online",
            "scopeId": { "category": "East", "series": "Online" },
            "cases": [
                { "operator": ">=", "value": 1000.0, "color": "#118DFF" }
            ]
        }),
        &ctx,
    )
    .await
    .expect("setConditional with seriesSelector and scopeId");
}
