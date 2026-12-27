//! Report export backends: deterministic multi-page PDF and OOXML PowerPoint (`.pptx`).

pub mod mechanics;
pub mod pdf;
pub mod pptx;

use crate::png::PngError;
use crate::scene::Scene;

pub use mechanics::{PDF_MARGIN_PT, pdf_page_geometry, select_pages, zip_stored};
pub use pdf::{DEFAULT_PDF_DPI, PdfOptions, export_pdf, export_pdf_with_progress};
pub use pptx::{DEFAULT_PPTX_DPI, PptxOptions, export_pptx, export_pptx_with_progress};

/// One rendered page ready for export.
#[derive(Debug, Clone, Copy)]
pub struct ExportPage<'a> {
    pub name: &'a str,
    pub scene: &'a Scene,
}

/// Errors from PDF or PPTX export.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("no pages to export")]
    EmptyPages,
    #[error("export canceled")]
    Canceled,
    #[error("rasterization failed: {0}")]
    Png(#[from] PngError),
    #[error("image encoding failed: {0}")]
    Encode(String),
    #[error("zip archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Converts a requested DPI (clamped to `[48, 600]`) into a `PngOptions::scale`
/// relative to 96 CSS pixels per inch.
pub(crate) fn dpi_to_scale(dpi: u32) -> f32 {
    (dpi.clamp(48, 600) as f32) / 96.0
}
