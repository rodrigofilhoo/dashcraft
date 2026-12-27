use std::collections::HashMap;
use std::io::Write as _;
use std::sync::Arc;

use arrow::datatypes::DataType;
use pbi_m::connectors::excel_legacy::{parse_xls_biff8, parse_xlsb_biff12};
use pbi_m::connectors::pdf::parse_pdf_tables;
use pbi_m::firewall::{FirewallPolicy, GlobalPrivacyLevel, PrivacyLevel, validate_firewall};
use pbi_m::{
    Engine, EvalOptions, FixedClock, Limits, TableStream, Value, library_names, parse_expression,
    table_to_record_batch_tolerant,
};

#[test]
fn decimal_precision_and_rounding_in_runtime() {
    let eng = Engine::default();
    assert_eq!(
        eng.evaluate("Text.From(9007199254740993)").unwrap(),
        Value::text("9007199254740993")
    );
    assert_eq!(
        eng.evaluate("Text.From(Value.Add(0.1, 0.2, Precision.Decimal))")
            .unwrap(),
        Value::text("0.3")
    );
    assert_eq!(
        eng.evaluate("Text.From(Number.Round(Decimal.From(\"1.235\"), 2))")
            .unwrap(),
        Value::text("1.24")
    );
    assert_eq!(
        eng.evaluate("Text.From(Number.Round(Decimal.From(\"1.245\"), 2, RoundingMode.ToEven))")
            .unwrap(),
        Value::text("1.24")
    );
    assert_eq!(
        eng.evaluate(
            "Text.From(Number.Round(Decimal.From(\"1.245\"), 2, RoundingMode.AwayFromZero))"
        )
        .unwrap(),
        Value::text("1.25")
    );
    assert_eq!(
        eng.evaluate("Percentage.From(\"12%\")").unwrap(),
        Value::Number(0.12)
    );
}

#[test]
fn multi_language_cultures_parse_and_format() {
    let eng = Engine::default();
    assert_eq!(
        eng.evaluate("Number.FromText(\"1.234,56\", \"pt-BR\")")
            .unwrap(),
        Value::Number(1234.56)
    );
    assert_eq!(
        eng.evaluate("Date.FromText(\"17/12/2026\", \"pt-BR\") = #date(2026, 12, 17)")
            .unwrap(),
        Value::Logical(true)
    );
    assert_eq!(
        eng.evaluate("Date.FromText(\"17 de dezembro de 2026\", \"pt-BR\") = #date(2026, 12, 17)")
            .unwrap(),
        Value::Logical(true)
    );
    assert_eq!(
        eng.evaluate("Date.MonthName(#date(2026, 12, 1), \"pt-BR\")")
            .unwrap(),
        Value::text("dezembro")
    );
    assert_eq!(
        eng.evaluate(
            r#"Table.TransformColumnTypes(#table({"Price"}, {{"1.234,56"}}), {{"Price", type number}}, "pt-BR"){0}[Price]"#
        )
        .unwrap(),
        Value::Number(1234.56)
    );
    assert!(
        eng.evaluate("Number.FromText(\"1\", \"xx-UNKNOWN\")")
            .is_err()
    );
}

#[test]
fn fuzzy_matching_typos_similarity_and_group() {
    let eng = Engine::default();
    let v = eng
        .evaluate(
            r#"
            let
                L = #table({"Company"}, {{"Microsft Corp"}, {"Acme"}}),
                R = #table({"Name", "Id"}, {{"Microsoft Corp", 10}, {"Other", 20}}),
                J = Table.FuzzyNestedJoin(L, "Company", R, "Name", "Matches", JoinKind.Inner, [Threshold = 0.7, SimilarityColumnName = "Sim"])
            in
                J{0}[Matches]{0}[Id]
            "#,
        )
        .unwrap();
    assert_eq!(v, Value::Number(10.0));

    let g = eng
        .evaluate(
            r#"
            let
                T = #table({"Name"}, {{"Apple Inc"}, {"Apple Inc."}, {"Banana"}}),
                G = Table.FuzzyGroup(T, "Name", {{"Cnt", each Table.RowCount(_), Int64.Type}}, [Threshold = 0.85])
            in
                Table.RowCount(G)
            "#,
        )
        .unwrap();
    assert_eq!(g, Value::Number(2.0));

    let cl = eng
        .evaluate(
            r#"
            let
                T = #table({"Name"}, {{"Apple Inc"}, {"Apple Inc"}, {"Apple Inc."}, {"Banana"}}),
                C = Table.AddFuzzyClusterColumn(T, "Name", "Cluster", [Threshold = 0.85])
            in
                C{2}[Cluster]
            "#,
        )
        .unwrap();
    assert_eq!(cl, Value::text("Apple Inc"));
}

