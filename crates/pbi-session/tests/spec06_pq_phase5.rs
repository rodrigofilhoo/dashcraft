#![allow(clippy::unwrap_used, clippy::expect_used)]

use indexmap::IndexMap;
use pbi_m::EvalOptions;
use pbi_model::{Model, NamedExpression, Partition, PartitionMode, PartitionSource, Table};
use pbi_session::pq::{
    AppendSpec, ConditionalClause, ConditionalColumnSpec, FuzzyMergeOptions, IndexColumnSpec,
    MergeJoinKind, MergeSpec, PivotAggregation, PivotSpec, PqTransform, UnpivotMode, UnpivotSpec,
    apply_pq_transform, compute_query_dependencies, generate_append_m,
    generate_conditional_column_m, generate_index_column_m, generate_merge_m, generate_pivot_m,
    generate_unpivot_m, preview_m_query,
};
use pbi_session::pq_synthesis::{ColumnExample, infer_column_from_examples};
use pbi_session::{RefreshOptions, Session, SessionOptions, TableStatus};

fn sample_sales_m() -> &'static str {
    r#"let
    Source = #table(type table [Id = Int64.Type, Name = text, Amount = number, Region = text], {
        {1, "  alice smith  ", 10.4, "East"},
        {2, "bob jones", 25.6, "West"},
        {3, "carol lee", 15.0, "East"}
    })
in
    Source"#
}

#[test]
fn merge_all_six_join_kinds_and_fuzzy_generate_valid_m() {
    let mut shared = IndexMap::new();
    shared.insert(
        "Left".to_owned(),
        r#"#table({"Id", "Val"}, {{1, "a"}, {2, "b"}})"#.to_owned(),
    );
    shared.insert(
        "Right".to_owned(),
        r#"#table({"Id", "Label"}, {{2, "B"}, {3, "C"}})"#.to_owned(),
    );

    let kinds = [
        (MergeJoinKind::LeftOuter, 2),
        (MergeJoinKind::RightOuter, 2),
        (MergeJoinKind::FullOuter, 3),
        (MergeJoinKind::Inner, 1),
        (MergeJoinKind::LeftAnti, 1),
        (MergeJoinKind::RightAnti, 1),
    ];

    for (join_kind, expected_rows) in kinds {
        let (step, expr) = generate_merge_m(
            None,
            &MergeSpec {
                left_query: "Left".to_owned(),
                right_query: "Right".to_owned(),
                left_keys: vec!["Id".to_owned()],
                right_keys: vec!["Id".to_owned()],
                join_kind,
                new_column_name: Some("Joined".to_owned()),
                fuzzy: None,
                as_new_query: true,
            },
        )
        .unwrap();
        assert_eq!(step, "Source");
        let prev =
            preview_m_query(&expr, &shared, None, 50, false, EvalOptions::default()).unwrap();
        assert_eq!(prev.total_rows_seen, expected_rows, "kind={join_kind:?}");
    }

    // In-place fuzzy merge
    let (step, expr) = generate_merge_m(
        Some(sample_sales_m()),
        &MergeSpec {
            left_query: "Sales".to_owned(),
            right_query: "Right".to_owned(),
            left_keys: vec!["Region".to_owned()],
            right_keys: vec!["Label".to_owned()],
            join_kind: MergeJoinKind::LeftOuter,
            new_column_name: Some("RightRows".to_owned()),
            fuzzy: Some(FuzzyMergeOptions {
                threshold: Some(0.8),
                ignore_case: Some(true),
                ignore_space: Some(true),
                number_of_matches: Some(1),
                similarity_column_name: None,
                culture: None,
                transformation_table: None,
            }),
            as_new_query: false,
        },
    )
    .unwrap();
    assert_eq!(step, "Merged Queries");
    assert!(expr.contains("Table.FuzzyNestedJoin"));
    assert!(expr.contains("Threshold = 0.8"));
}

