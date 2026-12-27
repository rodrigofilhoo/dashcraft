#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Integration tests for Spec 02 Onda 3 (`pbi-session`):
//! - Advanced filters (`And`/`Or`/`Not`, `Comparison`, `Contains`, `StartsWith`,
//!   `Between`, `IsBlank`, `IsEmptyString`, cross-column `Or`)
//! - Tuple filters (exact tuple correlation across columns / related tables)
//! - Relative date & time filters (`Now`, `DateAdd`, `DateSpan`, `ScopedEval`)
//! - Top N / Bottom N filters evaluated via `SUMMARIZECOLUMNS`
//! - Paginated `Session::column_distinct_values` with counts, search,
//!   context filters, and `sortByColumn`.

use std::sync::Arc;

use chrono::TimeZone;
use pbi_model::{ComparisonKind, Condition, FieldExpr, Filter, FilterKind, Literal};
use pbi_session::{
    CancellationToken, ColumnFilterSpec, FilterSpec, FixedClock, RefreshOptions, RelativeAnchor,
    RelativeDateSpec, RelativePeriod, Session, SessionOptions, TableStatus, filters_from,
};
use serde_json::json;

fn test_bim() -> String {
    r##"{
  "compatibilityLevel": 1567,
  "model": {
    "culture": "en-US",
    "tables": [
      {
        "name": "Products",
        "columns": [
          { "name": "Product", "dataType": "string", "sourceColumn": "Product", "sortByColumn": "SortOrder" },
          { "name": "Category", "dataType": "string", "sourceColumn": "Category" },
          { "name": "SortOrder", "dataType": "int64", "sourceColumn": "SortOrder" }
        ],
        "partitions": [{
          "name": "Products",
          "mode": "import",
          "source": {
            "type": "m",
            "expression": "#table(type table [Product = text, Category = text, SortOrder = Int64.Type], {{\"Zebra Coat\", \"Apparel\", 1}, {\"Alpha Boot\", \"Footwear\", 2}, {\"Beta Hat\", \"Apparel\", 3}, {\"\", \"Misc\", 4}, {null, \"Misc\", 5}})"
          }
        }]
      },
      {
        "name": "Sales",
        "columns": [
          { "name": "Product", "dataType": "string", "sourceColumn": "Product" },
          { "name": "Region", "dataType": "string", "sourceColumn": "Region" },
          { "name": "OrderDate", "dataType": "dateTime", "sourceColumn": "OrderDate" },
          { "name": "Amount", "dataType": "int64", "sourceColumn": "Amount" }
        ],
        "partitions": [{
          "name": "Sales",
          "mode": "import",
          "source": {
            "type": "m",
            "expression": "#table(type table [Product = text, Region = text, OrderDate = datetime, Amount = Int64.Type], {{\"Zebra Coat\", \"West\", #datetime(2026, 12, 6, 10, 0, 0), 100}, {\"Zebra Coat\", \"East\", #datetime(2026, 12, 5, 12, 0, 0), 50}, {\"Alpha Boot\", \"East\", #datetime(2026, 12, 4, 9, 0, 0), 200}, {\"Beta Hat\", \"West\", #datetime(2026, 11, 20, 8, 0, 0), 30}, {\"\", \"North\", #datetime(2026, 12, 6, 11, 30, 0), 15}, {null, \"South\", #datetime(2026, 12, 1, 14, 0, 0), 5}})"
          }
        }],
        "measures": [
          { "name": "Total", "expression": "SUM(Sales[Amount])" },
          { "name": "Rows", "expression": "COUNTROWS(Sales)" }
        ]
      }
    ],
    "relationships": [
      {
        "name": "Sales_Products",
        "fromTable": "Sales",
        "fromColumn": "Product",
        "toTable": "Products",
        "toColumn": "Product"
      }
    ]
  }
}"##
    .to_owned()
}

async fn open_session() -> Session {
    let opened = pbi_core::open_bytes(
        "model.bim",
        test_bim().into_bytes(),
        &pbi_core::OpenOptions::default(),
    )
    .unwrap();
    let options = SessionOptions {
        clock: Some(Arc::new(FixedClock::utc(
            chrono::Utc
                .with_ymd_and_hms(2026, 12, 6, 12, 0, 0)
                .single()
                .unwrap(),
        ))),
        ..SessionOptions::default()
    };
    let session = Session::from_opened(opened, options).unwrap();
    let report = session.refresh(RefreshOptions::all()).await.unwrap();
    for t in &report.tables {
        assert_eq!(t.status, TableStatus::Ok, "{}: {:?}", t.name, t.status);
    }
    session
}

async fn eval_total(session: &Session, spec: &FilterSpec) -> i64 {
    let val = session
        .evaluate_measure("Total", spec, CancellationToken::new())
        .await
        .unwrap();
    match val.value {
        Some(pbi_session::Value::Integer(n)) => n,
        other => panic!(
            "expected Integer for Total, got {other:?} (err: {:?})",
            val.error
        ),
    }
}

fn ast_filter(kind: FilterKind, condition: Condition) -> Filter {
    Filter {
        name: "f".into(),
        kind,
        condition: Some(condition),
        ..Filter::default()
    }
}

