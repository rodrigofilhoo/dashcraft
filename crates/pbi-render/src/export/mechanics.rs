//! Export mechanics incorporated from `Open BI/spec 4/app/src/export.rs`:
//! page selection (`GetSectionIndexes`), PDF page geometry (`0.25 in` margins),
//! vector PDF builder (`Prim`/`VectorScene`/`build_pdf`), deterministic `/ID`,
//! deterministic stored ZIP (`zip_stored`), and OOXML PowerPoint helpers.

use std::sync::atomic::{AtomicBool, Ordering};

use pbi_model::{Page, Report};

use crate::scene::Rect;

/// 0.25 inch margin in PDF points (`0.25 * 72 = 18.0 pt`).
pub const PDF_MARGIN_PT: f64 = 0.25 * 72.0;

/// Widescreen 16:9 slide width in EMU (13.333 in).
pub const SLIDE_W: i64 = 12_192_000;
/// Widescreen 16:9 slide height in EMU (7.5 in).
pub const SLIDE_H: i64 = 6_858_000;
/// 1 CSS pixel at 96 DPI in EMU (`914400 / 96`).
pub const EMU_PER_PX: i64 = 9525;

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

/// Returns the special page kind (`"Tooltip"` or `"Drillthrough"`) if `page` is one.
pub fn special_page_kind(page: &Page) -> Option<&'static str> {
    if let Some(t) = page.extra.get("type").and_then(|v| v.as_str()) {
        if t.eq_ignore_ascii_case("Tooltip") {
            return Some("Tooltip");
        }
        if t.eq_ignore_ascii_case("Drillthrough") {
            return Some("Drillthrough");
        }
    }
    if page.extra.contains_key("pageBinding") {
        return Some("Drillthrough");
    }
    None
}

/// Selects pages in Power BI `GetSectionIndexes` order:
/// `current_page` first if visible and eligible (`current_page_first = true`),
/// then remaining eligible pages in report order.
///
/// Visible `Tooltip` / `Drillthrough` pages are exported and produce a warning.
pub fn select_pages<'a>(
    report: &'a Report,
    current_page: usize,
    pages_filter: &[String],
    include_hidden: bool,
    current_page_first: bool,
) -> (Vec<&'a Page>, Vec<String>) {
    let eligible = |i: usize| -> bool {
        let p = &report.pages[i];
        (include_hidden || !p.is_hidden)
            && (pages_filter.is_empty()
                || pages_filter
                    .iter()
                    .any(|n| n == &p.name || n == &p.display_name))
    };

    let mut idx = Vec::new();
    if current_page_first && current_page < report.pages.len() && eligible(current_page) {
        idx.push(current_page);
    }
    for i in 0..report.pages.len() {
        if (current_page_first && i == current_page) || !eligible(i) {
            continue;
        }
        idx.push(i);
    }

    let mut warnings = Vec::new();
    let pages: Vec<&'a Page> = idx
        .into_iter()
        .map(|i| {
            let p = &report.pages[i];
            if !p.is_hidden
                && let Some(kind) = special_page_kind(p)
            {
                warnings.push(format!(
                    "page '{}' is a {} page and was exported",
                    p.display_name, kind
                ));
            }
            p
        })
        .collect();

    (pages, warnings)
}

/// Computes `(page_width_pt, page_height_pt, margin_pt)` using the Power BI
/// `GetPrintSettingsForSection` rule: `(w / 96 + 0.5) in × (h / 96 + 0.5) in`
/// with `0.25 in` (`18 pt`) margins on all four sides.
pub fn pdf_page_geometry(w: f64, h: f64) -> (f64, f64, f64) {
    let k = 72.0 / 96.0;
    let pw = (w.max(1.0) * k) + 2.0 * PDF_MARGIN_PT;
    let ph = (h.max(1.0) * k) + 2.0 * PDF_MARGIN_PT;
    (pw, ph, PDF_MARGIN_PT)
}

