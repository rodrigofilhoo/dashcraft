use std::io::Write as _;

use pbi_core::container::Limits;
use pbi_core::reader::mashup_mechanics::{
    Container, MetadataBlob, ParseError, excel_root_accepted, parse, parse_metadata, serialize,
    serialize_metadata,
};
use pbi_core::reader::{
    MetadataValue, OpenOptions, open_bytes, parse_data_mashup, serialize_data_mashup,
};

#[test]
fn datamashup_round_trip_with_opaque_binding_and_trailing() {
    let meta = serialize_metadata(&MetadataBlob {
        xml: "<LocalPackageMetadataFile><Items/></LocalPackageMetadataFile>".into(),
        content: vec![],
    });
    let c = Container {
        version: 0,
        package_parts: b"PK\x03\x04synthetic".to_vec(),
        permissions: b"<PermissionList/>".to_vec(),
        metadata: meta,
        permission_bindings: vec![1, 2, 3, 4, 5],
        trailing: vec![9, 9],
    };
    let bytes = serialize(&c, true);
    assert_eq!(parse(&bytes), Ok(c.clone()));
    assert!(parse_metadata(&c.metadata).is_ok());

    let no_trailing = serialize(&c, false);
    let parsed_no_trailing = parse(&no_trailing).unwrap();
    assert!(parsed_no_trailing.trailing.is_empty());
    assert_eq!(parsed_no_trailing.permission_bindings, vec![1, 2, 3, 4, 5]);
}

#[test]
fn datamashup_rejects_bad_lengths_and_versions() {
    let meta = serialize_metadata(&MetadataBlob {
        xml: "<LocalPackageMetadataFile><Items/></LocalPackageMetadataFile>".into(),
        content: vec![],
    });
    let c = Container {
        version: 0,
        package_parts: b"PK\x03\x04synthetic".to_vec(),
        permissions: b"<PermissionList/>".to_vec(),
        metadata: meta,
        permission_bindings: vec![1, 2, 3, 4, 5],
        trailing: vec![9, 9],
    };
    let bytes = serialize(&c, true);

    let mut bad_hostile = bytes.clone();
    bad_hostile[4..8].copy_from_slice(&0x7fff_ffffi32.to_le_bytes());
    assert!(matches!(
        parse(&bad_hostile),
        Err(ParseError::LengthExceedsData("PackageParts", ..))
    ));

    let mut bad_neg = bytes.clone();
    bad_neg[4..8].copy_from_slice(&(-1i32).to_le_bytes());
    assert_eq!(
        parse(&bad_neg),
        Err(ParseError::NegativeLength("PackageParts"))
    );

    assert!(matches!(
        parse(&bytes[..10]),
        Err(ParseError::LengthExceedsData("PackageParts", _, 2))
    ));
    assert!(matches!(parse(&bytes[..6]), Err(ParseError::Truncated(..))));
    assert_eq!(parse(&[1, 0, 0, 0]), Err(ParseError::BadVersion(1)));
}

#[test]
fn excel_root_accepted_namespaces() {
    assert!(excel_root_accepted(
        "http://schemas.microsoft.com/DataMashup",
        "DataMashup"
    ));
    assert!(excel_root_accepted(
        "http://schemas.microsoft.com/DataMashup/Temp",
        "DataMashup"
    ));
    assert!(excel_root_accepted(
        "http://schemas.microsoft.com/DataExplorer",
        "DataExplorer"
    ));
    assert!(excel_root_accepted(
        "http://schemas.microsoft.com/DataExplorer/Temp",
        "DataExplorer"
    ));
    assert!(!excel_root_accepted(
        "http://schemas.microsoft.com/DataMashup",
        "DataExplorer"
    ));
    assert!(!excel_root_accepted("http://example.com", "DataMashup"));
}

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let buf = std::io::Cursor::new(Vec::new());
    let mut w = zip::ZipWriter::new(buf);
    let opts = zip::write::SimpleFileOptions::default();
    for (path, data) in entries {
        if let Err(e) = w.start_file(*path, opts) {
            panic!("zip start_file({path}): {e}");
        }
        if let Err(e) = w.write_all(data) {
            panic!("zip write_all({path}): {e}");
        }
    }
    match w.finish() {
        Ok(cursor) => cursor.into_inner(),
        Err(e) => panic!("zip finish: {e}"),
    }
}