#[tokio::test]
async fn advanced_filters_evaluate_through_session() {
    let session = open_session().await;

    // Total unfiltered: 100 + 50 + 200 + 30 + 15 + 5 = 400
    assert_eq!(eval_total(&session, &FilterSpec::new()).await, 400);

    // Contains case-insensitive: "boot" -> Alpha Boot (200)
    let spec = filters_from(&[ast_filter(
        FilterKind::Advanced,
        Condition::Contains {
            left: FieldExpr::column("Products", "Product"),
            right: FieldExpr::Literal(Literal::text("boot")),
        },
    )]);
    assert!(spec.unsupported.is_empty());
    assert_eq!(eval_total(&session, &spec).await, 200);

    // StartsWith case-insensitive: "zeb" -> Zebra Coat (100 + 50 = 150)
    let spec = filters_from(&[ast_filter(
        FilterKind::Advanced,
        Condition::StartsWith {
            left: FieldExpr::column("Products", "Product"),
            right: FieldExpr::Literal(Literal::text("zeb")),
        },
    )]);
    assert_eq!(eval_total(&session, &spec).await, 150);

    // Between numeric: Amount between 15 and 100 -> 100 + 50 + 30 + 15 = 195
    let spec = filters_from(&[ast_filter(
        FilterKind::Advanced,
        Condition::Between {
            expr: FieldExpr::column("Sales", "Amount"),
            lower: FieldExpr::Literal(Literal::integer(15)),
            upper: FieldExpr::Literal(Literal::integer(100)),
        },
    )]);
    assert_eq!(eval_total(&session, &spec).await, 195);

    // IsBlank: Sales[Product] = null -> South (5)
    let spec = filters_from(&[ast_filter(
        FilterKind::Advanced,
        Condition::Comparison {
            kind: ComparisonKind::Equal,
            left: FieldExpr::column("Sales", "Product"),
            right: FieldExpr::Literal(Literal::null()),
        },
    )]);
    assert_eq!(eval_total(&session, &spec).await, 5);

    // Cross-column Or on same table: Region = "North" OR Amount = 200 -> 15 + 200 = 215
    let spec = filters_from(&[ast_filter(
        FilterKind::Advanced,
        Condition::Or(
            Box::new(Condition::Comparison {
                kind: ComparisonKind::Equal,
                left: FieldExpr::column("Sales", "Region"),
                right: FieldExpr::Literal(Literal::text("North")),
            }),
            Box::new(Condition::Comparison {
                kind: ComparisonKind::Equal,
                left: FieldExpr::column("Sales", "Amount"),
                right: FieldExpr::Literal(Literal::integer(200)),
            }),
        ),
    )]);
    assert_eq!(eval_total(&session, &spec).await, 215);
}

#[tokio::test]
async fn tuple_filters_preserve_exact_pair_correlation() {
    let session = open_session().await;

    // Exact pairs: (Zebra Coat, West) = 100, (Alpha Boot, East) = 200 -> 300.
    // Must NOT include (Zebra Coat, East) = 50!
    let spec = filters_from(&[ast_filter(
        FilterKind::Tuple,
        Condition::In {
            exprs: vec![
                FieldExpr::column("Products", "Product"),
                FieldExpr::column("Sales", "Region"),
            ],
            values: vec![
                vec![Literal::text("Zebra Coat"), Literal::text("West")],
                vec![Literal::text("Alpha Boot"), Literal::text("East")],
            ],
        },
    )]);
    assert!(spec.unsupported.is_empty());
    assert_eq!(eval_total(&session, &spec).await, 300);
}