#[test]
fn append_pivot_unpivot_conditional_and_index_evaluate_cleanly() {
    let mut shared = IndexMap::new();
    shared.insert(
        "Q1".to_owned(),
        r#"#table({"Id", "Cat", "Val"}, {{1, "A", 10}, {2, "B", 20}})"#.to_owned(),
    );
    shared.insert(
        "Q2".to_owned(),
        r#"#table({"Id", "Cat", "Val"}, {{3, "A", 30}})"#.to_owned(),
    );

    let (_, append_m) = generate_append_m(
        None,
        &AppendSpec {
            queries: vec!["Q1".to_owned(), "Q2".to_owned()],
            as_new_query: true,
        },
    )
    .unwrap();
    let prev =
        preview_m_query(&append_m, &shared, None, 50, false, EvalOptions::default()).unwrap();
    assert_eq!(prev.total_rows_seen, 3);

    // Pivot
    let (_, pivot_m) = generate_pivot_m(
        &append_m,
        &PivotSpec {
            names_column: "Cat".to_owned(),
            values_column: "Val".to_owned(),
            aggregation: PivotAggregation::Sum,
            pivot_values: None,
        },
    )
    .unwrap();
    let prev_pivot =
        preview_m_query(&pivot_m, &shared, None, 50, false, EvalOptions::default()).unwrap();
    assert_eq!(prev_pivot.columns.len(), 3); // Id, A, B

    // Unpivot Other
    let (_, unpivot_m) = generate_unpivot_m(
        &pivot_m,
        &UnpivotSpec {
            mode: UnpivotMode::Other,
            columns: vec!["Id".to_owned()],
            attribute_name: Some("Category".to_owned()),
            value_name: Some("Amount".to_owned()),
        },
    )
    .unwrap();
    let prev_unpivot =
        preview_m_query(&unpivot_m, &shared, None, 50, false, EvalOptions::default()).unwrap();
    assert_eq!(prev_unpivot.columns[1].name, "Category");
    assert_eq!(prev_unpivot.columns[2].name, "Amount");

    // Conditional Column
    let (_, cond_m) = generate_conditional_column_m(
        sample_sales_m(),
        &ConditionalColumnSpec {
            new_column_name: "Tier".to_owned(),
            clauses: vec![
                ConditionalClause {
                    column: "Amount".to_owned(),
                    operator: "greaterThanOrEqual".to_owned(),
                    value: "20".to_owned(),
                    value_is_column: false,
                    output: "High".to_owned(),
                    output_is_column: false,
                },
                ConditionalClause {
                    column: "Region".to_owned(),
                    operator: "beginsWith".to_owned(),
                    value: "E".to_owned(),
                    value_is_column: false,
                    output: "EastTier".to_owned(),
                    output_is_column: false,
                },
            ],
            else_value: "Other".to_owned(),
            else_is_column: false,
        },
    )
    .unwrap();
    let prev_cond = preview_m_query(
        &cond_m,
        &IndexMap::new(),
        None,
        50,
        false,
        EvalOptions::default(),
    )
    .unwrap();
    assert_eq!(prev_cond.rows[0][4], serde_json::json!("EastTier"));
    assert_eq!(prev_cond.rows[1][4], serde_json::json!("High"));

    // Index Column
    let (_, idx_m) = generate_index_column_m(
        &cond_m,
        &IndexColumnSpec {
            new_column_name: Some("RowNum".to_owned()),
            start: 1,
            increment: 10,
        },
    )
    .unwrap();
    let prev_idx = preview_m_query(
        &idx_m,
        &IndexMap::new(),
        None,
        50,
        false,
        EvalOptions::default(),
    )
    .unwrap();
    assert_eq!(prev_idx.rows[0][5], serde_json::json!(1.0));
    assert_eq!(prev_idx.rows[1][5], serde_json::json!(11.0));
}

#[test]
fn gallery_transforms_and_step_management_work() {
    let m1 = apply_pq_transform(
        sample_sales_m(),
        &PqTransform::ProperText {
            column: "Name".to_owned(),
        },
    )
    .unwrap();
    let m2 = apply_pq_transform(
        &m1,
        &PqTransform::Round {
            column: "Amount".to_owned(),
            digits: Some(0),
        },
    )
    .unwrap();
    let m3 = apply_pq_transform(
        &m2,
        &PqTransform::RenameStep {
            step_name: "Rounded".to_owned(),
            new_name: "Rounded Amount".to_owned(),
        },
    )
    .unwrap();
    assert!(m3.contains("#\"Rounded Amount\""));
    let prev = preview_m_query(
        &m3,
        &IndexMap::new(),
        None,
        50,
        false,
        EvalOptions::default(),
    )
    .unwrap();
    assert_eq!(prev.rows[0][2], serde_json::json!(10.0));
}

#[test]
fn column_from_examples_infers_text_concat_and_conditionals() {
    let m = r#"#table({"First", "Last", "Email", "Score"}, {
        {"Alice", "Smith", "alice@example.com", 90},
        {"Bob", "Jones", "bob@example.com", 40},
        {"Carol", "Lee", "carol@example.com", 85}
    })"#;

    // 1. Delimiter extraction
    let res = infer_column_from_examples(
        m,
        &IndexMap::new(),
        EvalOptions::default(),
        Some(&["Email".to_owned()]),
        &[ColumnExample {
            row_index: 0,
            expected: "alice".to_owned(),
        }],
    )
    .unwrap();
    assert!(res.inferred_m_expression.contains("Text.BeforeDelimiter"));
    assert_eq!(
        res.preview_values,
        vec![
            Some("alice".to_owned()),
            Some("bob".to_owned()),
            Some("carol".to_owned()),
        ]
    );

    // 2. Pairwise concatenation
    let res_concat = infer_column_from_examples(
        m,
        &IndexMap::new(),
        EvalOptions::default(),
        None,
        &[ColumnExample {
            row_index: 0,
            expected: "Alice Smith".to_owned(),
        }],
    )
    .unwrap();
    assert!(res_concat.inferred_m_expression.contains("Text.Combine"));
    assert_eq!(res_concat.preview_values[1].as_deref(), Some("Bob Jones"));

    // 3. Conditional split
    let res_cond = infer_column_from_examples(
        m,
        &IndexMap::new(),
        EvalOptions::default(),
        Some(&["First".to_owned()]),
        &[
            ColumnExample {
                row_index: 0,
                expected: "VIP".to_owned(),
            },
            ColumnExample {
                row_index: 1,
                expected: "Regular".to_owned(),
            },
        ],
    )
    .unwrap();
    assert!(res_cond.inferred_m_expression.contains("if "));
    assert_eq!(res_cond.preview_values[0].as_deref(), Some("VIP"));
    assert_eq!(res_cond.preview_values[1].as_deref(), Some("Regular"));
}