/// WinAnsi-ish PDF string literal escaping.
pub fn pdf_str(s: &str) -> String {
    let mut o = String::from("(");
    for ch in s.chars() {
        let c = if (ch as u32) < 256 {
            ch
        } else if ch == '…' {
            '.'
        } else {
            '?'
        };
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c if (c as u32) < 32 || (c as u32) > 126 => {
                o.push_str(&format!("\\{:03o}", c as u32));
            }
            c => o.push(c),
        }
    }
    o.push(')');
    o
}

/// Deterministic 128-bit FNV-1a hex digest for PDF `/ID`.
pub fn fnv_hex(b: &[u8]) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for &x in b {
        h1 = (h1 ^ x as u64).wrapping_mul(0x100000001b3);
        h2 = (h2 ^ x as u64).wrapping_mul(0x100000001b3).rotate_left(7);
    }
    format!("{h1:016X}{h2:016X}")
}

// ---------------------------------------------------------------------------
// Preserved vector PDF primitives from Open BI/spec 4

/// RGB color tuple for [`Prim`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Vector drawing primitive for [`VectorScene`].
#[derive(Clone, Debug)]
pub enum Prim {
    Rect {
        r: Rect,
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
    },
    Line {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        color: Rgb,
        width: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: Rgb,
    },
    Text {
        x: f64,
        y: f64,
        size: f64,
        color: Rgb,
        text: String,
        bold: bool,
    },
}

/// Lightweight vector scene for [`build_pdf`].
#[derive(Clone, Debug)]
pub struct VectorScene {
    pub width: f64,
    pub height: f64,
    pub prims: Vec<Prim>,
}

fn rgb_f(c: Rgb) -> String {
    format!(
        "{:.3} {:.3} {:.3}",
        c.0 as f64 / 255.0,
        c.1 as f64 / 255.0,
        c.2 as f64 / 255.0
    )
}

/// Builds a PDF content stream for one [`VectorScene`] using the `0.25 in` margin rule.
pub fn pdf_content(s: &VectorScene) -> (f64, f64, String) {
    let k = 72.0 / 96.0;
    let (pw, ph, margin) = pdf_page_geometry(s.width, s.height);
    let mut c = String::new();
    c.push_str(&format!(
        "q 1 0 0 -1 {:.3} {:.3} cm {k} 0 0 {k} 0 0 cm\n",
        margin,
        ph - margin
    ));
    c.push_str(&format!("0 0 {:.3} {:.3} re W n\n", s.width, s.height));
    for p in &s.prims {
        match p {
            Prim::Rect { r, fill, stroke } => {
                if let Some(f) = fill {
                    c.push_str(&format!(
                        "{} rg {:.2} {:.2} {:.2} {:.2} re f\n",
                        rgb_f(*f),
                        r.x,
                        r.y,
                        r.width,
                        r.height
                    ));
                }
                if let Some(st) = stroke {
                    c.push_str(&format!(
                        "{} RG 1 w {:.2} {:.2} {:.2} {:.2} re S\n",
                        rgb_f(*st),
                        r.x + 0.5,
                        r.y + 0.5,
                        r.width - 1.0,
                        r.height - 1.0
                    ));
                }
            }
            Prim::Line {
                x0,
                y0,
                x1,
                y1,
                color,
                width,
            } => {
                c.push_str(&format!(
                    "{} RG {width} w {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S\n",
                    rgb_f(*color)
                ));
            }
            Prim::Circle { cx, cy, r, fill } => {
                let m = 0.5523 * r;
                c.push_str(&format!(
                    "{} rg {:.2} {:.2} m {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c f\n",
                    rgb_f(*fill),
                    cx + r,
                    cy,
                    cx + r,
                    cy + m,
                    cx + m,
                    cy + r,
                    cx,
                    cy + r,
                    cx - m,
                    cy + r,
                    cx - r,
                    cy + m,
                    cx - r,
                    cy,
                    cx - r,
                    cy - m,
                    cx - m,
                    cy - r,
                    cx,
                    cy - r,
                    cx + m,
                    cy - r,
                    cx + r,
                    cy - m,
                    cx + r,
                    cy
                ));
            }
            Prim::Text {
                x,
                y,
                size,
                color,
                text,
                bold,
            } => {
                c.push_str(&format!(
                    "BT /{} {size} Tf {} rg 1 0 0 -1 {x:.2} {:.2} Tm {} Tj ET\n",
                    if *bold { "F2" } else { "F1" },
                    rgb_f(*color),
                    y + size * 0.85,
                    pdf_str(text)
                ));
            }
        }
    }
    c.push_str("Q\n");
    (pw, ph, c)
}

