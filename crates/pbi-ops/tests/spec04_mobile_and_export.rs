#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use pbi_ops::{CallerKind, Ctx, Registry, Workspace};
use serde_json::json;

#[tokio::test]
async fn spec04_mobile_layout_and_pdf_pptx_export() {
    let reg = Registry::default_catalog();
    let ws = Workspace::new();
    let ctx = Ctx::new(CallerKind::App);

    // Create a blank report with two pages and two visuals on page 1.
    let created = reg
        .execute(&ws, "doc.new", json!({"name": "MobileExportTest"}), &ctx)
        .await
        .expect("doc.new");
    let doc_id = created["docId"].as_str().expect("docId").to_owned();

    let v1 = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "visualType": "textbox",
                "x": 20.0,
                "y": 20.0,
                "width": 300.0,
                "height": 100.0
            }),
            &ctx,
        )
        .await
        .expect("create visual 1");
    let v1_name = v1["visualName"].as_str().expect("visualName").to_owned();

    let v2 = reg
        .execute(
            &ws,
            "report.visual.create",
            json!({
                "docId": doc_id,
                "visualType": "shape",
                "x": 350.0,
                "y": 20.0,
                "width": 300.0,
                "height": 200.0
            }),
            &ctx,
        )
        .await
        .expect("create visual 2");
    let v2_name = v2["visualName"].as_str().expect("visualName").to_owned();

    // Initially unplaced in mobile layout.
    let initial = reg
        .execute(
            &ws,
            "report.page.getMobileLayout",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("getMobileLayout");
    assert_eq!(initial["placed"].as_array().unwrap().len(), 0);
    assert_eq!(initial["unplacedVisualIds"].as_array().unwrap().len(), 2);

    // Auto-stack mobile layout.
    reg.execute(
        &ws,
        "report.page.setMobileLayout",
        json!({"docId": doc_id, "autoStack": true}),
        &ctx,
    )
    .await
    .expect("setMobileLayout autoStack");

    let after_stack = reg
        .execute(
            &ws,
            "report.page.getMobileLayout",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("getMobileLayout after stack");
    assert_eq!(after_stack["placed"].as_array().unwrap().len(), 2);
    assert_eq!(
        after_stack["unplacedVisualIds"].as_array().unwrap().len(),
        0
    );

    // Place only v1 via `placed`, leaving v2 in unplacedVisualIds.
    reg.execute(
        &ws,
        "report.page.setMobileLayout",
        json!({
            "docId": doc_id,
            "placed": [
                {
                    "name": v1_name,
                    "x": 0.0,
                    "y": 0.0,
                    "width": 324.0,
                    "height": 180.0,
                    "z": 5000.0,
                    "tabOrder": 1
                }
            ]
        }),
        &ctx,
    )
    .await
    .expect("setMobileLayout placed");

    let after_placed = reg
        .execute(
            &ws,
            "report.page.getMobileLayout",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("getMobileLayout after placed");
    assert_eq!(after_placed["placed"].as_array().unwrap().len(), 1);
    assert_eq!(after_placed["placed"][0]["z"], 5000.0);
    assert_eq!(after_placed["placed"][0]["tabOrder"], 1);
    assert_eq!(after_placed["canvasWidth"], 324.0);
    assert_eq!(after_placed["viewportHeight"], 558.0);
    assert_eq!(after_placed["maxCanvasHeight"], 3600.0);
    assert_eq!(
        after_placed["unplacedVisualIds"].as_array().unwrap(),
        &vec![json!(v2_name)]
    );

    // Undo restores the previous 2-visual auto-stack atomically.
    reg.execute(&ws, "doc.undo", json!({"docId": doc_id}), &ctx)
        .await
        .expect("undo mobile layout");
    let after_undo = reg
        .execute(
            &ws,
            "report.page.getMobileLayout",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("getMobileLayout after undo");
    assert_eq!(after_undo["placed"].as_array().unwrap().len(), 2);

    // Redo re-applies the 1-visual placement.
    reg.execute(&ws, "doc.redo", json!({"docId": doc_id}), &ctx)
        .await
        .expect("redo mobile layout");
    let after_redo = reg
        .execute(
            &ws,
            "report.page.getMobileLayout",
            json!({"docId": doc_id}),
            &ctx,
        )
        .await
        .expect("getMobileLayout after redo");
    assert_eq!(after_redo["placed"].as_array().unwrap().len(), 1);

    // Render mobile page via render.page({ layout: "mobile" }).
    let mobile_render = reg
        .execute(
            &ws,
            "render.page",
            json!({"docId": doc_id, "layout": "mobile"}),
            &ctx,
        )
        .await
        .expect("render.page mobile");
    assert_eq!(mobile_render["page"]["width"], 324.0);
    assert!(mobile_render["svg"].as_str().unwrap().contains("<svg"));

    // Export PDF and PPTX into target/tmp/ (workspace-confined).
    let out_dir = Path::new("target/tmp/spec04_test");
    fs::create_dir_all(out_dir).expect("mkdir target/tmp/spec04_test");
    let pdf_path = out_dir.join("report.pdf");
    let pptx_path = out_dir.join("report.pptx");

    let pdf_res = reg
        .execute(
            &ws,
            "export.pdf",
            json!({
                "docId": doc_id,
                "outputPath": pdf_path,
                "overwrite": true,
                "dpi": 96,
                "currentPageFirst": true,
                "now": "2026-01-01T00:00:00Z",
                "layout": "mobile"
            }),
            &ctx,
        )
        .await
        .expect("export.pdf");
    assert_eq!(pdf_res["pageCount"], 1);
    let pdf_bytes = fs::read(&pdf_path).expect("read pdf");
    assert!(pdf_bytes.starts_with(b"%PDF-1.4\n"));

    let pptx_res = reg
        .execute(
            &ws,
            "export.pptx",
            json!({
                "docId": doc_id,
                "outputPath": pptx_path,
                "overwrite": true,
                "dpi": 96,
                "coverSlide": true,
                "now": "2026-01-01T00:00:00Z",
                "layout": "mobile"
            }),
            &ctx,
        )
        .await
        .expect("export.pptx");
    assert_eq!(pptx_res["slideCount"], 2);
    let pptx_bytes = fs::read(&pptx_path).expect("read pptx");
    assert!(pptx_bytes.starts_with(b"PK\x03\x04"));
    assert!(pptx_bytes.len() > 500);

    // Print report (PDF) into a print-job-<id> folder without opening viewer.
    let print_root = out_dir.join("print");
    let print_res = reg
        .execute(
            &ws,
            "export.print",
            json!({
                "docId": doc_id,
                "outputDir": print_root,
                "dpi": 96,
                "openAfterExport": false
            }),
            &ctx,
        )
        .await
        .expect("export.print");
    assert_eq!(print_res["pageCount"], 1);
    assert_eq!(print_res["opened"], false);
    let print_pdf_path = Path::new(print_res["outputPath"].as_str().expect("outputPath"));
    assert!(print_pdf_path.exists());
    assert!(
        print_res["printJobDir"]
            .as_str()
            .expect("printJobDir")
            .contains("print-job-")
    );
    let print_bytes = fs::read(print_pdf_path).expect("read print pdf");
    assert!(print_bytes.starts_with(b"%PDF-1.4\n"));

    let _ = fs::remove_dir_all(out_dir);
}
