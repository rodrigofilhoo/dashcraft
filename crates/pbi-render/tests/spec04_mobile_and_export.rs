//! Spec 04 tests: 9:16 mobile layout, deterministic PDF export, and OOXML `.pptx` export.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Read};
use std::sync::atomic::AtomicBool;

use pbi_model::{Page, Position, Report, Visual, VisualMobileState};
use pbi_render::export::{
    ExportError, ExportPage, PdfOptions, PptxOptions, export_pdf, export_pdf_with_progress,
    export_pptx, export_pptx_with_progress,
};
use pbi_render::layout::{
    FrameOptions, LayoutOptions, MOBILE_CANVAS_WIDTH, MOBILE_MIN_HEIGHT, PageLayout, RenderMode,
    auto_stack_mobile_layout, render_page_frames,
};
use pbi_render::scene::{Color, Paint, RectNode, Scene};
use pbi_render::theme::ThemeResolver;
use serde_json::json;
use zip::ZipArchive;

fn sample_page() -> Page {
    let mut page = Page {
        name: "page1".to_owned(),
        display_name: "Overview".to_owned(),
        width: 1280.0,
        height: 720.0,
        ..Page::default()
    };
    let v1 = Visual {
        name: "vis1".to_owned(),
        visual_type: "card".to_owned(),
        position: Position {
            x: 20.0,
            y: 20.0,
            width: 300.0,
            height: 120.0,
            z: 1.0,
            tab_order: Some(0),
            ..Position::default()
        },
        ..Visual::default()
    };
    let v2 = Visual {
        name: "vis2".to_owned(),
        visual_type: "barChart".to_owned(),
        position: Position {
            x: 340.0,
            y: 20.0,
            width: 500.0,
            height: 300.0,
            z: 2.0,
            tab_order: Some(1),
            ..Position::default()
        },
        ..Visual::default()
    };
    let v3 = Visual {
        name: "vis3".to_owned(),
        visual_type: "textbox".to_owned(),
        position: Position {
            x: 20.0,
            y: 160.0,
            width: 300.0,
            height: 80.0,
            z: 3.0,
            tab_order: Some(2),
            ..Position::default()
        },
        ..Visual::default()
    };
    page.visuals = vec![v1, v2, v3];
    page
}

#[test]
fn mobile_layout_places_only_configured_visuals_and_expands_height() {
    let mut page = sample_page();
    page.extra.insert(
        "mobileLayout".to_owned(),
        pbi_model::PropValue::Json(json!({
            "visuals": [
                { "name": "vis1", "x": 0.0, "y": 0.0, "width": 324.0, "height": 140.0 },
                { "name": "vis2", "x": 0.0, "y": 500.0, "width": 324.0, "height": 220.0 }
            ]
        })),
    );

    let theme = ThemeResolver::default();
    let opts = LayoutOptions {
        mode: RenderMode::Mobile,
        ..LayoutOptions::default()
    };
    let layout = PageLayout::compute_with(&page, &theme, &opts);

    assert_eq!(layout.page_size.0, MOBILE_CANVAS_WIDTH);
    assert!(layout.page_size.1 > MOBILE_MIN_HEIGHT);
    assert_eq!(layout.visuals.len(), 2);
    assert_eq!(layout.visuals[0].name, "vis1");
    assert_eq!(layout.visuals[1].name, "vis2");
    assert!(
        layout.frame("vis3").is_none(),
        "unplaced visuals are excluded"
    );

    let report = Report {
        name: "Sample".to_owned(),
        ..Report::default()
    };
    let scene = render_page_frames(
        &report,
        &page,
        &theme,
        &FrameOptions {
            mode: RenderMode::Mobile,
            ..FrameOptions::default()
        },
    );
    assert_eq!(scene.width, MOBILE_CANVAS_WIDTH);
    assert_eq!(scene.height, layout.page_size.1);
}

