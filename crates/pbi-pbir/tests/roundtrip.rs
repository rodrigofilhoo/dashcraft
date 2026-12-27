#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Lossless round-trip of every PBIR file of the Acme Outfitters example
//! reports (the PBIR inside the Microsoft sample PBIX files is checked by
//! `pbi-core`'s `readers.rs`, which opens the packages).

mod common;

use common::{DirSource, report_folders};
use pbi_pbir::json::first_difference;
use pbi_pbir::theme::ThemeJson;
use pbi_pbir::{
    DefinitionPbir, MemoryFileSource, PageJson, PagesJson, PbirFileKind, Platform,
    ReportExtensionsJson, ReportJson, VersionJson, VisualContainerJson,
    VisualContainerMobileStateJson, read_pbir, to_report_ast, visual_to_pbir, write_pbir,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn retyped<T: DeserializeOwned + Serialize>(original: &Value) -> Result<Value, String> {
    let typed: T = serde_json::from_value(original.clone()).map_err(|e| e.to_string())?;
    serde_json::to_value(&typed).map_err(|e| e.to_string())
}

fn is_json_path(path: &str) -> bool {
    path.ends_with(".json") || path.ends_with(".pbir") || path.ends_with(".platform")
}

/// Every JSON file under every fixture report folder: typed parse +
/// re-serialize gives identical JSON (key order and number text included).
#[test]
fn every_fixture_json_file_round_trips_through_its_typed_struct() {
    let (mut checked, mut bookmarks) = (0, 0);
    for (label, folder) in report_folders() {
        let source = DirSource(folder.clone());
        let mut paths = pbi_pbir::FileSource::list(&source, "");
        paths.sort();
        for path in paths.into_iter().filter(|p| is_json_path(p)) {
            let bytes = std::fs::read(folder.join(&path)).unwrap();
            let original: Value = serde_json::from_slice(&bytes).unwrap();
            let back = match PbirFileKind::of(&path) {
                PbirFileKind::DefinitionPbir => retyped::<DefinitionPbir>(&original),
                PbirFileKind::Platform => retyped::<Platform>(&original),
                PbirFileKind::Report => retyped::<ReportJson>(&original),
                PbirFileKind::Version => retyped::<VersionJson>(&original),
                PbirFileKind::Pages => retyped::<PagesJson>(&original),
                PbirFileKind::ReportExtensions => retyped::<ReportExtensionsJson>(&original),
                PbirFileKind::Page { .. } => retyped::<PageJson>(&original),
                PbirFileKind::Visual { .. } => retyped::<VisualContainerJson>(&original),
                PbirFileKind::Mobile { .. } => retyped::<VisualContainerMobileStateJson>(&original),
                PbirFileKind::Other if path.starts_with("StaticResources/") => {
                    retyped::<ThemeJson>(&original)
                }
                // Bookmarks are not typed; they are kept byte for byte (checked below).
                PbirFileKind::Other if path.starts_with("definition/bookmarks/") => {
                    bookmarks += 1;
                    continue;
                }
                PbirFileKind::Other => panic!("{label}/{path}: unexpected JSON file"),
            }
            .unwrap_or_else(|e| panic!("{label}/{path}: {e}"));
            assert_eq!(back, original, "{label}/{path}: values differ");
            assert_eq!(
                first_difference(&back, &original),
                None,
                "{label}/{path}: key order or number text differs"
            );
            checked += 1;
        }
    }
    println!("round-tripped {checked} JSON files ({bookmarks} bookmark files untyped)");
    if report_folders().len() == 3 {
        assert!(checked >= 100, "only {checked} files checked");
        assert_eq!(bookmarks, 3);
    }
}

/// `read_pbir` + `write_pbir` reproduces every file byte for byte.
#[test]
fn read_then_write_is_byte_identical() {
    let (mut total, mut identical) = (0, 0);
    for (label, folder) in report_folders() {
        let report = read_pbir(&DirSource(folder.clone())).unwrap();
        assert!(
            report.diagnostics.is_empty(),
            "{label}: {:?}",
            report.diagnostics
        );
        let written = write_pbir(&report);
        assert_eq!(
            written.iter().map(|(p, _)| p).collect::<Vec<_>>(),
            report.files.keys().collect::<Vec<_>>(),
            "{label}: file set changed"
        );
        for (path, bytes) in written {
            let original = std::fs::read(folder.join(&path)).unwrap();
            total += 1;
            if bytes == original {
                identical += 1;
            } else {
                println!("{label}/{path}: bytes differ");
            }
            if is_json_path(&path) {
                let a: Value = serde_json::from_slice(&bytes).unwrap();
                let b: Value = serde_json::from_slice(&original).unwrap();
                assert_eq!(first_difference(&a, &b), None, "{label}/{path}");
            }
        }
    }
    println!("{identical}/{total} files byte-identical");
    assert_eq!(identical, total);
}

/// Edits survive: a moved visual is written with the new position, other
/// keys keep their order, and a deleted visual's file is dropped.
#[test]
fn edited_reports_write_minimal_changes() {
    let Some(folder) = common::report_folder("stores") else {
        return;
    };
    let mut report = read_pbir(&DirSource(folder)).unwrap();
    let page = &mut report.pages[0];
    let removed = page.visual_path(&page.visuals[1]);
    let moved = page.visual_path(&page.visuals[0]);
    page.visuals[0].visual.position.as_mut().unwrap().x = Some(serde_json::Number::from(5));
    page.visuals.remove(1);
    let written = write_pbir(&report);
    assert!(written.iter().all(|(p, _)| *p != removed));
    let (_, bytes) = written.iter().find(|(p, _)| *p == moved).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(
        text.contains("\"position\": {\n    \"x\": 5,\n    \"y\""),
        "{text}"
    );
}

/// `reportExtensions.json` is typed: its measures reach the report AST
/// (entity by entity, unknown keys kept), and it is written back byte for
/// byte, or with an edited expression and nothing else changed.
#[test]
fn report_extensions_are_report_measures() {
    let ext = r#"{
  "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/reportExtension/1.0.0/schema.json",
  "name": "extension",
  "entities": [
    {
      "name": "Orders",
      "measures": [
        {
          "name": "Avg Line",
          "dataType": "Double",
          "expression": "DIVIDE([Total Sales], COUNTROWS(Orders))",
          "formatString": "0.00",
          "dataCategory": "Uncategorized",
          "references": {
            "measures": [
              {
                "entity": "Orders",
                "name": "Total Sales"
              }
            ]
          }
        },
        {
          "name": "Avg Line x2",
          "dataType": "Double",
          "expression": "[Avg Line] * 2",
          "hidden": true,
          "references": {
            "unrecognizedReferences": false,
            "measures": [
              {
                "schema": "extension",
                "entity": "Orders",
                "name": "Avg Line"
              }
            ]
          }
        }
      ]
    },
    {
      "name": "Stores"
    }
  ]
}"#;
    let src: MemoryFileSource = [
        ("definition/report.json", "{}"),
        ("definition/reportExtensions.json", ext),
    ]
    .into_iter()
    .collect();
    let mut report = read_pbir(&src).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let (ast, _) = to_report_ast(&report);
    let names: Vec<_> = ast
        .measures
        .iter()
        .map(|m| (m.table.as_str(), m.name.as_str(), m.hidden))
        .collect();
    assert_eq!(
        names,
        [
            ("Orders", "Avg Line", false),
            ("Orders", "Avg Line x2", true)
        ]
    );
    let first = &ast.measures[0];
    assert_eq!(first.data_type.as_deref(), Some("Double"));
    assert_eq!(first.format_string.as_deref(), Some("0.00"));
    assert_eq!(
        first.references[0],
        pbi_model::MeasureReference {
            schema: String::new(),
            table: "Orders".into(),
            name: "Total Sales".into(),
        }
    );
    assert_eq!(ast.measures[1].references[0].schema, "extension");

    let path = "definition/reportExtensions.json";
    let written = write_pbir(&report);
    let (_, bytes) = written.iter().find(|(p, _)| p == path).unwrap();
    assert_eq!(bytes.as_slice(), ext.as_bytes());

    let entities = report
        .extensions
        .as_mut()
        .and_then(|e| e.entities.as_mut())
        .unwrap();
    let measure = &mut entities[0].measures.as_mut().unwrap()[0];
    measure.expression = Some("DIVIDE([Revenue], COUNTROWS(Orders))".into());
    let written = write_pbir(&report);
    let (_, bytes) = written.iter().find(|(p, _)| p == path).unwrap();
    let expected = ext.replace("[Total Sales], COUNTROWS", "[Revenue], COUNTROWS");
    assert_eq!(String::from_utf8_lossy(bytes), expected);
}