#[test]
fn compute_query_dependencies_maps_queries_params_and_sources() {
    let mut model = Model::default();
    model.expressions.push(NamedExpression::m(
        "FilePath",
        r#""C:\data\sales.csv" meta [IsParameterQuery=true, Type="Text", IsParameterQueryRequired=true]"#,
    ));
    let mut staging = NamedExpression::m(
        "RawSales",
        r#"let Source = Csv.Document(File.Contents("C:\data\sales.csv")) in Source"#,
    );
    staging.query_group = Some("Staging".to_owned());
    model.expressions.push(staging);

    let mut t = Table::new("Sales");
    t.partitions.push(Partition {
        name: "Sales".to_owned(),
        mode: PartitionMode::Import,
        source: PartitionSource::M {
            expression: "let Source = RawSales in Source".to_owned(),
        },
        query_group: Some("Model".to_owned()),
        ..Partition::default()
    });
    model.tables.push(t);

    let deps = compute_query_dependencies(&model);
    assert!(
        deps.nodes
            .iter()
            .any(|n| n.id == "FilePath" && n.kind == "parameter")
    );
    assert!(
        deps.nodes
            .iter()
            .any(|n| n.id == "RawSales" && n.kind == "expression" && !n.load_enabled)
    );
    assert!(
        deps.nodes
            .iter()
            .any(|n| n.id == "Sales" && n.kind == "table" && n.load_enabled)
    );
    assert!(
        deps.nodes
            .iter()
            .any(|n| n.kind == "dataSource" && n.source_kind.as_deref() == Some("file"))
    );
    assert!(
        deps.edges
            .iter()
            .any(|e| e.from == "RawSales" && e.to == "Sales")
    );
}

#[tokio::test]
async fn exclude_from_model_refresh_and_tolerant_cell_errors() {
    let bim = r##"{
  "compatibilityLevel": 1567,
  "model": {
    "culture": "en-US",
    "tables": [
      {
        "name": "Included",
        "columns": [
          { "name": "Id", "dataType": "int64", "sourceColumn": "Id" },
          { "name": "Qty", "dataType": "int64", "sourceColumn": "Qty" }
        ],
        "partitions": [{
          "name": "Included",
          "mode": "import",
          "source": {
            "type": "m",
            "expression": "#table({\"Id\", \"Qty\"}, {{1, 10}, {2, \"bad_int\"}, {3, 30}})"
          }
        }]
      },
      {
        "name": "Excluded",
        "excludeFromModelRefresh": true,
        "columns": [
          { "name": "Id", "dataType": "int64", "sourceColumn": "Id" }
        ],
        "partitions": [{
          "name": "Excluded",
          "mode": "import",
          "source": {
            "type": "m",
            "expression": "#table({\"Id\"}, {{100}})"
          }
        }]
      }
    ]
  }
}"##;

    let tmp_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/spec06_pq_phase5");
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let bim_path = tmp_dir.join("model.bim");
    std::fs::write(&bim_path, bim).unwrap();

    let session = Session::open(&bim_path, SessionOptions::default()).unwrap();

    // Global refresh skips `Excluded` and tolerantly loads `Included` with 1 cell error.
    let report = session.refresh(RefreshOptions::all()).await.unwrap();
    let inc = report.table("Included").unwrap();
    assert_eq!(inc.status, TableStatus::Ok);
    assert_eq!(inc.rows, 3);
    assert_eq!(inc.error_rows, 1);
    assert!(report.table("Excluded").is_none());

    let errs = session.load_errors(None);
    assert_eq!(errs.tables.len(), 1);
    assert_eq!(errs.tables[0].table, "Included");
    assert_eq!(errs.tables[0].error_row_count, 1);
    assert_eq!(errs.tables[0].sample_errors[0].row_index, 1);
    assert_eq!(errs.tables[0].sample_errors[0].column, "Qty");

    // Explicit refresh of `Excluded` still loads it!
    let report2 = session
        .refresh(RefreshOptions {
            tables: Some(vec!["Excluded".to_owned()]),
            ..RefreshOptions::default()
        })
        .await
        .unwrap();
    let exc = report2.table("Excluded").unwrap();
    assert_eq!(exc.status, TableStatus::Ok);
    assert_eq!(exc.rows, 1);
}