/// Vector PDF builder preserved from `Open BI/spec 4/app/src/export.rs`.
pub fn build_pdf(
    pages: &[(String, VectorScene)],
    title: &str,
    now: &str,
    cancel: Option<&AtomicBool>,
    on_page: &dyn Fn(usize, usize),
) -> Result<Vec<u8>, String> {
    let n = pages.len();
    let mut objs: Vec<String> = vec![String::new(); 5 + 2 * n];
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
    objs[0] = "<< /Type /Catalog /Pages 2 0 R >>".into();
    objs[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n);
    objs[2] =
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into();
    objs[3] =
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .into();
    let mut info = format!("<< /Title {} /Producer (DashCraft) ", pdf_str(title));
    if !now.is_empty() {
        info.push_str(&format!(
            "/CreationDate {} ",
            pdf_str(&format!("D:{}", now.replace(['-', ':', 'T', 'Z'], "")))
        ));
    }
    info.push_str(">>");
    objs[4] = info;
    for (i, (_, s)) in pages.iter().enumerate() {
        if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
            return Err("export canceled".into());
        }
        on_page(i + 1, n);
        let (pw, ph, content) = pdf_content(s);
        objs[5 + 2 * i] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.3} {ph:.3}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
            7 + 2 * i
        );
        objs[6 + 2 * i] = format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            content
        );
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    let id = fnv_hex(&out);
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R /ID [<{id}> <{id}>] >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    Ok(out)
}

// ---------------------------------------------------------------------------
// Deterministic stored ZIP & PPTX helpers

/// Computes IEEE 802.3 CRC-32.
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Packs `(name, bytes)` entries into a deterministic stored ZIP archive
/// with fixed DOS timestamp `1980-01-01 00:00`.
pub fn zip_stored(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (time, date) = (0u16, (1u16 << 5) | 1); // 1980-01-01 00:00
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let off = out.len() as u32;
        let crc = crc32(data);
        let n = name.as_bytes();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&time.to_le_bytes());
        out.extend_from_slice(&date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(n.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(n);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&time.to_le_bytes());
        central.extend_from_slice(&date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(n.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0u8; 12]);
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(n);
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Escapes XML special characters.
pub fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Fits an image of `w × h` px into `(bx, by, bw, bh)` EMU, centered, preserving aspect ratio.
pub fn fit_center(w: f64, h: f64, bx: i64, by: i64, bw: i64, bh: i64) -> (i64, i64, i64, i64) {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let s = (bw as f64 / w).min(bh as f64 / h);
    let cw = (w * s).round() as i64;
    let ch = (h * s).round() as i64;
    (bx + (bw - cw) / 2, by + (bh - ch) / 2, cw, ch)
}

/// Builds an editable OOXML `<p:sp>` text box shape.
#[allow(clippy::too_many_arguments)]
pub fn text_shape(
    id: u32,
    name: &str,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    text: &str,
    size_hundredths: u32,
    bold: bool,
) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\" sz=\"{size_hundredths}\" b=\"{}\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>",
        xml_esc(name),
        if bold { 1 } else { 0 },
        xml_esc(text)
    )
}