#[test]
fn visual_to_pbir_round_trips_every_acme_visual_and_groups() {
    let mut checked = 0usize;
    for (label, folder) in report_folders() {
        let pbir = read_pbir(&DirSource(folder)).unwrap();
        let (ast, diags) = to_report_ast(&pbir);
        assert!(diags.is_empty(), "{label}: {diags:?}");
        for page in &ast.pages {
            let pbir_page = pbir.page(&page.name).unwrap();
            for visual in &page.visuals {
                let pbir_visual = pbir_page
                    .visuals
                    .iter()
                    .find(|v| v.visual.name.as_deref() == Some(visual.name.as_str()))
                    .unwrap();
                let original = serde_json::to_value(&pbir_visual.visual).unwrap();
                let rebuilt = visual_to_pbir(visual).unwrap();
                let round_tripped = serde_json::to_value(&rebuilt).unwrap();
                pretty_assertions::assert_eq!(
                    round_tripped,
                    original,
                    "{label}/{}/{}",
                    page.name,
                    visual.name
                );
                checked += 1;
            }
        }
    }
    if report_folders().len() == 3 {
        assert!(checked >= 20, "only {checked} visuals checked");
    }

    // Synthetic group, child visual, hidden, annotations, howCreated, filters.
    let group_json = serde_json::json!({
        "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.13.0/schema.json",
        "name": "grp1",
        "position": {"x": 10, "y": 20, "z": 1000, "height": 200, "width": 300, "tabOrder": 0},
        "visualGroup": {
            "displayName": "KPI Group",
            "groupMode": "ScaleMode",
            "objects": {"background": [{"properties": {}}]}
        },
        "isHidden": true,
        "annotations": [{"name": "note", "value": "test"}],
        "howCreated": "User"
    });
    let child_json = serde_json::json!({
        "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.13.0/schema.json",
        "name": "child1",
        "position": {"x": 5, "y": 5, "z": 2000, "height": 100, "width": 120, "angle": 45},
        "visual": {
            "visualType": "textbox",
            "objects": {"general": [{"properties": {"paragraphs": [{"textRuns": [{"value": "Hello"}]}]}}]},
            "visualContainerObjects": {"title": [{"properties": {"show": {"expr": {"Literal": {"Value": "true"}}}}}]},
            "drillFilterOtherVisuals": true
        },
        "parentGroupName": "grp1"
    });
    let src: MemoryFileSource = [
        ("definition/report.json", "{}"),
        (
            "definition/pages/p1/page.json",
            r#"{"name":"p1","displayName":"P1"}"#,
        ),
        (
            "definition/pages/p1/visuals/grp1/visual.json",
            &group_json.to_string(),
        ),
        (
            "definition/pages/p1/visuals/child1/visual.json",
            &child_json.to_string(),
        ),
    ]
    .into_iter()
    .collect();
    let pbir = read_pbir(&src).unwrap();
    let (ast, _) = to_report_ast(&pbir);
    let p1 = &ast.pages[0];
    let rebuilt_group =
        serde_json::to_value(visual_to_pbir(p1.visual("grp1").unwrap()).unwrap()).unwrap();
    let rebuilt_child =
        serde_json::to_value(visual_to_pbir(p1.visual("child1").unwrap()).unwrap()).unwrap();
    pretty_assertions::assert_eq!(rebuilt_group, group_json);
    pretty_assertions::assert_eq!(rebuilt_child, child_json);
}

