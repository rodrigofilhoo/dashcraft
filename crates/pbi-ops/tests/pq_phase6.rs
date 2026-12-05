//! Integration tests for Phase 6: Power Query Editor, Enter Data, Local Connectors,
//! Recent Sources, and Triple Refresh Mode through `Registry::execute`.

#![allow(clippy::unwrap_used)]

use pbi_ops::commands::catalog;
use pbi_ops::{Ctx, Workspace};
use serde_json::json;
use tempfile::TempDir;

async fn exec(ws: &Workspace, cmd: &str, params: serde_json::Value) -> serde_json::Value {
    let reg = catalog();
    reg.execute(ws, cmd, params, &Ctx::default())
        .await
        .unwrap_or_else(|e| panic!("{cmd} failed: {e:?}"))
}

fn acme_path() -> String {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../reference/examples/acme-outfitters/AcmeOutfitters.pbip");
    root.to_string_lossy().into_owned()
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_stored_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let nlen = name.len() as u16;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&nlen.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&nlen.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    std::fs::write(path, out).unwrap();
}

fn write_synthetic_xlsx(path: &std::path::Path) {
    write_stored_zip(
        path,
        &[
            ("[Content_Types].xml", br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"></Types>"#),
            ("xl/workbook.xml", br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sales" sheetId="1" r:id="rId1"/></sheets></workbook>"#),
            ("xl/_rels/workbook.xml.rels", br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#),
            ("xl/sharedStrings.xml", br#"<?xml version="1.0" encoding="UTF-8"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="3" uniqueCount="3"><si><t>Product</t></si><si><t>Qty</t></si><si><t>Widget</t></si></sst>"#),
            ("xl/worksheets/sheet1.xml", br#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2"><v>42</v></c></row></sheetData></worksheet>"#),
        ],
    );
}

#[tokio::test]
async fn enter_data_query_crud_preview_and_transforms() {
    let ws = Workspace::new();
    let opened = exec(
        &ws,
        "doc.open",
        json!({ "path": acme_path(), "autoRefresh": false }),
    )
    .await;
    let doc_id = opened["docId"].as_str().unwrap().to_owned();

    // Enter Data
    let entered = exec(
        &ws,
        "query.enterData",
        json!({
            "docId": doc_id,
            "tableName": "ManualRegions",
            "columns": [
                { "name": "Region", "dataType": "text" },
                { "name": "Target", "dataType": "int64" }
            ],
            "rows": [
                ["North", 100],
                ["South", 250]
            ]
        }),
    )
    .await;
    assert_eq!(entered["table"], "ManualRegions");
    assert_eq!(entered["rows"], 2);
    let m_expr = entered["mExpression"].as_str().unwrap().to_owned();
    assert!(m_expr.contains("Binary.Decompress"));

    // Preview with profiling
    let preview = exec(
        &ws,
        "query.preview",
        json!({
            "docId": doc_id,
            "mExpression": m_expr,
            "includeProfiles": true
        }),
    )
    .await;
    assert_eq!(preview["valueKind"], "table");
    assert_eq!(preview["rows"].as_array().unwrap().len(), 2);
    assert_eq!(preview["profiles"].as_array().unwrap().len(), 2);

    // Apply transform (keepTopRows = 1)
    let transformed = exec(
        &ws,
        "query.applyTransform",
        json!({
            "mExpression": m_expr,
            "transform": { "kind": "keepTopRows", "count": 1 }
        }),
    )
    .await;
    let next_m = transformed["mExpression"].as_str().unwrap();
    assert!(next_m.contains("Table.FirstN"));

    // Query CRUD: create, update, list, delete
    let created = exec(
        &ws,
        "query.create",
        json!({ "docId": doc_id, "name": "MyHelper", "isParameter": true, "parameterType": "Text" }),
    )
    .await;
    assert_eq!(created["name"], "MyHelper");

    let list = exec(&ws, "query.list", json!({ "docId": doc_id })).await;
    assert!(
        list["queries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q["name"] == "MyHelper")
    );

    exec(
        &ws,
        "query.update",
        json!({ "docId": doc_id, "name": "MyHelper", "mExpression": "\"updated\"" }),
    )
    .await;

    exec(
        &ws,
        "query.delete",
        json!({ "docId": doc_id, "name": "MyHelper" }),
    )
    .await;
}

#[tokio::test]
async fn local_connectors_recent_sources_and_triple_refresh() {
    let dir = TempDir::new().unwrap();
    let csv_path = dir.path().join("items.csv");
    std::fs::write(&csv_path, "id,name\n1,Alpha\n2,Beta\n").unwrap();

    let json_path = dir.path().join("items.json");
    std::fs::write(&json_path, r#"[{"k":"a","v":1},{"k":"b","v":2}]"#).unwrap();

    let xml_path = dir.path().join("items.xml");
    std::fs::write(
        &xml_path,
        r#"<Catalog><Item id="1"><Name>Pen</Name></Item></Catalog>"#,
    )
    .unwrap();

    let xlsx_path = dir.path().join("book.xlsx");
    write_synthetic_xlsx(&xlsx_path);

    let ws = Workspace::new();
    let opened = exec(
        &ws,
        "doc.open",
        json!({ "path": acme_path(), "autoRefresh": false }),
    )
    .await;
    let doc_id = opened["docId"].as_str().unwrap().to_owned();

    // Preview Excel Navigator + Import
    let xlsx_nav = exec(
        &ws,
        "data.previewLocalSource",
        json!({ "docId": doc_id, "kind": "excel", "path": xlsx_path.to_string_lossy() }),
    )
    .await;
    assert_eq!(xlsx_nav["items"][0]["name"], "Sales");
    assert_eq!(xlsx_nav["items"][0]["rows"][0][0], "Widget");

    let imported_xlsx = exec(
        &ws,
        "data.importLocalSource",
        json!({
            "docId": doc_id,
            "kind": "excel",
            "path": xlsx_path.to_string_lossy(),
            "tableName": "ExcelSales",
            "item": "Sales"
        }),
    )
    .await;
    assert_eq!(imported_xlsx["table"], "ExcelSales");
    assert_eq!(imported_xlsx["rows"], 1);

    // Preview CSV, JSON, XML, Folder
    let csv_nav = exec(
        &ws,
        "data.previewLocalSource",
        json!({ "docId": doc_id, "kind": "csv", "path": csv_path.to_string_lossy() }),
    )
    .await;
    assert_eq!(csv_nav["items"][0]["rows"].as_array().unwrap().len(), 2);

    let json_nav = exec(
        &ws,
        "data.previewLocalSource",
        json!({ "docId": doc_id, "kind": "json", "path": json_path.to_string_lossy() }),
    )
    .await;
    assert_eq!(json_nav["items"][0]["rows"].as_array().unwrap().len(), 2);

    let xml_nav = exec(
        &ws,
        "data.previewLocalSource",
        json!({ "docId": doc_id, "kind": "xml", "path": xml_path.to_string_lossy() }),
    )
    .await;
    assert_eq!(xml_nav["items"][0]["name"], "Catalog");

    let folder_nav = exec(
        &ws,
        "data.previewLocalSource",
        json!({ "docId": doc_id, "kind": "folder", "path": dir.path().to_string_lossy() }),
    )
    .await;
    assert_eq!(folder_nav["items"][0]["rows"].as_array().unwrap().len(), 4);

    // Recent sources cap & UTF-16 truncation (tested via long filename)
    let long_name = format!("{}.csv", "a".repeat(120));
    let long_csv = dir.path().join(&long_name);
    std::fs::write(&long_csv, "c\n1\n").unwrap();
    exec(
        &ws,
        "data.previewLocalSource",
        json!({ "docId": doc_id, "kind": "csv", "path": long_csv.to_string_lossy() }),
    )
    .await;

    let recent = exec(&ws, "data.recentSources.list", json!({})).await;
    let sources = recent["sources"].as_array().unwrap();
    assert!(!sources.is_empty());
    assert!(sources.len() <= 15);
    assert_eq!(
        sources[0]["title"].as_str().unwrap().encode_utf16().count(),
        103
    );

    // Triple refresh: schemaOnly loads 0 rows
    let schema_only = exec(
        &ws,
        "data.refresh",
        json!({ "docId": doc_id, "tables": ["ExcelSales"], "source": "query", "mode": "schemaOnly" }),
    )
    .await;
    let tbl = schema_only["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "ExcelSales")
        .unwrap();
    assert_eq!(tbl["rows"], 0);
}
