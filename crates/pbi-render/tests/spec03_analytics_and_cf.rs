//! Spec 03 integration tests: analytics overlays, small multiples (up to 36 cells),
//! dynamic text / Web URL / icons CF, `scopeId` / `(category, series)` fills, and
//! `page.background` / `outspace`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod cf_support;

use cf_support::*;
use pbi_engine::Value;
use pbi_model::{Page, Visual};
use pbi_render::analytics_math::{detect_anomalies, holt_winters, sm_max};
use pbi_render::conditional::icons;
use pbi_render::conditional::{CfRule, CfSpec, evaluate_categorical_fills, evaluate_text_expr};
use pbi_render::dataview::{
    Categorical, CategoryColumn, CellValue, ColumnMeta, DataView, DataViewKind, FieldRef,
    FieldRefKind, ValueColumn,
};
use pbi_render::query::{InteractionState, QueryEnv};
use pbi_render::scene::{Color, Group, Node};
use pbi_render::svg::{SvgOptions, to_svg};
use pbi_render::theme::ThemeResolver;
use pbi_render::visuals::page::RenderedPage;
use pbi_render::visuals::{PageRenderOptions, render_report_page};
use serde_json::json;

fn render(env: &QueryEnv, page: &Page) -> RenderedPage {
    render_report_page(
        env,
        &report(page),
        page,
        &ThemeResolver::default(),
        &InteractionState::new(),
        &PageRenderOptions::default(),
    )
}

fn walk<'a>(g: &'a Group, out: &mut Vec<&'a Node>) {
    for n in &g.children {
        out.push(n);
        if let Node::Group(c) = n {
            walk(c, out);
        }
    }
}

