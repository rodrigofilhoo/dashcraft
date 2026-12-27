//! Phase 3 tests: DataMashup (MS-QDEFF), MIP/OLE2 detection, OPC package
//! validations, canonical PBIT export, and legacy Layout query-cache clearing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Write};

use pbi_core::container::{Container, Limits, ZipContainer};
use pbi_core::detect::detect_bytes;
use pbi_core::reader::{OpenOptions, open_bytes, parse_data_mashup, part_kind};
use pbi_core::{CoreError, edited_document, pbit_bytes_with_description};
use pbi_model::{Document, Projection};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn utf16le(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn make_zip_with(entries: &[(&str, &[u8])], method: CompressionMethod) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(method);
    for (name, data) in entries {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    make_zip_with(entries, CompressionMethod::Deflated)
}

fn make_zip_stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    make_zip_with(entries, CompressionMethod::Stored)
}

fn make_data_mashup(inner_zip: &[u8], permissions: &[u8], metadata: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u32.to_le_bytes()); // version 0
    out.extend_from_slice(&(inner_zip.len() as u32).to_le_bytes());
    out.extend_from_slice(inner_zip);
    out.extend_from_slice(&(permissions.len() as u32).to_le_bytes());
    out.extend_from_slice(permissions);
    out.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
    out.extend_from_slice(metadata);
    out
}

fn minimal_tmsl(with_sales_partition: bool) -> Vec<u8> {
    let partitions = if with_sales_partition {
        r#","partitions":[{"name":"Sales","mode":"import","source":{"type":"m","expression":"let Source = 1 in Source"}}]"#
    } else {
        ""
    };
    let json = format!(
        r#"{{"name":"SemanticModel","compatibilityLevel":1550,"model":{{"tables":[{{"name":"Sales","columns":[{{"name":"Amount","dataType":"double"}}]{partitions}}}]}}}}"#
    );
    utf16le(&json)
}

fn minimal_legacy_layout() -> Vec<u8> {
    let vc_config = serde_json::json!({
        "name": "vis1",
        "layouts": [{"id": 0, "position": {"x": 10, "y": 20, "z": 0, "width": 300, "height": 200}}],
        "singleVisual": {
            "visualType": "card",
            "projections": {"Values": [{"queryRef": "Sales.Amount"}]},
            "objects": {}
        }
    });
    let layout = serde_json::json!({
        "id": 0,
        "sections": [{
            "name": "ReportSection1",
            "displayName": "Page 1",
            "width": 1280,
            "height": 720,
            "ordinal": 0,
            "visualContainers": [{
                "x": 10,
                "y": 20,
                "z": 0,
                "width": 300,
                "height": 200,
                "config": vc_config.to_string(),
                "query": "{\"Commands\":[]}",
                "dataTransforms": "{\"projectionOrdering\":{\"Values\":[0]}}"
            }]
        }]
    });
    utf16le(&layout.to_string())
}

#[test]
fn data_mashup_decodes_section_and_merges_shared_expressions() {
    let m_src = "section Section1;\r\nshared Sales = let x = 1 in x;\r\nshared #\"Tax Rate\" = 0.15 meta [IsParameterQuery=true];\r\n";
    let inner = make_zip(&[
        ("Formulas/Section1.m", m_src.as_bytes()),
        ("Config/Package.xml", b"<Package/>"),
    ]);
    let mashup = make_data_mashup(&inner, b"<Permissions/>", b"<Metadata>abc</Metadata>");

    let parsed = parse_data_mashup(&mashup, &Limits::default()).unwrap();
    assert_eq!(parsed.m_sources.len(), 1);
    assert_eq!(parsed.m_sources[0].path, "Formulas/Section1.m");
    assert_eq!(parsed.permissions_bytes, Some(14));
    assert_eq!(parsed.metadata_bytes, Some(24));

    // In a PBIT where `Sales` already has an M partition, only `Tax Rate` is added as a shared expression.
    let pbit = make_zip(&[
        ("Version", &utf16le("1.36")),
        ("DataModelSchema", &minimal_tmsl(true)),
        ("DataMashup", &mashup),
        ("Report/Layout", &minimal_legacy_layout()),
    ]);
    let opened = open_bytes("sample.pbit", pbit, &OpenOptions::default()).unwrap();
    let model = opened.document.model.as_ref().unwrap();
    let names: Vec<&str> = model.expressions.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["Tax Rate"]);
    assert!(
        opened
            .document
            .diagnostics
            .iter()
            .any(|d| d.message.contains("DataMashup decoded"))
    );
}