fn b64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[test]
fn parse_data_mashup_decodes_package_xml_permissions_and_metadata() {
    let pkg_xml = br#"<?xml version="1.0" encoding="utf-8"?>
<Package>
  <Version>2.157.1354.0</Version>
  <MinVersion>2.100.0.0</MinVersion>
  <Culture>pt-BR</Culture>
  <Formulas><Formula>Formulas/Section1.m</Formula></Formulas>
</Package>"#;
    let m_src = b"section Section1;\r\nshared Sales = 1;\r\nshared StagingQuery = 2;\r\n";
    let inner_zip = make_zip(&[
        ("Config/Package.xml", pkg_xml),
        ("Formulas/Section1.m", m_src),
    ]);

    let perms_xml = br#"<PermissionList>
  <CanEvaluateFutureRoots>true</CanEvaluateFutureRoots>
  <Firewall><Enabled>true</Enabled></Firewall>
  <PerLocation>
    <Location>
      <ResourceKind>File</ResourceKind>
      <ResourcePath>C:\data\sales.csv</ResourcePath>
      <Privacy>Private</Privacy>
    </Location>
  </PerLocation>
</PermissionList>"#;

    let groups_json = r#"[{"ID":"g1","Name":"Sources","Description":"Raw"},{"ID":"g2","Name":"Sales","ParentID":"g1"}]"#;
    let meta_xml = format!(
        r#"<LocalPackageMetadataFile><Items>
  <Item>
    <ItemLocation><ItemType>AllFormulas</ItemType><ItemPath>Section1</ItemPath></ItemLocation>
    <StableEntries><Entry Type="QueryGroups" Value="s{groups}" /></StableEntries>
  </Item>
  <Item>
    <ItemLocation><ItemType>Formula</ItemType><ItemPath>Section1/Sales</ItemPath></ItemLocation>
    <StableEntries>
      <Entry Type="FillEnabled" Value="l1" />
      <Entry Type="QueryGroupID" Value="sg2" />
      <Entry Type="IsHidden" Value="l0" />
      <Entry Type="NavigationStepName" Value="sSource" />
      <Entry Type="LastUpdated" Value="d2026-12-17T10:00:00Z" />
      <Entry Type="Score" Value="f0.95" />
      <Entry Type="ContentId" Value="cabc-123" />
    </StableEntries>
  </Item>
  <Item>
    <ItemLocation><ItemType>Formula</ItemType><ItemPath>Section1/StagingQuery</ItemPath></ItemLocation>
    <StableEntries>
      <Entry Type="FillEnabled" Value="l0" />
      <Entry Type="LoadToReportDisabled" Value="l1" />
      <Entry Type="QueryGroupID" Value="sg1" />
      <Entry Type="IsFunctionQuery" Value="l1" />
    </StableEntries>
  </Item>
</Items></LocalPackageMetadataFile>"#,
        groups = groups_json.replace('"', "&quot;")
    );
    let meta_blob = serialize_metadata(&MetadataBlob {
        xml: meta_xml,
        content: vec![10, 20],
    });

    let container = Container {
        version: 0,
        package_parts: inner_zip,
        permissions: perms_xml.to_vec(),
        metadata: meta_blob,
        permission_bindings: vec![0xDE, 0xAD, 0xBE, 0xEF],
        trailing: vec![7, 8],
    };
    let raw = serialize(&container, true);
    let parsed = parse_data_mashup(&raw, &Limits::default()).unwrap();

    let pkg = parsed.package_xml.as_ref().unwrap();
    assert_eq!(pkg.version.as_deref(), Some("2.157.1354.0"));
    assert_eq!(pkg.min_version.as_deref(), Some("2.100.0.0"));
    assert_eq!(pkg.culture.as_deref(), Some("pt-BR"));
    assert_eq!(pkg.formula_paths, vec!["Formulas/Section1.m"]);

    let perms = parsed.permissions.as_ref().unwrap();
    assert_eq!(perms.firewall_enabled, Some(true));
    assert_eq!(perms.can_evaluate_future_roots, Some(true));
    assert_eq!(perms.entries.len(), 1);
    assert_eq!(perms.entries[0].resource_kind.as_deref(), Some("File"));
    assert_eq!(perms.entries[0].privacy_level.as_deref(), Some("Private"));

    let meta = parsed.metadata.as_ref().unwrap();
    assert_eq!(meta.content_bytes, 2);
    assert_eq!(meta.query_groups().len(), 2);
    let sales_item = meta.formula_item("Sales").unwrap();
    assert_eq!(sales_item.bool_entry("FillEnabled"), Some(true));
    assert_eq!(sales_item.bool_entry("IsHidden"), Some(false));
    assert_eq!(sales_item.str_entry("NavigationStepName"), Some("Source"));
    assert_eq!(
        sales_item.entry("LastUpdated"),
        Some(&MetadataValue::DateTime("2026-12-17T10:00:00Z".into()))
    );
    assert_eq!(
        sales_item.entry("Score"),
        Some(&MetadataValue::Double("0.95".into()))
    );
    assert_eq!(
        sales_item.entry("ContentId"),
        Some(&MetadataValue::ContentId("abc-123".into()))
    );

    let staging = meta.formula_item("StagingQuery").unwrap();
    assert_eq!(staging.bool_entry("LoadToReportDisabled"), Some(true));
    assert_eq!(staging.bool_entry("IsFunctionQuery"), Some(true));

    // Lossless round-trip preserving opaque permission_bindings & trailing.
    let raw_container = parsed.raw_container.as_ref().unwrap();
    assert_eq!(serialize_data_mashup(raw_container, true), raw);
}

