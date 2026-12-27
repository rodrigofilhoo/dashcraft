//! Deterministic multi-page PDF 1.4 exporter.
//!
//! Renders each page through `resvg` with bundled fonts only, encodes it as
//! baseline JPEG (`/DCTDecode`), and writes a self-contained PDF 1.4 document
//! using the `GetPrintSettingsForSection` geometry (`0.25 in` margins on all 4 sides),
//! optional `/CreationDate` via `now`, deterministic `/ID [<fnv> <fnv>]`,
//! progress callback, and cancellation.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};

use super::mechanics::{fnv_hex, pdf_page_geometry, pdf_str};
use super::{ExportError, ExportPage, dpi_to_scale};
use crate::png::{PngOptions, render_rgba};
use crate::scene::Color;

/// Default export DPI (`192` DPI = `2×` scale, matching Spec 4).
pub const DEFAULT_PDF_DPI: u32 = 192;
/// JPEG quality used for embedded page images.
const JPEG_QUALITY: u8 = 92;

/// Options for [`export_pdf`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfOptions {
    /// Rasterization DPI (clamped to `[48, 600]`, default `192`).
    pub dpi: u32,
    /// Optional PDF `/Title` metadata.
    pub title: Option<String>,
    /// Keep trailer/metadata deterministic (no wall-clock timestamps).
    pub deterministic: bool,
    /// Optional fixed timestamp for `/CreationDate` (e.g. `2026-01-01T00:00:00Z`).
    pub now: Option<String>,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            dpi: DEFAULT_PDF_DPI,
            title: None,
            deterministic: true,
            now: None,
        }
    }
}

/// Exports `pages` into a multi-page PDF 1.4 byte buffer.
pub fn export_pdf(pages: &[ExportPage<'_>], opts: &PdfOptions) -> Result<Vec<u8>, ExportError> {
    export_pdf_with_progress(pages, opts, None, &|_, _| {})
}

/// Exports `pages` into a multi-page PDF 1.4 byte buffer with cancellation and progress reporting.
pub fn export_pdf_with_progress(
    pages: &[ExportPage<'_>],
    opts: &PdfOptions,
    cancel: Option<&AtomicBool>,
    on_page: &dyn Fn(usize, usize),
) -> Result<Vec<u8>, ExportError> {
    if pages.is_empty() {
        return Err(ExportError::EmptyPages);
    }

    let scale = dpi_to_scale(opts.dpi);
    let total = pages.len();
    let mut encoded_pages = Vec::with_capacity(total);

    for (idx, page) in pages.iter().enumerate() {
        if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
            return Err(ExportError::Canceled);
        }
        on_page(idx + 1, total);

        let rgba = render_rgba(
            page.scene,
            &PngOptions {
                scale,
                background: Some(Color::WHITE),
            },
        )?;
        let rgb: Vec<u8> = rgba
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|px| [px[0], px[1], px[2]])
            .collect();
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
            .write_image(&rgb, rgba.width, rgba.height, ColorType::Rgb8.into())
            .map_err(|e| ExportError::Encode(e.to_string()))?;

        // Page = (w/96 + 0.5) in × (h/96 + 0.5) in with 0.25 in (18 pt) margins on all 4 sides.
        let (pw, ph, margin) = pdf_page_geometry(page.scene.width, page.scene.height);
        let img_pt_w = (page.scene.width * 72.0 / 96.0).max(1.0);
        let img_pt_h = (page.scene.height * 72.0 / 96.0).max(1.0);
        encoded_pages.push((
            rgba.width,
            rgba.height,
            pw,
            ph,
            margin,
            img_pt_w,
            img_pt_h,
            jpeg,
        ));
    }

    let mut buf: Vec<u8> = Vec::with_capacity(64 * 1024);
    buf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    // Object numbering:
    // 1: Catalog, 2: Pages, 3: Info
    // For page i (0-based):
    //   page_obj = 4 + i * 3
    //   content_obj = 5 + i * 3
    //   image_obj = 6 + i * 3
    let total_objects = 3 + encoded_pages.len() * 3;
    let mut offsets: Vec<usize> = vec![0; total_objects + 1];

    // 1: Catalog
    offsets[1] = buf.len();
    writeln!(buf, "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj")?;

    // 2: Pages
    offsets[2] = buf.len();
    let kids: Vec<String> = (0..encoded_pages.len())
        .map(|i| format!("{} 0 R", 4 + i * 3))
        .collect();
    writeln!(
        buf,
        "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj",
        kids.join(" "),
        encoded_pages.len()
    )?;

    // 3: Info
    offsets[3] = buf.len();
    let title = pdf_str(opts.title.as_deref().unwrap_or("DashCraft Report"));
    let mut info = format!("<< /Title {title} /Producer (DashCraft) ");
    if let Some(now) = opts.now.as_deref().filter(|s| !s.is_empty()) {
        info.push_str(&format!(
            "/CreationDate {} ",
            pdf_str(&format!("D:{}", now.replace(['-', ':', 'T', 'Z'], "")))
        ));
    }
    info.push_str(">>");
    writeln!(buf, "3 0 obj\n{info}\nendobj")?;

    for (i, (px_w, px_h, pw, ph, margin, img_pt_w, img_pt_h, jpeg)) in
        encoded_pages.iter().enumerate()
    {
        let page_id = 4 + i * 3;
        let content_id = 5 + i * 3;
        let image_id = 6 + i * 3;

        offsets[page_id] = buf.len();
        writeln!(
            buf,
            "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.3} {ph:.3}] /Resources << /XObject << /Im0 {image_id} 0 R >> >> /Contents {content_id} 0 R >>\nendobj"
        )?;

        let stream_cmd =
            format!("q {img_pt_w:.3} 0 0 {img_pt_h:.3} {margin:.3} {margin:.3} cm /Im0 Do Q\n");
        offsets[content_id] = buf.len();
        writeln!(
            buf,
            "{content_id} 0 obj\n<< /Length {} >>\nstream\n{stream_cmd}endstream\nendobj",
            stream_cmd.len()
        )?;

        offsets[image_id] = buf.len();
        writeln!(
            buf,
            "{image_id} 0 obj\n<< /Type /XObject /Subtype /Image /Width {px_w} /Height {px_h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream",
            jpeg.len()
        )?;
        buf.extend_from_slice(jpeg);
        writeln!(buf, "\nendstream\nendobj")?;
    }

    let xref_offset = buf.len();
    writeln!(buf, "xref")?;
    writeln!(buf, "0 {}", total_objects + 1)?;
    writeln!(buf, "0000000000 65535 f ")?;
    for off in offsets.iter().skip(1) {
        writeln!(buf, "{off:010} 00000 n ")?;
    }
    let id = fnv_hex(&buf);
    writeln!(
        buf,
        "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R /ID [<{id}> <{id}>] >>\nstartxref\n{xref_offset}\n%%EOF",
        total_objects + 1
    )?;

    Ok(buf)
}
