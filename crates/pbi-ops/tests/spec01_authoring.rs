#![allow(clippy::expect_used)]

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn spec01_end_to_end_blank_report_authoring_and_save_as() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    // 1. doc.new creates an in-memory blank PBIP report (CY26SU08, 1280x720, Page 1, dirty = true)
    let created = reg
        .execute(&ws, "doc.new", json!({"name": "Quarterly Sales"}), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();
    assert_eq!(created["dirty"], true);
    assert_eq!(created["reportName"], "Quarterly Sales");
    assert_eq!(created["pageName"], "Page 1");

    // doc.save on pathless blank doc refuses with unsupported (directing caller to doc.saveAs)
    let save_err = reg
        .execute(&ws, "doc.save", json!({"docId": doc_id}), &ctx)
        .await
        .expect_err("pathless doc.save must fail");
    assert!(save_err.message.contains("doc.saveAs"));

    // 2. Enter Data adds a table into the blank model
    reg.execute(
        &ws,
        "query.enterData",
        json!({
            "docId": doc_id,
            "tableName": "Sales",
            "columns": [
                {"name": "Category", "dataType": "string"},
                {"name": "Amount", "dataType": "int64"}
            ],
            "rows": [["Bikes", "1200"], ["Clothing", "450"]]
        }),
        &ctx,
    )
    .await
    .expect("query.enterData");

    // 3. Auto-bind a text column onto empty canvas -> recommends tableEx
    let bound1 = reg
        .execute(
            &ws,
            "report.visual.autoBindField",
            json!({
                "docId": doc_id,
                "table": "Sales",
                "field": "Category",
                "fieldKind": "column",
                "position": {"x": 40, "y": 40}
            }),
            &ctx,
        )
        .await
        .expect("autoBindField on canvas");
    assert_eq!(bound1["visualType"], "tableEx");
    let table_vis = bound1["visualName"]
        .as_str()
        .expect("visualName")
        .to_owned();

    // Auto-bind a second column onto the created visual
    let bound2 = reg
        .execute(
            &ws,
            "report.visual.autoBindField",
            json!({
                "docId": doc_id,
                "visual": table_vis,
                "table": "Sales",
                "field": "Amount",
                "fieldKind": "column"
            }),
            &ctx,
        )
        .await
        .expect("autoBindField onto visual");
    assert_eq!(bound2["visualName"], table_vis);

    // 4. Persistent visual sorting (`report.visual.sort.set`)
    reg.execute(
        &ws,
        "report.visual.sort.set",
        json!({
            "docId": doc_id,
            "visual": table_vis,
            "clauses": [{
                "table": "Sales",
                "field": "Category",
                "fieldKind": "column",
                "direction": "descending"
            }]
        }),
        &ctx,
    )
    .await
    .expect("report.visual.sort.set");

    // 5. Textbox with styled run + dynamic DAX value run (`report.visual.textbox.set`)
    let tb = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({"docId": doc_id, "visualType": "textbox"}),
            &ctx,
        )
        .await
        .expect("create textbox");
    let tb_name = tb["visualName"].as_str().expect("tb name").to_owned();
    reg.execute(
        &ws,
        "report.visual.textbox.set",
        json!({
            "docId": doc_id,
            "visual": tb_name,
            "paragraphs": [{
                "horizontalTextAlignment": "center",
                "textRuns": [
                    {"value": "Summary: ", "textStyle": {"fontWeight": "bold", "fontSize": "14pt"}},
                    {"value": "", "daxExpression": "COUNTROWS(Sales)", "formatString": "#,##0"}
                ]
            }]
        }),
        &ctx,
    )
    .await
    .expect("report.visual.textbox.set");

    // 6. Create a second page and configure it as a Tooltip page (`report.page.setBinding`)
    let tip_page = reg
        .execute(
            &ws,
            "report.page.create",
            json!({"docId": doc_id, "displayName": "Category Tooltip"}),
            &ctx,
        )
        .await
        .expect("create tooltip page");
    let tip_page_name = tip_page["pageName"]
        .as_str()
        .or_else(|| tip_page["page"]["name"].as_str())
        .expect("tip page name")
        .to_owned();
    reg.execute(
        &ws,
        "report.page.setBinding",
        json!({
            "docId": doc_id,
            "page": tip_page_name,
            "bindingType": "tooltip",
            "fields": [{"table": "Sales", "field": "Category", "fieldKind": "column"}]
        }),
        &ctx,
    )
    .await
    .expect("report.page.setBinding tooltip");

    // Configure visual tooltip on the table visual (`report.visual.tooltip.set`)
    reg.execute(
        &ws,
        "report.visual.tooltip.set",
        json!({
            "docId": doc_id,
            "page": "Page 1",
            "visual": table_vis,
            "mode": "reportPage",
            "tooltipPage": "Category Tooltip"
        }),
        &ctx,
    )
    .await
    .expect("report.visual.tooltip.set");

    // 7. Create a button and set PageNavigation action (`report.visual.action.set`)
    let btn = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({"docId": doc_id, "page": "Page 1", "visualType": "actionButton"}),
            &ctx,
        )
        .await
        .expect("create actionButton");
    let btn_name = btn["visualName"].as_str().expect("btn name").to_owned();
    reg.execute(
        &ws,
        "report.visual.action.set",
        json!({
            "docId": doc_id,
            "page": "Page 1",
            "visual": btn_name,
            "enabled": true,
            "actionType": "PageNavigation",
            "targetPage": "Category Tooltip",
            "tooltip": "Open tooltip page"
        }),
        &ctx,
    )
    .await
    .expect("report.visual.action.set");

    // 8. Verify edit-mode button click gate via canvas.click
    let rendered = reg
        .execute(
            &ws,
            "canvas.render",
            json!({"docId": doc_id, "page": "Page 1"}),
            &ctx,
        )
        .await
        .expect("canvas.render");
    let btn_hit = rendered["hitRegions"]
        .as_array()
        .expect("hitRegions")
        .iter()
        .find_map(|r| {
            let id = r["id"].as_str()?;
            id.starts_with(&format!("{btn_name}|button"))
                .then(|| id.to_owned())
        })
        .expect("button hit region");

    // Plain click in editMode does NOT fire the action
    let edit_plain = reg
        .execute(
            &ws,
            "canvas.click",
            json!({"docId": doc_id, "page": "Page 1", "hitId": btn_hit, "editMode": true}),
            &ctx,
        )
        .await
        .expect("edit plain click");
    assert!(edit_plain["action"].is_null());

    // Ctrl+click in editMode DOES fire the action
    let edit_ctrl = reg
        .execute(
            &ws,
            "canvas.click",
            json!({"docId": doc_id, "page": "Page 1", "hitId": btn_hit, "editMode": true, "ctrl": true}),
            &ctx,
        )
        .await
        .expect("edit ctrl click");
    assert_eq!(edit_ctrl["action"]["kind"], "navigate");

    // 9. Save As PBIP and reopen to verify full persistence!
    let out_dir = tempfile::tempdir().expect("tempdir");
    let saved = reg
        .execute(
            &ws,
            "doc.saveAs",
            json!({"docId": doc_id, "outDir": out_dir.path()}),
            &ctx,
        )
        .await
        .expect("doc.saveAs");
    assert_eq!(saved["dirty"], false);
    let pbip_path = out_dir
        .path()
        .join(saved["pbipFile"].as_str().expect("pbipFile"));
    assert!(pbip_path.exists());

    let reopened = reg
        .execute(&ws, "doc.open", json!({"path": pbip_path}), &ctx)
        .await
        .expect("reopen saved pbip");
    assert_eq!(reopened["tables"], 1);
    assert_eq!(reopened["reports"][0]["pages"], 2);
}