#[test]
fn table_stream_processes_500k_csv_rows_with_first_n() {
    let mut csv_data = String::with_capacity(500_000 * 12);
    csv_data.push_str("id,val\n");
    for i in 0..500_000 {
        csv_data.push_str(&format!("{i},{}\n", i % 10));
    }
    let stream = TableStream::from_csv_bytes(csv_data.as_bytes(), b',', true)
        .unwrap()
        .select_rows(|row| Ok(row[1].as_text() == Some("7")))
        .first_n(100);
    let table = stream.collect_all(Some(1_000), None).unwrap();
    assert_eq!(table.row_count(), 100);
}

#[test]
fn tolerant_arrow_replaces_cell_errors_with_null() {
    let eng = Engine::default();
    let v = eng
        .evaluate(r#"#table({"Num"}, {{"10"}, {"not-a-number"}, {"30"}})"#)
        .unwrap();
    let Value::Table(t) = v else {
        panic!("expected table");
    };
    let res = table_to_record_batch_tolerant(&t, Some(&[("Num".into(), DataType::Int64)])).unwrap();
    assert_eq!(res.error_row_count, 1);
    assert_eq!(res.sample_errors.len(), 1);
    assert_eq!(res.sample_errors[0].row_index, 1);
    assert_eq!(res.sample_errors[0].column, "Num");
    assert_eq!(res.batch.num_rows(), 3);
}

#[test]
fn formula_firewall_enforces_privacy_matrix() {
    let q = parse_expression(
        r#"Table.Combine({Csv.Document(File.Contents("a.csv")), Csv.Document(Web.Contents("https://example.com"))})"#,
    )
    .unwrap();
    let deps = HashMap::new();

    // Missing privacy level when FirewallEnabled -> FirewallRuleRequired
    let policy_req = FirewallPolicy {
        global_mode: GlobalPrivacyLevel::FirewallEnabled,
        levels: HashMap::new(),
    };
    let err = validate_firewall(&q, "Combined", &deps, &policy_req).unwrap_err();
    assert!(err.to_string().contains("FirewallRuleRequired"));

    // Private + Public -> blocked
    let mut levels = HashMap::new();
    levels.insert("file.contents:a.csv".into(), PrivacyLevel::Private);
    levels.insert(
        "web.contents:https://example.com".into(),
        PrivacyLevel::Public,
    );
    let policy_priv = FirewallPolicy {
        global_mode: GlobalPrivacyLevel::FirewallEnabled,
        levels: levels.clone(),
    };
    let err = validate_firewall(&q, "Combined", &deps, &policy_priv).unwrap_err();
    assert!(err.to_string().contains("FirewallFlow_CantCreateGroup"));

    // FirewallDisabled -> allowed
    let policy_off = FirewallPolicy {
        global_mode: GlobalPrivacyLevel::FirewallDisabled,
        levels,
    };
    assert!(validate_firewall(&q, "Combined", &deps, &policy_off).is_ok());
}

#[test]
fn stdlib_coverage_and_new_functions() {
    let names = library_names();
    assert!(
        names.len() >= 680,
        "expected expanded stdlib, got {}",
        names.len()
    );

    let mut opts = EvalOptions {
        limits: Limits::default(),
        ..EvalOptions::default()
    };
    let fixed_dt = chrono::NaiveDate::from_ymd_opt(2026, 12, 17)
        .unwrap()
        .and_hms_opt(14, 0, 0)
        .unwrap()
        .and_utc();
    opts.clock = Arc::new(FixedClock::utc(fixed_dt));
    let eng = Engine::new(opts);

    assert_eq!(
        eng.evaluate("Date.IsInCurrentDay(#date(2026, 12, 17))")
            .unwrap(),
        Value::Logical(true)
    );
    assert_eq!(
        eng.evaluate("Number.Factorial(5)").unwrap(),
        Value::Number(120.0)
    );
    assert_eq!(
        eng.evaluate("Text.RemoveRange(\"abcdef\", 2, 2)").unwrap(),
        Value::text("abef")
    );
    assert_eq!(
        eng.evaluate("Uri.Parts(\"https://example.com:8443/v1/items?a=1\") [Host]")
            .unwrap(),
        Value::text("example.com")
    );
    assert_eq!(
        eng.evaluate(
            "Table.RowCount(Table.Profile(#table({\"A\", \"B\"}, {{1, \"x\"}, {3, null}})))"
        )
        .unwrap(),
        Value::Number(2.0)
    );
    assert_eq!(
        eng.evaluate("Function.InvokeAfter(() => 42, #duration(0, 0, 0, 1))")
            .unwrap(),
        Value::Number(42.0)
    );
    assert_eq!(
        eng.evaluate("Value.Alternates({10, 20})").unwrap(),
        Value::Number(10.0)
    );
    assert_eq!(
        eng.evaluate("Binary.InferContentType(Text.ToBinary(\"%PDF-1.4\"))[Content.Type]")
            .unwrap(),
        Value::text("application/pdf")
    );
    assert_eq!(
        eng.evaluate("BufferMode.Eager").unwrap(),
        Value::Number(1.0)
    );
}

#[test]
fn excel_legacy_xls_xlsb_and_pdf_tables_parse_synthetically() {
    // 1. Minimal synthetic PDF with one stream and a 2x2 table
    let pdf = b"%PDF-1.4\n1 0 obj\n<< /Length 92 >>\nstream\nBT\n1 0 0 1 10 100 Tm (ColA) Tj\n1 0 0 1 100 100 Tm (ColB) Tj\n1 0 0 1 10 80 Tm (1) Tj\n1 0 0 1 100 80 Tm (2) Tj\nET\nendstream\nendobj\n%%EOF";
    let pdf_nav = parse_pdf_tables(pdf, 1000).unwrap();
    assert_eq!(pdf_nav.row_count(), 2); // Page001 + Table001

    // 2. Minimal synthetic .xlsb (ZIP + xl/workbook.bin + xl/worksheets/sheet1.bin)
    let mut wb_bin = Vec::new();
    // BrtBundleSh (0x009C -> varint 0x9C, 0x01)
    let mut rec = Vec::new();
    rec.extend_from_slice(&0u32.to_le_bytes()); // hsState = visible
    rec.extend_from_slice(&1u32.to_le_bytes()); // iTabID
    rec.extend_from_slice(&1u32.to_le_bytes()); // strRelID len = 1
    rec.extend_from_slice(&[b'r', 0]);
    rec.extend_from_slice(&5u32.to_le_bytes()); // name len = 5 ("Sheet")
    for ch in "Sheet".encode_utf16() {
        rec.extend_from_slice(&ch.to_le_bytes());
    }
    wb_bin.extend_from_slice(&[0x9C, 0x01]);
    wb_bin.push(rec.len() as u8);
    wb_bin.extend_from_slice(&rec);

    let mut sh_bin = Vec::new();
    // BrtRowHdr (0x0000), row 0
    sh_bin.extend_from_slice(&[0x00, 0x04]);
    sh_bin.extend_from_slice(&0i32.to_le_bytes());
    // BrtCellReal (0x0005), col 0, val = 42.0
    sh_bin.extend_from_slice(&[0x05, 16]);
    sh_bin.extend_from_slice(&0u32.to_le_bytes()); // col
    sh_bin.extend_from_slice(&0u32.to_le_bytes()); // style
    sh_bin.extend_from_slice(&42.0f64.to_le_bytes());

    let buf = std::io::Cursor::new(Vec::new());
    let mut zw = zip::ZipWriter::new(buf);
    let opts = zip::write::SimpleFileOptions::default();
    zw.start_file("xl/workbook.bin", opts).unwrap();
    zw.write_all(&wb_bin).unwrap();
    zw.start_file("xl/worksheets/sheet1.bin", opts).unwrap();
    zw.write_all(&sh_bin).unwrap();
    let xlsb_bytes = zw.finish().unwrap().into_inner();

    let nav = parse_xlsb_biff12(&xlsb_bytes, false, 1000).unwrap();
    assert_eq!(nav.len(), 1);
    assert_eq!(nav[0].name, "Sheet");
    assert_eq!(nav[0].table.row_count(), 1);

    // 3. Corrupt/empty .xls rejects cleanly without panic
    assert!(parse_xls_biff8(b"not-cfb", false, 100).is_err());
}