#[test]
fn mobile_json_round_trips_byte_identical_and_omits_when_cleared() {
    let visual_bytes = r#"{
  "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainer/2.13.0/schema.json",
  "name": "v1",
  "position": {
    "x": 10,
    "y": 20,
    "z": 1000,
    "height": 200,
    "width": 300
  },
  "visual": {
    "visualType": "card"
  }
}"#;
    let mobile_bytes = r#"{
  "$schema": "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainerMobileState/2.7.0/schema.json",
  "position": {
    "x": 0.0,
    "y": 0,
    "z": 1000,
    "height": 120,
    "width": 324,
    "tabOrder": 1
  },
  "objects": {
    "labels": [
      {
        "properties": {
          "fontSize": {
            "expr": {
              "Literal": {
                "Value": "14D"
              }
            }
          }
        }
      }
    ]
  },
  "visualContainerObjects": {
    "title": [
      {
        "properties": {
          "show": {
            "expr": {
              "Literal": {
                "Value": "true"
              }
            }
          }
        }
      }
    ]
  },
  "customMobileExtra": "preserved"
}"#;
    let src: MemoryFileSource = [
        ("definition/report.json", "{}"),
        (
            "definition/pages/p1/page.json",
            r#"{"name":"p1","displayName":"P1"}"#,
        ),
        ("definition/pages/p1/visuals/v1/visual.json", visual_bytes),
        ("definition/pages/p1/visuals/v1/mobile.json", mobile_bytes),
    ]
    .into_iter()
    .collect();

    let mut pbir = read_pbir(&src).unwrap();
    let (ast, diags) = to_report_ast(&pbir);
    assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
    let v1 = ast.pages[0].visual("v1").unwrap();
    let mobile = v1.mobile.as_ref().expect("mobile.json should be parsed");
    assert_eq!(mobile.position.width, 324.0);
    assert_eq!(mobile.position.height, 120.0);
    assert_eq!(mobile.position.tab_order, Some(1));
    assert_eq!(
        mobile
            .extra
            .get("customMobileExtra")
            .and_then(|v| v.as_str()),
        Some("preserved")
    );

    // Unedited write_pbir must be byte-identical for mobile.json.
    let written: std::collections::HashMap<String, Vec<u8>> =
        write_pbir(&pbir).into_iter().collect();
    assert_eq!(
        std::str::from_utf8(&written["definition/pages/p1/visuals/v1/mobile.json"]).unwrap(),
        mobile_bytes
    );

    // Clearing visual.mobile omits mobile.json while keeping visual.json.
    pbir.pages[0].visuals[0].mobile = None;
    let after_clear: std::collections::HashMap<String, Vec<u8>> =
        write_pbir(&pbir).into_iter().collect();
    assert!(!after_clear.contains_key("definition/pages/p1/visuals/v1/mobile.json"));
    assert_eq!(
        std::str::from_utf8(&after_clear["definition/pages/p1/visuals/v1/visual.json"]).unwrap(),
        visual_bytes
    );
}
