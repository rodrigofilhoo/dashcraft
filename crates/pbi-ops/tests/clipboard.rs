//! Integration tests for `report.visual.delete`, `report.clipboard.*`,
//! `report.formatPainter.apply`, `CanvasStore` invalidation, and recovery
//! journal replay through `Registry::execute`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::fs;
use std::path::Path;

use common::{BLOB_MAP, MS_PBIX, PBIP, Runner, fixture, mini_pbip, s, tmp_dir};
use pbi_ops::recovery::RecoveryStore;
use pbi_ops::{OpErrorCode, Registry, Workspace};
use serde_json::{Value, json};

fn write_json(path: &Path, value: &Value) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, serde_json::to_string_pretty(value).unwrap()).unwrap();
}

fn visual_names(out: &Value) -> Vec<String> {
    out["visuals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap().to_owned())
        .collect()
}

fn find_visual<'a>(out: &'a Value, name: &str) -> &'a Value {
    out["visuals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == name)
        .unwrap_or_else(|| panic!("visual {name} not found in {out}"))
}

fn add_group_and_interactions(root: &Path) {
    // Add a visual group `grp1` with two members: `grp_card` (relative) and
    // `grp_btn` (relative), plus an internal visualInteraction between them.
    let page_path = root.join("Mini.Report/definition/pages/overview/page.json");
    let mut page: Value = serde_json::from_str(&fs::read_to_string(&page_path).unwrap()).unwrap();
    page["visualInteractions"] = json!([
        {"source": "grp_card", "target": "grp_btn", "type": "NoFilter"},
        {"source": "bars", "target": "grp_card", "type": "HighlightFilter"}
    ]);
    write_json(&page_path, &page);

    write_json(
        &root.join("Mini.Report/definition/pages/overview/visuals/grp1/visual.json"),
        &json!({
            "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.4.0/schema.json",
            "name": "grp1",
            "position": {"x": 200, "y": 40, "z": 3000, "width": 220, "height": 110, "tabOrder": 3000},
            "visualGroup": {"displayName": "Group 1", "groupMode": "ScaleMode"}
        }),
    );
    write_json(
        &root.join("Mini.Report/definition/pages/overview/visuals/grp_card/visual.json"),
        &json!({
            "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.4.0/schema.json",
            "name": "grp_card",
            "parentGroupName": "grp1",
            "position": {"x": 10, "y": 10, "z": 4000, "width": 100, "height": 80, "tabOrder": 4000},
            "visual": {
                "visualType": "cardVisual",
                "query": {"queryState": {"Data": {"projections": [{
                    "field": {"Measure": {"Expression": {"SourceRef": {"Entity": "Sales"}}, "Property": "Total"}},
                    "queryRef": "Sales.Total",
                    "nativeQueryRef": "Total",
                    "active": true
                }]}}}
            }
        }),
    );
    write_json(
        &root.join("Mini.Report/definition/pages/overview/visuals/grp_btn/visual.json"),
        &json!({
            "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.4.0/schema.json",
            "name": "grp_btn",
            "parentGroupName": "grp1",
            "position": {"x": 120, "y": 10, "z": 5000, "width": 90, "height": 80, "tabOrder": 5000},
            "visual": {
                "visualType": "actionButton",
                "objects": {
                    "text": [{"properties": {
                        "show": {"expr": {"Literal": {"Value": "true"}}},
                        "text": {"expr": {"Literal": {"Value": "'Go'"}}}
                    }}]
                }
            }
        }),
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn delete_visuals_expands_groups_cleans_canvas_state_and_persists() {
    let dir = tmp_dir("clip-del-");
    let pbip = mini_pbip(dir.path());
    add_group_and_interactions(dir.path());

    let r = Runner::new();
    let doc = r.open(json!({"path": pbip, "autoRefresh": false})).await;
    r.run("data.refresh", json!({"docId": doc})).await;

    // Seed CanvasStore state on `grp_card` (focus) and `region` (slicer + spotlight).
    r.run("canvas.render", json!({"docId": doc, "page": "Overview"}))
        .await;
    r.run(
        "canvas.focus",
        json!({"docId": doc, "page": "Overview", "visual": "grp_card"}),
    )
    .await;
    r.run(
        "canvas.setSlicer",
        json!({"docId": doc, "page": "Overview", "visual": "region", "values": ["East"]}),
    )
    .await;

    let del = r
        .run(
            "report.visual.delete",
            json!({"docId": doc, "page": "Overview", "visuals": ["grp1"]}),
        )
        .await;
    assert_eq!(del["changed"], true);
    let mut deleted: Vec<String> = del["deleted"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    deleted.sort();
    assert_eq!(deleted, vec!["grp1", "grp_btn", "grp_card"]);

    let remaining = visual_names(
        &r.run("report.visuals", json!({"docId": doc, "page": "Overview"}))
            .await,
    );
    assert!(!remaining.contains(&"grp1".to_owned()));
    assert!(!remaining.contains(&"grp_card".to_owned()));
    assert!(!remaining.contains(&"grp_btn".to_owned()));

    // Focus on deleted `grp_card` was cleared; slicer `region` remains intact.
    let state = r
        .run("canvas.state", json!({"docId": doc, "page": "Overview"}))
        .await;
    assert!(state["interaction"].get("focus").is_none(), "{state}");
    assert_eq!(
        state["interaction"]["slicerSelections"]
            .as_object()
            .unwrap()
            .len(),
        1
    );
    let rendered = r
        .run("canvas.render", json!({"docId": doc, "page": "Overview"}))
        .await;
    assert!(
        rendered["visuals"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["name"] != "grp_card")
    );

    // Undo restores all group members and interactions.
    r.run("doc.undo", json!({"docId": doc})).await;
    let restored = visual_names(
        &r.run("report.visuals", json!({"docId": doc, "page": "Overview"}))
            .await,
    );
    assert!(restored.contains(&"grp1".to_owned()));
    assert!(restored.contains(&"grp_card".to_owned()));
    assert!(restored.contains(&"grp_btn".to_owned()));

    // Redo deletes again, then save deletes files & folders on disk.
    r.run("doc.redo", json!({"docId": doc})).await;
    r.run("doc.save", json!({"docId": doc})).await;
    assert!(
        !dir.path()
            .join("Mini.Report/definition/pages/overview/visuals/grp1")
            .exists()
    );
    assert!(
        !dir.path()
            .join("Mini.Report/definition/pages/overview/visuals/grp_card")
            .exists()
    );
    assert!(
        !dir.path()
            .join("Mini.Report/definition/pages/overview/visuals/grp_btn")
            .exists()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn copy_and_paste_cascade_clamp_z_tab_order_groups_and_cross_page() {
    let dir = tmp_dir("clip-cp-");
    let pbip = mini_pbip(dir.path());
    add_group_and_interactions(dir.path());

    let r = Runner::new();
    let doc = r.open(json!({"path": pbip, "autoRefresh": false})).await;

    // 1. Copy `total` (at x=10, y=60, w=180, h=90) and paste twice on same page.
    let copied = r
        .run(
            "report.clipboard.copy",
            json!({"docId": doc, "page": "Overview", "visuals": ["total"]}),
        )
        .await;
    assert_eq!(copied["payload"]["format"], "dashcraft.visuals");
    assert_eq!(copied["payload"]["version"], 1);

    let p1 = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "Overview"}),
        )
        .await;
    let p1_name = p1["visuals"][0].as_str().unwrap().to_owned();
    assert_ne!(p1_name, "total");

    let p2 = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "Overview"}),
        )
        .await;
    let p2_name = p2["visuals"][0].as_str().unwrap().to_owned();

    let visuals = r
        .run("report.visuals", json!({"docId": doc, "page": "Overview"}))
        .await;
    let v1 = find_visual(&visuals, &p1_name);
    let v2 = find_visual(&visuals, &p2_name);
    assert_eq!(v1["position"]["x"], 26.0);
    assert_eq!(v1["position"]["y"], 76.0);
    assert_eq!(v1["position"]["z"], 6000.0);
    assert_eq!(v1["position"]["tabOrder"], 6000);

    assert_eq!(v2["position"]["x"], 42.0);
    assert_eq!(v2["position"]["y"], 92.0);
    assert_eq!(v2["position"]["z"], 7000.0);
    assert_eq!(v2["position"]["tabOrder"], 7000);

    // 2. Paste onto another page ("Details") -> keeps original coordinates (10, 60).
    let p_details = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "Details"}),
        )
        .await;
    let pd_name = p_details["visuals"][0].as_str().unwrap().to_owned();
    let details_visuals = r
        .run("report.visuals", json!({"docId": doc, "page": "Details"}))
        .await;
    let vd = find_visual(&details_visuals, &pd_name);
    assert_eq!(vd["position"]["x"], 10.0);
    assert_eq!(vd["position"]["y"], 60.0);

    // 3. Explicit offset past page width (640) clamps cleanly inside [0, 640 - 180 = 460].
    let p_clamp = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "Details", "offset": {"x": 1000.0, "y": 500.0}}),
        )
        .await;
    let pc_name = p_clamp["visuals"][0].as_str().unwrap().to_owned();
    let details_visuals = r
        .run("report.visuals", json!({"docId": doc, "page": "Details"}))
        .await;
    let vc = find_visual(&details_visuals, &pc_name);
    assert_eq!(vc["position"]["x"], 460.0);
    assert_eq!(vc["position"]["y"], 270.0); // 360 - 90

    // 4. Copy group `grp1` and paste on Details -> parentGroupName & relative offsets preserved.
    let grp_copy = r
        .run(
            "report.clipboard.copy",
            json!({"docId": doc, "page": "Overview", "visuals": ["grp1"]}),
        )
        .await;
    assert_eq!(grp_copy["visuals"].as_array().unwrap().len(), 3);
    assert_eq!(
        grp_copy["payload"]["interactions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let grp_paste = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "Details"}),
        )
        .await;
    let pasted_names: Vec<String> = grp_paste["visuals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(pasted_names.len(), 3);
    let details_visuals = r
        .run("report.visuals", json!({"docId": doc, "page": "Details"}))
        .await;
    let new_grp = pasted_names
        .iter()
        .map(|n| find_visual(&details_visuals, n))
        .find(|v| v["isGroup"] == true)
        .unwrap();
    let new_card = pasted_names
        .iter()
        .map(|n| find_visual(&details_visuals, n))
        .find(|v| v["visualType"] == "cardVisual")
        .unwrap();
    let new_btn = pasted_names
        .iter()
        .map(|n| find_visual(&details_visuals, n))
        .find(|v| v["visualType"] == "actionButton")
        .unwrap();
    assert_eq!(new_card["parentGroupName"], new_grp["name"]);
    // Relative offset (10, 10) inside group was not double-shifted.
    assert_eq!(new_card["position"]["x"], 10.0);
    assert_eq!(new_card["position"]["y"], 10.0);

    // 5. Copy single child `grp_card` without its parent group -> promoted to page coords.
    let child_copy = r
        .run(
            "report.clipboard.copy",
            json!({"docId": doc, "page": "Overview", "visuals": ["grp_card"]}),
        )
        .await;
    assert_eq!(child_copy["payload"]["visuals"][0]["position"]["x"], 210.0); // 200 + 10
    assert_eq!(child_copy["payload"]["visuals"][0]["position"]["y"], 50.0); // 40 + 10
    assert!(
        child_copy["payload"]["visuals"][0]
            .get("parentGroupName")
            .is_none()
    );

    // Save & reopen preserves pasted visuals and remapped interactions.
    r.run("doc.save", json!({"docId": doc})).await;
    let doc2 = r.open(json!({"path": pbip, "autoRefresh": false})).await;
    let reopened = r
        .run("report.visuals", json!({"docId": doc2, "page": "Details"}))
        .await;
    assert!(visual_names(&reopened).contains(&new_grp["name"].as_str().unwrap().to_owned()));
    let entry2 = r.ws.get(&doc2).unwrap();
    let d2 = entry2.session().document();
    assert_eq!(d2.reports[0].pages[1].visual_interactions.len(), 1);
    assert_eq!(
        d2.reports[0].pages[1].visual_interactions[0].source,
        new_card["name"].as_str().unwrap()
    );
    assert_eq!(
        d2.reports[0].pages[1].visual_interactions[0].target,
        new_btn["name"].as_str().unwrap()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn copy_and_paste_across_documents_reports_missing_field_warnings() {
    let dir1 = tmp_dir("clip-doc1-");
    let pbip1 = mini_pbip(dir1.path());
    let dir2 = tmp_dir("clip-doc2-");
    let pbip2 = mini_pbip(dir2.path());
    // Rename table `Sales` to `Orders` in doc2 so pasted Sales references warn.
    let sales_tmdl = dir2
        .path()
        .join("Mini.SemanticModel/definition/tables/Sales.tmdl");
    let text = fs::read_to_string(&sales_tmdl)
        .unwrap()
        .replace("table Sales", "table Orders");
    fs::remove_file(&sales_tmdl).unwrap();
    fs::write(
        dir2.path()
            .join("Mini.SemanticModel/definition/tables/Orders.tmdl"),
        text,
    )
    .unwrap();
    let model_tmdl = dir2.path().join("Mini.SemanticModel/definition/model.tmdl");
    let mtext = fs::read_to_string(&model_tmdl)
        .unwrap()
        .replace("ref table Sales", "ref table Orders");
    fs::write(&model_tmdl, mtext).unwrap();

    let r = Runner::new();
    let d1 = r.open(json!({"path": pbip1, "autoRefresh": false})).await;
    let d2 = r.open(json!({"path": pbip2, "autoRefresh": false})).await;

    r.run(
        "report.clipboard.copy",
        json!({"docId": d1, "page": "Overview", "visuals": ["bars"]}),
    )
    .await;
    let pasted = r
        .run(
            "report.clipboard.paste",
            json!({"docId": d2, "page": "Details"}),
        )
        .await;
    assert_eq!(pasted["changed"], true);
    let warnings = pasted["warnings"].as_array().unwrap();
    assert!(
        !warnings.is_empty(),
        "expected missing field warnings: {pasted}"
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.as_str().unwrap().contains("Sales"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cut_and_paste_moves_visual_and_clears_canvas_state() {
    let dir = tmp_dir("clip-cut-");
    let pbip = mini_pbip(dir.path());

    let r = Runner::new();
    let doc = r.open(json!({"path": pbip, "autoRefresh": false})).await;
    r.run("data.refresh", json!({"docId": doc})).await;
    r.run("canvas.render", json!({"docId": doc, "page": "Overview"}))
        .await;
    r.run(
        "canvas.setSlicer",
        json!({"docId": doc, "page": "Overview", "visual": "region", "values": ["East"]}),
    )
    .await;

    let cut = r
        .run(
            "report.clipboard.cut",
            json!({"docId": doc, "page": "Overview", "visuals": ["region"]}),
        )
        .await;
    assert_eq!(cut["changed"], true);
    assert_eq!(cut["visuals"], json!(["region"]));
    let overview = r
        .run("report.visuals", json!({"docId": doc, "page": "Overview"}))
        .await;
    assert!(!visual_names(&overview).contains(&"region".to_owned()));

    let state = r
        .run("canvas.state", json!({"docId": doc, "page": "Overview"}))
        .await;
    assert!(
        state["interaction"]["slicerSelections"]
            .as_object()
            .unwrap()
            .is_empty()
    );

    let paste = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "Details"}),
        )
        .await;
    let pasted_name = paste["visuals"][0].as_str().unwrap();
    let details = r
        .run("report.visuals", json!({"docId": doc, "page": "Details"}))
        .await;
    assert!(visual_names(&details).contains(&pasted_name.to_owned()));

    // Undo paste, then undo cut -> region returns to Overview.
    r.run("doc.undo", json!({"docId": doc})).await;
    r.run("doc.undo", json!({"docId": doc})).await;
    let overview = r
        .run("report.visuals", json!({"docId": doc, "page": "Overview"}))
        .await;
    assert!(visual_names(&overview).contains(&"region".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn format_painter_same_type_cross_type_groups_and_undo() {
    let dir = tmp_dir("clip-fp-");
    let pbip = mini_pbip(dir.path());
    add_group_and_interactions(dir.path());

    // Add styling to `total` (cardVisual) and `bars` (clusteredBarChart), plus
    // a pie chart `pie` and second card `card2`.
    let total_path = dir
        .path()
        .join("Mini.Report/definition/pages/overview/visuals/total/visual.json");
    let mut total_json: Value =
        serde_json::from_str(&fs::read_to_string(&total_path).unwrap()).unwrap();
    total_json["visual"]["objects"] = json!({
        "accentBar": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}]
    });
    total_json["visual"]["visualContainerObjects"] = json!({
        "title": [{"properties": {
            "show": {"expr": {"Literal": {"Value": "true"}}},
            "text": {"expr": {"Literal": {"Value": "'Source Card'"}}},
            "fontColor": {"solid": {"color": {"expr": {"Literal": {"Value": "'#123456'"}}}}}
        }}],
        "background": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}],
        "visualLink": [{"properties": {"type": {"expr": {"Literal": {"Value": "'Back'"}}}}}]
    });
    write_json(&total_path, &total_json);

    let grp_card_path = dir
        .path()
        .join("Mini.Report/definition/pages/overview/visuals/grp_card/visual.json");
    let mut grp_card_json: Value =
        serde_json::from_str(&fs::read_to_string(&grp_card_path).unwrap()).unwrap();
    grp_card_json["visual"]["visualContainerObjects"] = json!({
        "title": [{"properties": {"text": {"expr": {"Literal": {"Value": "'Keep My Title'"}}}}}]
    });
    write_json(&grp_card_path, &grp_card_json);

    let bars_path = dir
        .path()
        .join("Mini.Report/definition/pages/overview/visuals/bars/visual.json");
    let mut bars_json: Value =
        serde_json::from_str(&fs::read_to_string(&bars_path).unwrap()).unwrap();
    bars_json["visual"]["objects"] = json!({
        "legend": [{"properties": {"show": {"expr": {"Literal": {"Value": "false"}}}}}],
        "categoryAxis": [{"properties": {"show": {"expr": {"Literal": {"Value": "false"}}}}}],
        "dataPoint": [
            {"properties": {"defaultColor": {"solid": {"color": "#2F6B4F"}}}},
            {"properties": {"fill": {"solid": {"color": "#FF0000"}}}, "selector": {"data": [{"scopeId": {"Comparison": {}}}]}}
        ]
    });
    bars_json["visual"]["visualContainerObjects"] = json!({
        "border": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}]
    });
    write_json(&bars_path, &bars_json);

    write_json(
        &dir.path()
            .join("Mini.Report/definition/pages/overview/visuals/pie/visual.json"),
        &json!({
            "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.4.0/schema.json",
            "name": "pie",
            "position": {"x": 10, "y": 10, "z": 6000, "width": 120, "height": 120, "tabOrder": 6000},
            "visual": {
                "visualType": "pieChart",
                "objects": {
                    "slices": [{"properties": {"innerRadiusRatio": {"expr": {"Literal": {"Value": "40L"}}}}}]
                }
            }
        }),
    );

    let r = Runner::new();
    let doc = r.open(json!({"path": pbip, "autoRefresh": false})).await;

    // 1. Source cannot be a visual group.
    let err = r
        .try_run(
            "report.formatPainter.apply",
            json!({
                "docId": doc,
                "sourcePage": "Overview",
                "sourceVisual": "grp1",
                "targetPage": "Overview",
                "targetVisual": "total"
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, OpErrorCode::InvalidParams);

    // 2. Apply `total` onto group `grp1` -> cascades to `grp_card` & `grp_btn` in 1 undo step.
    let fp_group = r
        .run(
            "report.formatPainter.apply",
            json!({
                "docId": doc,
                "sourcePage": "Overview",
                "sourceVisual": "total",
                "targetPage": "Overview",
                "targetVisual": "grp1"
            }),
        )
        .await;
    assert_eq!(fp_group["changed"], true);
    let mut applied_to: Vec<String> = fp_group["appliedTo"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    applied_to.sort();
    assert_eq!(applied_to, vec!["grp_btn", "grp_card"]);

    {
        let entry = r.ws.get(&doc).unwrap();
        let d = entry.session().document();
        let grp_card = d.reports[0].pages[0].visual("grp_card").unwrap();
        let grp_btn = d.reports[0].pages[0].visual("grp_btn").unwrap();
        // Same visualType (`cardVisual`): copied accentBar and title fontColor, preserved title.text, dropped source visualLink!
        assert!(grp_card.objects.get("accentBar").is_some());
        assert_eq!(
            grp_card.container_objects["title"][0]["properties"]["text"],
            json!({"expr": {"Literal": {"Value": "'Keep My Title'"}}})
        );
        assert!(grp_card.container_objects.get("visualLink").is_none());
        // Cross visualType (`cardVisual` -> `actionButton`): preserved button `text.text`, got container background!
        assert_eq!(
            grp_btn.objects["text"][0]["properties"]["text"],
            json!({"expr": {"Literal": {"Value": "'Go'"}}})
        );
        assert!(grp_btn.container_objects.get("background").is_some());
    }

    // One undo reverts both `grp_card` and `grp_btn`.
    r.run("doc.undo", json!({"docId": doc})).await;
    {
        let entry = r.ws.get(&doc).unwrap();
        let d = entry.session().document();
        assert!(
            d.reports[0].pages[0]
                .visual("grp_card")
                .unwrap()
                .objects
                .is_null()
        );
        assert!(
            d.reports[0].pages[0]
                .visual("grp_btn")
                .unwrap()
                .container_objects
                .is_null()
        );
    }

    // 3. Cross visualType (`clusteredBarChart` -> `pieChart`).
    let fp_cross = r
        .run(
            "report.formatPainter.apply",
            json!({
                "docId": doc,
                "sourcePage": "Overview",
                "sourceVisual": "bars",
                "targetPage": "Overview",
                "targetVisual": "pie"
            }),
        )
        .await;
    assert_eq!(fp_cross["appliedTo"], json!(["pie"]));
    let entry = r.ws.get(&doc).unwrap();
    let d = entry.session().document();
    let pie = d.reports[0].pages[0].visual("pie").unwrap();
    assert!(pie.objects.get("legend").is_some());
    assert!(pie.objects.get("categoryAxis").is_none());
    assert!(pie.objects.get("slices").is_some());
    assert_eq!(pie.objects["dataPoint"].as_array().unwrap().len(), 1);
    assert!(pie.container_objects.get("border").is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn recovery_journal_replays_cut_paste_and_format_painter_deterministically() {
    let dir = tmp_dir("clip-rec-");
    let pbip = mini_pbip(dir.path());
    let bars_path = dir
        .path()
        .join("Mini.Report/definition/pages/overview/visuals/bars/visual.json");
    let mut bars_json: Value =
        serde_json::from_str(&fs::read_to_string(&bars_path).unwrap()).unwrap();
    bars_json["visual"]["visualContainerObjects"] = json!({
        "border": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}]
    });
    write_json(&bars_path, &bars_json);
    let store_dir = dir.path().join("recovery-store");

    let expected_snapshot = {
        let ws = Workspace::new();
        ws.set_recovery(Some(RecoveryStore::new(&store_dir)));
        let r = Runner::with(Registry::default_catalog(), ws);
        let doc = r.open(json!({"path": pbip, "autoRefresh": false})).await;

        r.run(
            "report.clipboard.cut",
            json!({"docId": doc, "page": "Overview", "visuals": ["total"]}),
        )
        .await;
        // Paste WITHOUT passing `payload` or `names` (relies on workspace clipboard & generated names).
        let paste = r
            .run(
                "report.clipboard.paste",
                json!({"docId": doc, "page": "Details"}),
            )
            .await;
        let pasted_name = paste["visuals"][0].as_str().unwrap().to_owned();

        // Subsequent edits address the pasted visual by its generated name!
        r.run(
            "report.visual.move",
            json!({"docId": doc, "page": "Details", "visual": pasted_name, "x": 120.0, "y": 80.0}),
        )
        .await;
        r.run(
            "report.formatPainter.apply",
            json!({
                "docId": doc,
                "sourcePage": "Overview",
                "sourceVisual": "bars",
                "targetPage": "Details",
                "targetVisual": pasted_name
            }),
        )
        .await;

        let entry = r.ws.get(&doc).unwrap();
        let d = entry.session().document();
        (
            d.reports[0].pages[0].visuals.clone(),
            d.reports[0].pages[1].visuals.clone(),
        )
        // Drop Workspace without saving (crash simulation).
    };

    // Fresh Workspace with no clipboard in memory restores the journal cleanly.
    let ws = Workspace::new();
    ws.set_recovery(Some(RecoveryStore::new(&store_dir)));
    let r = Runner::with(Registry::default_catalog(), ws);
    let list = r.run("doc.recovery.list", json!({})).await;
    let recovery_id = list["journals"][0]["recoveryId"]
        .as_str()
        .unwrap()
        .to_owned();
    let restored = r
        .run("doc.recovery.restore", json!({"recoveryId": recovery_id}))
        .await;
    assert_eq!(restored["edits"], 4, "{restored}");
    assert_eq!(restored["replayed"], 4, "{restored}");
    assert!(restored.get("failed").is_none(), "{restored}");

    let restored_doc_id = restored["docId"].as_str().unwrap();
    let entry = r.ws.get(restored_doc_id).unwrap();
    let d = entry.session().document();
    assert_eq!(
        d.reports[0].pages[0].visuals.len(),
        expected_snapshot.0.len()
    );
    assert_eq!(
        d.reports[0].pages[1].visuals.len(),
        expected_snapshot.1.len()
    );
    for (got, want) in d.reports[0].pages[1]
        .visuals
        .iter()
        .zip(&expected_snapshot.1)
    {
        assert_eq!(got.name, want.name);
        assert_eq!(got.position, want.position);
        assert_eq!(got.objects, want.objects);
        assert_eq!(got.container_objects, want.container_objects);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn legacy_pbix_copy_populates_legacy_containers_and_save_as_persists() {
    // Build a synthetic PBIR-Legacy PBIP (`report.json`) so legacy testing runs everywhere.
    let dir = tmp_dir("clip-legacy-");
    let out_dir = dir.path().join("saved-pbip");
    let proj_dir = dir.path().join("legacy-proj");
    let legacy_pbip = proj_dir.join("Legacy.pbip");
    write_json(
        &legacy_pbip,
        &json!({"version": "1.0", "artifacts": [{"report": {"path": "Legacy.Report"}}]}),
    );
    write_json(
        &proj_dir.join("Legacy.SemanticModel/definition.pbism"),
        &json!({"version": "4.2", "settings": {}}),
    );
    fs::create_dir_all(proj_dir.join("Legacy.SemanticModel/definition")).unwrap();
    fs::write(
        proj_dir.join("Legacy.SemanticModel/definition/database.tmdl"),
        "database\n\tcompatibilityLevel: 1567\n",
    )
    .unwrap();
    fs::write(
        proj_dir.join("Legacy.SemanticModel/definition/model.tmdl"),
        "model Model\n\tculture: en-US\n",
    )
    .unwrap();
    write_json(
        &proj_dir.join("Legacy.Report/definition.pbir"),
        &json!({"version": "1.0", "datasetReference": {"byPath": {"path": "../Legacy.SemanticModel"}}}),
    );
    let vc_cfg = serde_json::to_string(&json!({
        "name": "legacy_btn",
        "layouts": [{"id": 0, "position": {"x": 20, "y": 30, "z": 1000, "width": 120, "height": 40, "tabOrder": 1000}}],
        "singleVisual": {
            "visualType": "actionButton",
            "objects": {"text": [{"properties": {"text": {"expr": {"Literal": {"Value": "'Click'"}}}}}]},
            "vcObjects": {"border": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}]}
        }
    }))
    .unwrap();
    write_json(
        &proj_dir.join("Legacy.Report/report.json"),
        &json!({
            "id": 1,
            "sections": [{
                "id": 0,
                "name": "ReportSection",
                "displayName": "Page 1",
                "ordinal": 0,
                "width": 1280,
                "height": 720,
                "visualContainers": [{
                    "id": 101,
                    "x": 20, "y": 30, "z": 1000, "width": 120, "height": 40, "tabOrder": 1000,
                    "config": vc_cfg,
                    "filters": "[]"
                }]
            }],
            "config": "{}"
        }),
    );

    let r = Runner::new();
    let doc = r
        .open(json!({"path": s(&legacy_pbip), "autoRefresh": false}))
        .await;
    let copied = r
        .run(
            "report.clipboard.copy",
            json!({"docId": doc, "page": "ReportSection", "visuals": ["legacy_btn"]}),
        )
        .await;
    assert!(
        copied["payload"]["legacyContainers"].is_array(),
        "expected legacyContainers in payload: {copied}"
    );
    let pasted = r
        .run(
            "report.clipboard.paste",
            json!({"docId": doc, "page": "ReportSection"}),
        )
        .await;
    let pasted_name = pasted["visuals"][0].as_str().unwrap().to_owned();
    // Save in-place on PBIR-Legacy PBIP and reopen.
    r.run("doc.save", json!({"docId": doc})).await;
    let doc_reopened = r
        .open(json!({"path": s(&legacy_pbip), "autoRefresh": false}))
        .await;
    let visuals_reopened = r
        .run(
            "report.visuals",
            json!({"docId": doc_reopened, "page": "ReportSection"}),
        )
        .await;
    assert!(visual_names(&visuals_reopened).contains(&pasted_name));

    // Also test PBIR PBIX saveAs if MS_PBIX exists, and Acme Outfitters PBIP.
    if let Some(pbix) = fixture(MS_PBIX) {
        let pbix_doc = r
            .open(json!({"path": s(&pbix), "autoRefresh": false}))
            .await;
        let pages = r.run("report.pages", json!({"docId": pbix_doc})).await;
        let page_name = pages["pages"][0]["name"].as_str().unwrap().to_owned();
        let visuals = r
            .run(
                "report.visuals",
                json!({"docId": pbix_doc, "page": page_name}),
            )
            .await;
        let first_visual = visuals["visuals"][0]["name"].as_str().unwrap().to_owned();
        r.run(
            "report.clipboard.copy",
            json!({"docId": pbix_doc, "page": page_name, "visuals": [first_visual]}),
        )
        .await;
        let pasted = r
            .run(
                "report.clipboard.paste",
                json!({"docId": pbix_doc, "page": page_name}),
            )
            .await;
        let pasted_name = pasted["visuals"][0].as_str().unwrap().to_owned();
        let saved = r
            .run(
                "doc.saveAs",
                json!({"docId": pbix_doc, "outDir": s(&out_dir)}),
            )
            .await;
        let pbip_path = out_dir.join(saved["pbipFile"].as_str().unwrap());
        let doc2 = r
            .open(json!({"path": s(&pbip_path), "autoRefresh": false}))
            .await;
        let visuals2 = r
            .run("report.visuals", json!({"docId": doc2, "page": page_name}))
            .await;
        assert!(visual_names(&visuals2).contains(&pasted_name));
    }

    let Some(acme) = fixture(PBIP) else {
        return;
    };
    let Some(blob_map) = fixture(BLOB_MAP) else {
        return;
    };
    let acme_doc = r
        .open(json!({"path": s(&acme), "blobMap": s(&blob_map), "autoRefresh": false}))
        .await;
    let acme_visuals = r.run("report.visuals", json!({"docId": acme_doc})).await;
    let v_a = acme_visuals["visuals"][0]["name"]
        .as_str()
        .unwrap()
        .to_owned();
    let copy_acme = r
        .run(
            "report.clipboard.copy",
            json!({"docId": acme_doc, "visuals": [v_a]}),
        )
        .await;
    assert!(copy_acme["payload"].get("legacyContainers").is_none());
}