#[tokio::test]
async fn relative_date_and_time_filters_use_session_clock() {
    let session = open_session().await; // now = 2026-12-06T12:00:00

    // Last 2 Days, includeToday=true -> 2026-12-05 .. 2026-12-07
    // Matches: (12-06 10:00 = 100), (12-05 12:00 = 50), (12-06 11:30 = 15) -> 165
    let cond = RelativeDateSpec {
        anchor: RelativeAnchor::Last,
        duration: 2,
        period: RelativePeriod::Days,
        include_today: true,
    }
    .condition(&FieldExpr::column("Sales", "OrderDate"));
    let spec = filters_from(&[ast_filter(FilterKind::RelativeDate, cond)]);
    assert!(spec.unsupported.is_empty());
    assert_eq!(eval_total(&session, &spec).await, 165);

    // Last 2 Days, includeToday=false -> 2026-12-04 .. 2026-12-06 (half-open)
    // Matches: (12-05 12:00 = 50), (12-04 09:00 = 200) -> 250
    let cond = RelativeDateSpec {
        anchor: RelativeAnchor::Last,
        duration: 2,
        period: RelativePeriod::Days,
        include_today: false,
    }
    .condition(&FieldExpr::column("Sales", "OrderDate"));
    let spec = filters_from(&[ast_filter(FilterKind::RelativeDate, cond)]);
    assert_eq!(eval_total(&session, &spec).await, 250);

    // Next 0 / Last 3 Hours -> 2026-12-06 09:00 .. 12:00
    // Matches: (12-06 10:00 = 100), (12-06 11:30 = 15) -> 115
    let cond = RelativeDateSpec {
        anchor: RelativeAnchor::Last,
        duration: 3,
        period: RelativePeriod::Hours,
        include_today: true,
    }
    .condition(&FieldExpr::column("Sales", "OrderDate"));
    let spec = filters_from(&[ast_filter(FilterKind::RelativeTime, cond)]);
    assert_eq!(eval_total(&session, &spec).await, 115);

    // ScopedEval(Max) on Sales[OrderDate] (= 2026-12-06 11:30:00) -> DateSpan(Day, Max) = 2026-12-06
    // Matches: (12-06 10:00 = 100), (12-06 11:30 = 15) -> 115
    let scoped = Condition::Comparison {
        kind: ComparisonKind::Equal,
        left: FieldExpr::column("Sales", "OrderDate"),
        right: FieldExpr::Unknown(json!({
            "DateSpan": {
                "TimeUnit": 0,
                "Expression": {
                    "ScopedEval": {
                        "Scope": "Max",
                        "Expression": {
                            "Column": {
                                "Expression": { "SourceRef": { "Entity": "Sales" } },
                                "Property": "OrderDate"
                            }
                        }
                    }
                }
            }
        })),
    };
    let spec = filters_from(&[ast_filter(FilterKind::RelativeDate, scoped)]);
    assert_eq!(eval_total(&session, &spec).await, 115);
}

#[tokio::test]
async fn top_n_and_bottom_n_filters_evaluate_via_summarizecolumns() {
    let session = open_session().await;

    let make_top_n = |top: i64, descending: bool| {
        let dir = if descending { 2 } else { 1 };
        let def = json!({
            "Version": 2,
            "From": [{
                "Name": "subquery",
                "Expression": {
                    "Subquery": {
                        "Query": {
                            "Version": 2,
                            "From": [{ "Name": "p", "Entity": "Products", "Type": 0 }],
                            "Select": [{ "Column": { "Expression": { "SourceRef": { "Source": "p" } }, "Property": "Product" } }],
                            "OrderBy": [{ "Direction": dir, "Expression": { "Measure": { "Expression": { "SourceRef": { "Entity": "Sales" } }, "Property": "Total" } } }],
                            "Top": top
                        }
                    }
                }
            }],
            "Where": [{
                "Condition": {
                    "In": {
                        "Expressions": [{ "Column": { "Expression": { "SourceRef": { "Entity": "Products" } }, "Property": "Product" } }],
                        "Table": { "SourceRef": { "Source": "subquery" } }
                    }
                }
            }]
        });
        Filter {
            name: "topn".into(),
            kind: FilterKind::TopN,
            raw: json!({ "filter": def }),
            ..Filter::default()
        }
    };

    // Top 2 Products by [Total]: Alpha Boot (200), Zebra Coat (150) -> 350
    let spec = filters_from(&[make_top_n(2, true)]);
    assert!(spec.unsupported.is_empty());
    assert_eq!(eval_total(&session, &spec).await, 350);

    // Bottom 2 Products by [Total]: null (5), "" (15) -> 20
    let spec = filters_from(&[make_top_n(2, false)]);
    assert_eq!(eval_total(&session, &spec).await, 20);
}

#[tokio::test]
async fn column_distinct_values_paginates_counts_filters_and_sorts_by_column() {
    let session = open_session().await;

    // Products[Product] has SortOrder: Zebra Coat (1), Alpha Boot (2), Beta Hat (3), "" (4), null (5)
    let page1 = session
        .column_distinct_values(
            "Products",
            "Product",
            None,
            0,
            2,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(page1.total_distinct, 5);
    assert!(page1.has_more);
    assert_eq!(page1.values.len(), 2);
    assert_eq!(page1.values[0].label, "Zebra Coat");
    assert_eq!(page1.values[0].count, 1);
    assert_eq!(page1.values[1].label, "Alpha Boot");

    let page2 = session
        .column_distinct_values(
            "Products",
            "Product",
            None,
            3,
            5,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert!(!page2.has_more);
    assert_eq!(page2.values.len(), 2);
    assert_eq!(page2.values[1].label, "(Blank)");

    // Search "at" matches "Zebra Coat" and "Beta Hat"
    let searched = session
        .column_distinct_values(
            "Products",
            "Product",
            Some("at"),
            0,
            10,
            None,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(searched.total_distinct, 2);
    assert_eq!(searched.values[0].label, "Zebra Coat");
    assert_eq!(searched.values[1].label, "Beta Hat");

    // Context filter on Sales[Region] = "West" -> Zebra Coat (1), Beta Hat (1)
    let ctx_filter = FilterSpec::new().with(ColumnFilterSpec::include("Sales", "Region", ["West"]));
    let filtered = session
        .column_distinct_values(
            "Sales",
            "Product",
            None,
            0,
            10,
            Some(&ctx_filter),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(filtered.total_distinct, 2);
    assert_eq!(filtered.values[0].count, 1);
    assert_eq!(filtered.values[1].count, 1);
}
