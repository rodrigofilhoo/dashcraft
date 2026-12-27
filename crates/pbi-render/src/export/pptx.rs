//! Deterministic OOXML PowerPoint (`.pptx`) exporter.
//!
//! Creates a valid `.pptx` stored ZIP archive (`zip_stored`) with fixed
//! 16:9 widescreen slides (`12_192_000 × 6_858_000` EMU), an optional cover
//! slide, an editable title `text_shape` at the top of each page slide, and a
//! centered aspect-preserving PNG (`fit_center`).

use std::sync::atomic::{AtomicBool, Ordering};

use super::mechanics::{
    SLIDE_H, SLIDE_W, fit_center, slide_xml, text_shape, theme_xml, xml_esc, zip_stored,
};
use super::{ExportError, ExportPage, dpi_to_scale};
use crate::png::{PngOptions, render_png};
use crate::scene::Color;

/// Default export DPI (`192` DPI = `2×` scale, matching Spec 4).
pub const DEFAULT_PPTX_DPI: u32 = 192;

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Options for [`export_pptx`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PptxOptions {
    /// Rasterization DPI (clamped to `[48, 600]`, default `192`).
    pub dpi: u32,
    /// Optional presentation title in `docProps/core.xml` and the cover slide.
    pub title: Option<String>,
    /// Prepend a title cover slide (`coverSlide`).
    pub cover_slide: bool,
    /// Optional fixed RFC3339 timestamp for deterministic `docProps/core.xml`.
    pub now: Option<String>,
}

impl Default for PptxOptions {
    fn default() -> Self {
        Self {
            dpi: DEFAULT_PPTX_DPI,
            title: None,
            cover_slide: false,
            now: None,
        }
    }
}

/// Exports `pages` into a deterministic OOXML `.pptx` byte buffer.
pub fn export_pptx(pages: &[ExportPage<'_>], opts: &PptxOptions) -> Result<Vec<u8>, ExportError> {
    export_pptx_with_progress(pages, opts, None, &|_, _| {})
}

/// Exports `pages` into a deterministic OOXML `.pptx` byte buffer with cancellation and progress.
pub fn export_pptx_with_progress(
    pages: &[ExportPage<'_>],
    opts: &PptxOptions,
    cancel: Option<&AtomicBool>,
    on_page: &dyn Fn(usize, usize),
) -> Result<Vec<u8>, ExportError> {
    if pages.is_empty() {
        return Err(ExportError::EmptyPages);
    }

    let scale = dpi_to_scale(opts.dpi);
    let title = opts.title.as_deref().unwrap_or("DashCraft Report");
    let now_str = opts.now.as_deref().unwrap_or("");
    let mut slides: Vec<(String, Option<Vec<u8>>)> = Vec::with_capacity(pages.len() + 1);

    if opts.cover_slide {
        let mut body = text_shape(
            2,
            "Title",
            609_600,
            2_286_000,
            SLIDE_W - 1_219_200,
            1_143_000,
            title,
            4000,
            true,
        );
        let sub = if now_str.is_empty() {
            "Exported report".to_owned()
        } else {
            format!("Exported {now_str}")
        };
        body.push_str(&text_shape(
            3,
            "Subtitle",
            609_600,
            3_429_000,
            SLIDE_W - 1_219_200,
            685_800,
            &sub,
            2000,
            false,
        ));
        slides.push((slide_xml(&body), None));
    }

    let total = pages.len();
    for (idx, page) in pages.iter().enumerate() {
        if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
            return Err(ExportError::Canceled);
        }
        on_page(idx + 1, total);

        let png = render_png(
            page.scene,
            &PngOptions {
                scale,
                background: Some(Color::WHITE),
            },
        )?;

        let title_h = 609_600;
        let margin = 304_800;
        let (x, y, w, h) = fit_center(
            page.scene.width,
            page.scene.height,
            margin,
            title_h + margin / 2,
            SLIDE_W - 2 * margin,
            SLIDE_H - title_h - margin,
        );
        let mut body = text_shape(
            2,
            "Title",
            margin,
            76_200,
            SLIDE_W - 2 * margin,
            title_h - 76_200,
            page.name,
            2400,
            true,
        );
        body.push_str(&format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"3\" name=\"Page image\" descr=\"{}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId2\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
            xml_esc(page.name)
        ));
        slides.push((slide_xml(&body), Some(png)));
    }

    let count = slides.len();
    let mut entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(12 + count * 3);

    // 1. [Content_Types].xml
    let mut ct = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>",
    );
    for i in 1..=count {
        ct.push_str(&format!(
            "<Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"
        ));
    }
    ct.push_str("</Types>");
    entries.push(("[Content_Types].xml".into(), ct.into_bytes()));

    // 2. _rels/.rels
    entries.push((
        "_rels/.rels".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"{REL}/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>"
        )
        .into_bytes(),
    ));

    // 3. docProps/core.xml & docProps/app.xml
    let created = if now_str.is_empty() {
        "2000-01-01T00:00:00Z"
    } else {
        now_str
    };
    entries.push((
        "docProps/core.xml".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>DashCraft</dc:creator><dcterms:created xsi:type=\"dcterms:W3CDTF\">{created}</dcterms:created><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{created}</dcterms:modified></cp:coreProperties>",
            xml_esc(title)
        )
        .into_bytes(),
    ));
    entries.push((
        "docProps/app.xml".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>DashCraft</Application><Slides>{count}</Slides></Properties>"
        )
        .into_bytes(),
    ));

    // 4. ppt/presentation.xml & ppt/_rels/presentation.xml.rels
    let mut ids = String::new();
    let mut prels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/theme\" Target=\"theme/theme1.xml\"/>"
    );
    for i in 1..=count {
        ids.push_str(&format!(
            "<p:sldId id=\"{}\" r:id=\"rId{}\"/>",
            255 + i,
            2 + i
        ));
        prels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"{REL}/slide\" Target=\"slides/slide{i}.xml\"/>",
            2 + i
        ));
    }
    prels.push_str("</Relationships>");
    entries.push((
        "ppt/presentation.xml".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:presentation xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\" saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"{SLIDE_W}\" cy=\"{SLIDE_H}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>"
        )
        .into_bytes(),
    ));
    entries.push(("ppt/_rels/presentation.xml.rels".into(), prels.into_bytes()));

    // 5. Slide master, layout, theme
    entries.push((
        "ppt/slideMasters/slideMaster1.xml".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sldMaster xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>"
        )
        .into_bytes(),
    ));
    entries.push((
        "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/theme\" Target=\"../theme/theme1.xml\"/></Relationships>"
        )
        .into_bytes(),
    ));
    entries.push((
        "ppt/slideLayouts/slideLayout1.xml".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sldLayout xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\" type=\"blank\" preserve=\"1\"><p:cSld name=\"Blank\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
        )
        .into_bytes(),
    ));
    entries.push((
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/></Relationships>"
        )
        .into_bytes(),
    ));
    entries.push(("ppt/theme/theme1.xml".into(), theme_xml().into_bytes()));

    // 6. Slides and media
    for (i, (xml, png)) in slides.into_iter().enumerate() {
        let k = i + 1;
        entries.push((format!("ppt/slides/slide{k}.xml"), xml.into_bytes()));
        let mut rels = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>"
        );
        if png.is_some() {
            rels.push_str(&format!(
                "<Relationship Id=\"rId2\" Type=\"{REL}/image\" Target=\"../media/image{k}.png\"/>"
            ));
        }
        rels.push_str("</Relationships>");
        entries.push((
            format!("ppt/slides/_rels/slide{k}.xml.rels"),
            rels.into_bytes(),
        ));
        if let Some(p) = png {
            entries.push((format!("ppt/media/image{k}.png"), p));
        }
    }

    Ok(zip_stored(&entries))
}