/// Wraps slide shapes in a `<p:sld>` document.
pub fn slide_xml(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sld xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
}

/// Builds `ppt/theme/theme1.xml` with `name="DashCraft"`.
pub fn theme_xml() -> String {
    let c = |n: &str, v: &str| format!("<a:{n}><a:srgbClr val=\"{v}\"/></a:{n}>");
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let ln = "<a:ln w=\"6350\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>";
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<a:theme xmlns:a=\"{NS_A}\" name=\"DashCraft\"><a:themeElements><a:clrScheme name=\"DashCraft\"><a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1><a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1>{}{}{}{}{}{}{}{}{}{}</a:clrScheme><a:fontScheme name=\"DashCraft\"><a:majorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme><a:fmtScheme name=\"DashCraft\"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{ln}{ln}{ln}</a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>",
        c("dk2", "44546A"),
        c("lt2", "E7E6E6"),
        c("accent1", "118DFF"),
        c("accent2", "12239E"),
        c("accent3", "E66C37"),
        c("accent4", "6B007B"),
        c("accent5", "E044A7"),
        c("accent6", "744EC2"),
        c("hlink", "0563C1"),
        c("folHlink", "954F72")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report() -> Report {
        Report {
            name: "Sample".to_owned(),
            pages: vec![
                Page {
                    name: "ReportSection1".to_owned(),
                    display_name: "Page 1".to_owned(),
                    ..Page::default()
                },
                Page {
                    name: "ReportSection2".to_owned(),
                    display_name: "Page 2".to_owned(),
                    ..Page::default()
                },
                Page {
                    name: "ReportSection3".to_owned(),
                    display_name: "Hidden".to_owned(),
                    is_hidden: true,
                    ..Page::default()
                },
                Page {
                    name: "ReportSection4".to_owned(),
                    display_name: "Tooltip".to_owned(),
                    extra: [(
                        "type".to_owned(),
                        pbi_model::PropValue::Text("Tooltip".to_owned()),
                    )]
                    .into_iter()
                    .collect(),
                    ..Page::default()
                },
            ],
            ..Report::default()
        }
    }

    #[test]
    fn page_order_and_hidden() {
        let r = sample_report();
        let (pages, warnings) = select_pages(&r, 1, &[], false, true);
        let names: Vec<_> = pages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["ReportSection2", "ReportSection1", "ReportSection4"]
        );
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Tooltip"));

        let (all_pages, _) = select_pages(&r, 1, &[], true, false);
        assert_eq!(all_pages.len(), 4);
    }

    #[test]
    fn pdf_page_size_rule() {
        let s = VectorScene {
            width: 1280.0,
            height: 720.0,
            prims: vec![],
        };
        let (w, h, _) = pdf_content(&s);
        assert!((w - (1280.0 / 96.0 + 0.5) * 72.0).abs() < 1e-6);
        assert!((h - (720.0 / 96.0 + 0.5) * 72.0).abs() < 1e-6);
    }

    #[test]
    fn deterministic_vector_pdf_and_fit_center() {
        let s = VectorScene {
            width: 1280.0,
            height: 720.0,
            prims: vec![Prim::Rect {
                r: Rect::new(0.0, 0.0, 100.0, 50.0),
                fill: Some(Rgb(0x11, 0x8D, 0xFF)),
                stroke: None,
            }],
        };
        let pages = vec![("Page 1".to_owned(), s)];
        let a = build_pdf(&pages, "x", "2026-01-01T00:00:00Z", None, &|_, _| {}).unwrap();
        let b = build_pdf(&pages, "x", "2026-01-01T00:00:00Z", None, &|_, _| {}).unwrap();
        assert_eq!(a, b);
        assert_eq!(
            fit_center(1280.0, 720.0, 0, 0, 1600, 900),
            (0, 0, 1600, 900)
        );
        assert_eq!(fit_center(100.0, 100.0, 0, 0, 200, 100), (50, 0, 100, 100));
    }
}