#[test]
fn mobile_auto_stack_orders_by_reading_order() {
    let page = sample_page();
    let stacked = auto_stack_mobile_layout(&page);
    assert_eq!(stacked.len(), 3);
    // Reading order: vis1 (y=20, x=20), vis2 (y=20, x=340), vis3 (y=160, x=20)
    assert_eq!(stacked[0].name, "vis1");
    assert_eq!(stacked[1].name, "vis2");
    assert_eq!(stacked[2].name, "vis3");
    assert!(stacked[1].y > stacked[0].y + stacked[0].height);
    assert!(stacked[2].y > stacked[1].y + stacked[1].height);
}

fn sample_scene(w: f64, h: f64, color: Color) -> Scene {
    let mut s = Scene::new(w, h);
    s.root.push(
        RectNode::new(pbi_render::scene::Rect::new(0.0, 0.0, w, h)).fill(Paint::solid(color)),
    );
    s
}

#[test]
fn pdf_export_is_valid_multipage_and_deterministic() {
    let s1 = sample_scene(640.0, 360.0, Color::rgb(0x11, 0x8D, 0xFF));
    let s2 = sample_scene(324.0, 576.0, Color::rgb(0xE6, 0x6C, 0x37));
    let pages = [
        ExportPage {
            name: "Overview",
            scene: &s1,
        },
        ExportPage {
            name: "Mobile",
            scene: &s2,
        },
    ];
    let opts = PdfOptions {
        dpi: 96,
        title: Some("Acme Report".to_owned()),
        deterministic: true,
        ..Default::default()
    };

    let bytes_a = export_pdf(&pages, &opts).unwrap();
    let bytes_b = export_pdf(&pages, &opts).unwrap();
    assert_eq!(bytes_a, bytes_b, "PDF output must be byte-identical");

    let text = String::from_utf8_lossy(&bytes_a);
    assert!(text.starts_with("%PDF-1.4\n"));
    assert!(text.contains("/Count 2"));
    assert_eq!(text.matches("/Type /Page ").count(), 2);
    assert!(text.contains("/Title (Acme Report)"));
    assert!(text.trim_end().ends_with("%%EOF"));
}

#[test]
fn pptx_export_writes_valid_ooxml_zip_and_is_deterministic() {
    let s1 = sample_scene(640.0, 360.0, Color::rgb(0x11, 0x8D, 0xFF));
    let s2 = sample_scene(640.0, 360.0, Color::rgb(0x12, 0x23, 0x9E));
    let pages = [
        ExportPage {
            name: "Page 1",
            scene: &s1,
        },
        ExportPage {
            name: "Page 2",
            scene: &s2,
        },
    ];
    let opts = PptxOptions {
        dpi: 96,
        title: Some("Deck".to_owned()),
        ..Default::default()
    };

    let bytes_a = export_pptx(&pages, &opts).unwrap();
    let bytes_b = export_pptx(&pages, &opts).unwrap();
    assert_eq!(bytes_a, bytes_b, "PPTX output must be byte-identical");

    let mut archive = ZipArchive::new(Cursor::new(bytes_a)).unwrap();
    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/slides/slide1.xml",
        "ppt/slides/slide2.xml",
        "ppt/media/image1.png",
        "ppt/media/image2.png",
    ] {
        assert!(archive.by_name(required).is_ok(), "missing {required}");
    }

    let mut pres = String::new();
    archive
        .by_name("ppt/presentation.xml")
        .unwrap()
        .read_to_string(&mut pres)
        .unwrap();
    assert!(pres.contains("rId3"));
    assert!(pres.contains("rId4"));
}

#[test]
fn export_rejects_empty_pages() {
    assert!(matches!(
        export_pdf(&[], &PdfOptions::default()),
        Err(ExportError::EmptyPages)
    ));
    assert!(matches!(
        export_pptx(&[], &PptxOptions::default()),
        Err(ExportError::EmptyPages)
    ));
}