fn collect_texts(g: &Group) -> Vec<String> {
    let mut nodes = Vec::new();
    walk(g, &mut nodes);
    nodes
        .into_iter()
        .filter_map(|n| match n {
            Node::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect()
}

fn collect_rects(g: &Group) -> Vec<Color> {
    let mut nodes = Vec::new();
    walk(g, &mut nodes);
    nodes
        .into_iter()
        .filter_map(|n| match n {
            Node::Rect(r) => r.fill.as_ref().map(|p| p.color),
            _ => None,
        })
        .collect()
}

#[test]
fn spec03_analytics_overlays_render_on_line_chart() {
    // Deterministic math checks
    let series: Vec<f64> = (1..=12).map(|x| (x as f64) * 10.0).collect();
    let fc = holt_winters(&series, 4, None, 0, 0.95);
    assert_eq!(fc.points.len(), 4);
    assert!(fc.points[0].value > 120.0);

    let mut anom_data = vec![
        Some(10.0),
        Some(11.0),
        Some(10.5),
        Some(10.2),
        Some(50.0),
        Some(10.4),
    ];
    let anom = detect_anomalies(&anom_data, 80.0);
    assert_eq!(anom.points.len(), anom_data.len());
    assert!(anom.points.iter().any(|p| p.is_anomaly));
    anom_data.clear();

    // End-to-end lineChart render with analytics objects
    let env = env();
    let v = visual(
        "line_analytics",
        "lineChart",
        (20.0, 20.0, 520.0, 320.0),
        vec![("Category", col("Region")), ("Y", measure("Total Sales"))],
        json!({
            "constantLine": [{
                "properties": {
                    "show": { "expr": { "Literal": { "Value": "true" } } },
                    "value": { "expr": { "Literal": { "Value": "200D" } } },
                    "color": color("#E81123")
                }
            }],
            "trend": [{
                "properties": {
                    "show": { "expr": { "Literal": { "Value": "true" } } },
                    "lineColor": color("#118DFF")
                }
            }],
            "forecast": [{
                "properties": {
                    "show": { "expr": { "Literal": { "Value": "true" } } },
                    "forecastLength": { "expr": { "Literal": { "Value": "3L" } } },
                    "confidenceLevel": { "expr": { "Literal": { "Value": "0.95D" } } }
                }
            }],
            "anomalies": [{
                "properties": {
                    "show": { "expr": { "Literal": { "Value": "true" } } },
                    "sensitivity": { "expr": { "Literal": { "Value": "75D" } } }
                }
            }]
        }),
    );

    let p = page("AnalyticsPage", vec![v]);
    let rendered = render(&env, &p);
    let svg = to_svg(&rendered.scene, &SvgOptions::default());
    assert!(
        svg.contains("<svg"),
        "line chart with analytics overlays should render SVG"
    );
}

#[test]
fn spec03_small_multiples_up_to_36_cells() {
    assert_eq!(sm_max(6, 6), (6, 6));
    assert_eq!(sm_max(8, 8), (4, 4));
    assert_eq!(sm_max(3, 4), (9, 12));

    let env = env();
    let v = visual(
        "sm_chart",
        "clusteredColumnChart",
        (20.0, 20.0, 640.0, 480.0),
        vec![
            ("Category", col("Region")),
            ("Y", measure("Total Sales")),
            ("Rows", col("Product")),
        ],
        json!({
            "smallMultiples": [{
                "properties": {
                    "rows": { "expr": { "Literal": { "Value": "6L" } } },
                    "columns": { "expr": { "Literal": { "Value": "6L" } } },
                    "sharedYAxis": { "expr": { "Literal": { "Value": "true" } } }
                }
            }]
        }),
    );

    let p = page("SmallMultiplesPage", vec![v]);
    let rendered = render(&env, &p);
    let all_texts = collect_texts(&rendered.scene.root);
    assert!(
        all_texts.iter().any(|t| t == "A") && all_texts.iter().any(|t| t == "B"),
        "small multiples should render facet headers for Product A and B: {all_texts:?}"
    );
}

#[test]
fn spec03_dynamic_text_web_url_and_icons_cf() {
    // 1. Built-in icon catalog is populated
    assert!(!icons::builtin_catalog().is_empty());

    // 2. evaluate_text_expr resolves scalar Measure on DataView
    let mut dv = DataView {
        kind: DataViewKind::Single,
        metadata: vec![ColumnMeta {
            roles: Vec::new(),
            query_ref: "Sales.DynamicTitle".to_owned(),
            display_name: "DynamicTitle".to_owned(),
            source: FieldRef {
                kind: FieldRefKind::Measure,
                entity: Some("Sales".into()),
                property: Some("DynamicTitle".into()),
                aggregation: None,
                hierarchy: None,
                source_name: String::new(),
            },
            is_measure: true,
            format_string: None,
            data_type: None,
            expression: None,
            sort: None,
            sort_order: None,
            hidden: false,
        }],
        single: Some(CellValue::new(
            Value::from("Acme Q4 Revenue"),
            "Acme Q4 Revenue",
        )),
        ..DataView::default()
    };
    let expr = json!({
        "expr": {
            "Measure": {
                "Expression": { "SourceRef": { "Entity": "Sales" } },
                "Property": "DynamicTitle"
            }
        }
    });
    assert_eq!(
        evaluate_text_expr(&expr, &dv).as_deref(),
        Some("Acme Q4 Revenue")
    );
    dv.single = None;

    // 3. Table with webUrl & icons CF + container dynamic title
    let env = env();
    let mut tbl = visual(
        "tbl_cf",
        "tableEx",
        (20.0, 20.0, 500.0, 260.0),
        vec![
            ("Values", col("Region")),
            ("Values", measure("Total Sales")),
        ],
        json!({
            "values": [
                values_entry("Sales.Region", 1, json!({
                    "webUrl": {
                        "kind": "WebUrl",
                        "expr": {
                            "Literal": { "Value": "'https://example.com/region'" }
                        }
                    }
                })),
                values_entry("Sales.Total Sales", 1, json!({
                    "icon": {
                        "kind": "Icon",
                        "layout": lit("'Before'"),
                        "verticalAlignment": lit("'Middle'"),
                        "value": { "expr": measure_expr("Status Icon") }
                    }
                }))
            ]
        }),
    );
    tbl.container_objects = json!({
        "title": [{
            "properties": {
                "show": { "expr": { "Literal": { "Value": "true" } } },
                "text": { "expr": measure_expr("Region Label") }
            }
        }]
    });

    let p = page("CfTablePage", vec![tbl]);
    let rendered = render(&env, &p);
    let svg = to_svg(&rendered.scene, &SvgOptions::default());
    assert!(svg.contains("<svg"));
}

#[test]
fn spec03_categorical_fills_scope_id_and_series_selector() {
    let dv = DataView {
        kind: DataViewKind::Categorical,
        metadata: vec![
            ColumnMeta {
                roles: vec!["Category".into()],
                query_ref: "Sales.Region".to_owned(),
                display_name: "Region".to_owned(),
                source: FieldRef {
                    kind: FieldRefKind::Column,
                    entity: Some("Sales".into()),
                    property: Some("Region".into()),
                    aggregation: None,
                    hierarchy: None,
                    source_name: String::new(),
                },
                is_measure: false,
                format_string: None,
                data_type: None,
                expression: None,
                sort: None,
                sort_order: None,
                hidden: false,
            },
            ColumnMeta {
                roles: vec!["Y".into()],
                query_ref: "Sales.Total Sales".to_owned(),
                display_name: "Total Sales".to_owned(),
                source: FieldRef {
                    kind: FieldRefKind::Measure,
                    entity: Some("Sales".into()),
                    property: Some("Total Sales".into()),
                    aggregation: None,
                    hierarchy: None,
                    source_name: String::new(),
                },
                is_measure: true,
                format_string: None,
                data_type: None,
                expression: None,
                sort: None,
                sort_order: None,
                hidden: false,
            },
        ],
        categorical: Some(Categorical {
            categories: vec![CategoryColumn {
                meta_idx: 0,
                values: vec![
                    CellValue::new(Value::from("East"), "East"),
                    CellValue::new(Value::from("West"), "West"),
                ],
            }],
            values: vec![ValueColumn {
                meta_idx: 1,
                series: None,
                values: vec![
                    CellValue::new(Value::Integer(100), "100"),
                    CellValue::new(Value::Integer(200), "200"),
                ],
                highlights: None,
            }],
            series_meta_idx: None,
            hidden: Vec::new(),
        }),
        ..DataView::default()
    };

    let v = Visual {
        name: "chart_scope".into(),
        visual_type: "clusteredColumnChart".into(),
        objects: json!({
            "dataPoint": [{
                "properties": {
                    "fill": color("#E81123")
                },
                "selector": {
                    "data": [{
                        "scopeId": {
                            "Comparison": {
                                "ComparisonKind": 0,
                                "Left": { "Column": { "Expression": { "SourceRef": { "Entity": "Sales" } }, "Property": "Region" } },
                                "Right": { "Literal": { "Value": "'West'" } }
                            }
                        }
                    }]
                }
            }]
        }),
        ..Visual::default()
    };

    let spec = CfSpec::parse(&v);
    let rules: Vec<&CfRule> = spec.rules.iter().collect();
    let fills = evaluate_categorical_fills(&rules, &dv, 0, None, None, &ThemeResolver::default());
    assert_eq!(fills.len(), 2);
    // East should not match West scopeId; West should be #E81123.
    assert!(fills[0].is_none());
    assert!(fills[1].is_some());
}

#[test]
fn spec03_page_background_and_outspace_render() {
    let env = env();
    let mut p = page("CanvasStylePage", vec![]);
    p.objects = json!({
        "background": [{
            "properties": {
                "show": { "expr": { "Literal": { "Value": "true" } } },
                "color": color("#123456"),
                "transparency": { "expr": { "Literal": { "Value": "0D" } } }
            }
        }],
        "outspace": [{
            "properties": {
                "color": color("#654321"),
                "transparency": { "expr": { "Literal": { "Value": "0D" } } }
            }
        }]
    });

    let rendered = render(&env, &p);
    let fills = collect_rects(&rendered.scene.root);
    assert!(
        fills.iter().any(|c| *c == Color::parse("#123456").unwrap()),
        "page background #123456 should be present in scene rects: {fills:?}"
    );
}