#[test]
fn excel_custom_xml_datamashup_populates_model_queries_and_groups() {
    let m_src = b"section Section1;\r\nshared Products = #table({\"Id\"}, {{1}});\r\n";
    let inner_zip = make_zip(&[("Formulas/Section1.m", m_src)]);
    let groups_json = r#"[{"ID":"g1","Name":"Catalog"}]"#;
    let meta_xml = format!(
        r#"<LocalPackageMetadataFile><Items>
  <Item>
    <ItemLocation><ItemType>AllFormulas</ItemType><ItemPath>Section1</ItemPath></ItemLocation>
    <StableEntries><Entry Type="QueryGroups" Value="s{groups}" /></StableEntries>
  </Item>
  <Item>
    <ItemLocation><ItemType>Formula</ItemType><ItemPath>Section1/Products</ItemPath></ItemLocation>
    <StableEntries><Entry Type="QueryGroupID" Value="sg1" /></StableEntries>
  </Item>
</Items></LocalPackageMetadataFile>"#,
        groups = groups_json.replace('"', "&quot;")
    );
    let meta_blob = serialize_metadata(&MetadataBlob {
        xml: meta_xml,
        content: vec![],
    });
    let mashup_bytes = serialize(
        &Container {
            version: 0,
            package_parts: inner_zip,
            permissions: b"<PermissionList/>".to_vec(),
            metadata: meta_blob,
            permission_bindings: vec![],
            trailing: vec![],
        },
        false,
    );
    let custom_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><DataMashup xmlns="http://schemas.microsoft.com/DataMashup">{}</DataMashup>"#,
        b64_encode(&mashup_bytes)
    );
    let xlsx = make_zip(&[
        ("[Content_Types].xml", b"<Types/>"),
        ("xl/workbook.xml", b"<workbook/>"),
        ("customXml/item1.xml", custom_xml.as_bytes()),
    ]);

    let opened = open_bytes("workbook.xlsx", xlsx, &OpenOptions::default()).unwrap();
    let model = opened.document.model.as_ref().unwrap();
    assert_eq!(model.query_groups.len(), 1);
    assert_eq!(model.query_groups[0].folder, "Catalog");
    assert_eq!(model.expressions.len(), 1);
    assert_eq!(model.expressions[0].name, "Products");
    assert_eq!(model.expressions[0].query_group.as_deref(), Some("Catalog"));
}