#[test]
fn visual_mobile_state_places_and_orders_by_z() {
    let mut page = sample_page();
    page.visuals[0].mobile = Some(Box::new(VisualMobileState {
        position: Position {
            x: 0.0,
            y: 20.0,
            z: 2000.0,
            width: 324.0,
            height: 120.0,
            ..Position::default()
        },
        ..VisualMobileState::default()
    }));
    page.visuals[1].mobile = Some(Box::new(VisualMobileState {
        position: Position {
            x: 0.0,
            y: 160.0,
            z: 1000.0,
            width: 324.0,
            height: 450.0,
            ..Position::default()
        },
        ..VisualMobileState::default()
    }));

    let theme = ThemeResolver::default();
    let opts = LayoutOptions {
        mode: RenderMode::Mobile,
        ..LayoutOptions::default()
    };
    let layout = PageLayout::compute_with(&page, &theme, &opts);
    assert_eq!(layout.visuals.len(), 2);
    // Ordered by z: vis2 (z=1000) then vis1 (z=2000)
    assert_eq!(layout.visuals[0].name, "vis2");
    assert_eq!(layout.visuals[1].name, "vis1");
    // rendered_height = max(558, ceil(160 + 450 + 8)) = 618
    assert_eq!(layout.page_size, (324.0, 618.0));
}

#[test]
fn pdf_margins_creation_date_id_and_cancel() {
    let s1 = sample_scene(640.0, 360.0, Color::rgb(0x11, 0x8D, 0xFF));
    let pages = [ExportPage {
        name: "Overview",
        scene: &s1,
    }];
    let opts = PdfOptions {
        dpi: 96,
        title: Some("Margin Test".to_owned()),
        deterministic: true,
        now: Some("2026-01-01T00:00:00Z".to_owned()),
    };
    let bytes = export_pdf(&pages, &opts).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    // 640 * 72 / 96 + 36 = 516.000, 360 * 72 / 96 + 36 = 306.000
    assert!(text.contains("/MediaBox [0 0 516.000 306.000]"), "{text}");
    assert!(text.contains("/CreationDate (D:20260101000000)"));
    assert!(text.contains("/ID [<"));

    let cancel = AtomicBool::new(true);
    let err = export_pdf_with_progress(&pages, &opts, Some(&cancel), &|_, _| {});
    assert!(matches!(err, Err(ExportError::Canceled)));
}

#[test]
fn pptx_cover_slide_app_xml_and_cancel() {
    let s1 = sample_scene(640.0, 360.0, Color::rgb(0x11, 0x8D, 0xFF));
    let pages = [ExportPage {
        name: "Overview",
        scene: &s1,
    }];
    let opts = PptxOptions {
        dpi: 96,
        title: Some("Executive Deck".to_owned()),
        cover_slide: true,
        now: Some("2026-01-01T00:00:00Z".to_owned()),
    };
    let bytes = export_pptx(&pages, &opts).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();

    let mut app_xml = String::new();
    archive
        .by_name("docProps/app.xml")
        .unwrap()
        .read_to_string(&mut app_xml)
        .unwrap();
    assert!(app_xml.contains("<Application>DashCraft</Application>"));
    assert!(app_xml.contains("<Slides>2</Slides>"));

    let mut slide1 = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide1)
        .unwrap();
    assert!(slide1.contains("Executive Deck"));
    assert!(slide1.contains("Exported 2026-01-01T00:00:00Z"));

    let mut slide2 = String::new();
    archive
        .by_name("ppt/slides/slide2.xml")
        .unwrap()
        .read_to_string(&mut slide2)
        .unwrap();
    assert!(slide2.contains("Overview"));

    let cancel = AtomicBool::new(true);
    let err = export_pptx_with_progress(&pages, &opts, Some(&cancel), &|_, _| {});
    assert!(matches!(err, Err(ExportError::Canceled)));
}