#[test]
fn data_mashup_rejects_bad_version_truncated_and_zip_slip() {
    // Truncated header
    assert!(parse_data_mashup(&[0, 0], &Limits::default()).is_err());

    // Unsupported version
    let mut bad_ver = 1u32.to_le_bytes().to_vec();
    bad_ver.extend_from_slice(&0u32.to_le_bytes());
    assert!(parse_data_mashup(&bad_ver, &Limits::default()).is_err());

    // Truncated package payload
    let mut trunc = 0u32.to_le_bytes().to_vec();
    trunc.extend_from_slice(&100u32.to_le_bytes());
    trunc.extend_from_slice(&[1, 2, 3]);
    assert!(parse_data_mashup(&trunc, &Limits::default()).is_err());

    // Corrupt inner ZIP
    let corrupt = make_data_mashup(b"not-a-zip", b"", b"");
    assert!(parse_data_mashup(&corrupt, &Limits::default()).is_err());
}

#[test]
fn ole2_cfb_signature_returns_protected_error() {
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.extend_from_slice(&[0u8; 64]);

    let det = detect_bytes(Some("confidential.pbix"), &bytes);
    assert!(
        det.signals
            .iter()
            .any(|s| s.contains("OLE2/CFB") || s.contains("MIP"))
    );

    let err = open_bytes("confidential.pbix", bytes.clone(), &OpenOptions::default()).unwrap_err();
    assert!(matches!(err, CoreError::Protected { .. }), "got {err:?}");

    let err_pbit = open_bytes("confidential.pbit", bytes, &OpenOptions::default()).unwrap_err();
    assert!(
        matches!(err_pbit, CoreError::Protected { .. }),
        "got {err_pbit:?}"
    );
}

#[test]
fn package_validation_checks_version_corruption_exclusions_and_custom_xml() {
    // Valid version 0.1
    let pbit_01 = make_zip(&[
        ("Version", &utf16le("0.1")),
        ("DataModelSchema", &minimal_tmsl(false)),
    ]);
    let d01 = open_bytes("v01.pbit", pbit_01, &OpenOptions::default()).unwrap();
    assert!(
        !d01.document
            .diagnostics
            .iter()
            .any(|d| d.message.contains("package version") || d.message.contains("not a valid")),
        "{:?}",
        d01.document.diagnostics
    );

    // Version > 1.36, KnownCorruption, mutual exclusions, and custom.xml > 2 MB
    let big_custom = vec![b'a'; 2_097_153];
    let bad_pbix = make_zip_stored(&[
        ("Version", &utf16le("1.99")),
        ("DataModel.txt", b"corrupted by av"),
        ("DataModel", b"not-abf"),
        ("DataModelSchema", &minimal_tmsl(false)),
        ("Report/Layout", &minimal_legacy_layout()),
        ("Report/definition/report.json", b"{}"),
        ("docProps/custom.xml", &big_custom),
    ]);
    let opened = open_bytes(
        "bad.pbix",
        bad_pbix,
        &OpenOptions {
            load_pbix_schema: false,
            ..OpenOptions::default()
        },
    )
    .unwrap();
    let msgs: Vec<&str> = opened
        .document
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        msgs.iter().any(|m| m.contains("newer than 1.36")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("KnownCorruption")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("both DataModel and DataModelSchema")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("both Report/Layout and Report/definition/")),
        "{msgs:?}"
    );
    assert!(msgs.iter().any(|m| m.contains("2 MB")), "{msgs:?}");
}

#[test]
fn part_kind_recognizes_all_22_opc_parts() {
    let expected = [
        ("Version", "version"),
        ("DataMashup", "dataMashup"),
        ("DataModelSchema", "dataModelSchema"),
        ("DataModel", "dataModel"),
        ("DiagramLayout", "diagramLayout"),
        ("DiagramState", "diagramState"),
        ("UnappliedChanges", "unappliedChanges"),
        ("Report/Layout", "layout"),
        ("Report/LinguisticSchema", "linguisticSchema"),
        ("Metadata", "metadata"),
        ("Settings", "settings"),
        ("SecurityBindings", "securityBindings"),
        ("Connections", "connections"),
        ("Report/CustomVisuals/myVis/package.json", "customVisuals"),
        (
            "Report/StaticResources/SharedResources/BaseThemes/CY26SU08.json",
            "theme",
        ),
        ("docProps/custom.xml", "customProperties"),
        ("Report/MobileState", "mobileState"),
        ("DAXQueries/Query1.dax", "daxQueries"),
        ("TMDLScripts/Script1.tmdl", "tmdlScripts"),
        ("Report/definition/report.json", "reportDefinition"),
        ("Copilot/config.json", "copilot"),
        ("VerifiedAnswers/answers.json", "verifiedAnswers"),
    ];
    for (path, kind) in expected {
        assert_eq!(part_kind(path), kind, "path={path}");
    }
}

#[test]
fn pbit_export_canonical_order_content_types_and_description() {
    let orig_ct = r#"<?xml version="1.0" encoding="utf-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="json" ContentType="" /><Default Extension="png" ContentType="image/png" /><Override PartName="/Version" ContentType="" /></Types>"#;
    let pbit = make_zip(&[
        ("Version", &utf16le("1.36")),
        ("[Content_Types].xml", orig_ct.as_bytes()),
        ("DataModelSchema", &minimal_tmsl(false)),
        ("DiagramLayout", &utf16le("{}")),
        ("Report/Layout", &minimal_legacy_layout()),
        ("Settings", &utf16le(r#"{"Version":4,"ReportSettings":{}}"#)),
        (
            "Metadata",
            &utf16le(r#"{"Version":5,"AutoCreatedRelationships":[]}"#),
        ),
    ]);
    let opened = open_bytes("in.pbit", pbit, &OpenOptions::default()).unwrap();
    let out_bytes = pbit_bytes_with_description(&opened, Some("Monthly sales template")).unwrap();

    let archive = zip::ZipArchive::new(Cursor::new(&out_bytes)).unwrap();
    let names: Vec<String> = (0..archive.len())
        .map(|i| archive.name_for_index(i).unwrap().unwrap().into_owned())
        .collect();
    assert_eq!(
        names,
        vec![
            "Version",
            "[Content_Types].xml",
            "DataModelSchema",
            "DiagramLayout",
            "Report/Layout",
            "Settings",
            "Metadata",
        ]
    );

    let zip = ZipContainer::from_bytes_labeled(out_bytes, "out.pbit", Limits::default()).unwrap();

    let ct_xml = String::from_utf8_lossy(&zip.read("[Content_Types].xml").unwrap()).into_owned();
    assert!(
        ct_xml.contains(r#"Extension="png" ContentType="image/png""#),
        "{ct_xml}"
    );
    assert!(
        ct_xml.contains(r#"PartName="/Settings" ContentType="application/json""#),
        "{ct_xml}"
    );
    assert!(
        ct_xml.contains(r#"PartName="/Metadata" ContentType="application/json""#),
        "{ct_xml}"
    );

    let meta_raw = zip.read("Metadata").unwrap();
    let meta_text = pbi_core::container::decode_text(&meta_raw).text;
    let meta_json: Value = serde_json::from_str(&meta_text).unwrap();
    assert_eq!(
        meta_json.get("FileDescription").and_then(Value::as_str),
        Some("Monthly sales template")
    );
}

#[test]
fn legacy_layout_clears_query_and_data_transforms_on_type_or_projection_change() {
    let pbit = make_zip(&[
        ("Version", &utf16le("1.36")),
        ("DataModelSchema", &minimal_tmsl(false)),
        ("Report/Layout", &minimal_legacy_layout()),
    ]);
    let opened = open_bytes("legacy.pbit", pbit, &OpenOptions::default()).unwrap();
    let mut doc: Document = opened.document.clone();
    let visual = &mut doc.reports[0].pages[0].visuals[0];
    visual.visual_type = "kpi".to_owned();
    visual.projections.push(Projection {
        role: "Goal".to_owned(),
        query_ref: "Sales.Amount".to_owned(),
        ..Projection::default()
    });

    let edited = edited_document(&opened, &doc).unwrap();
    let out_bytes = pbit_bytes_with_description(&edited, None).unwrap();
    let zip =
        ZipContainer::from_bytes_labeled(out_bytes, "edited.pbit", Limits::default()).unwrap();
    let layout_raw = zip.read("Report/Layout").unwrap();
    let layout_text = pbi_core::container::decode_text(&layout_raw).text;
    let layout_json: Value = serde_json::from_str(&layout_text).unwrap();
    let vc = &layout_json["sections"][0]["visualContainers"][0];
    assert!(vc.get("query").is_none(), "expected query cleared: {vc}");
    assert!(
        vc.get("dataTransforms").is_none(),
        "expected dataTransforms cleared: {vc}"
    );
    let cfg: Value = serde_json::from_str(vc["config"].as_str().unwrap()).unwrap();
    assert_eq!(cfg["singleVisual"]["visualType"], "kpi");
    assert!(cfg["singleVisual"]["projections"]["Goal"].is_array());
}
