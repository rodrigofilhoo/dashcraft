//! Container ("frame") rendering: page canvas, visual chrome and
//! placeholders. This is the base every visual renderer plugs into via
//! [`render_page_with`] / [`frame_group`].
//!
//! Page paint order: wallpaper color → wallpaper image (`outspace.image`,
//! over the canvas) → page background color → page background image
//! (`background.image`, over the page, at the background's transparency)
//! → visuals.
//!
//! Paint order per visual: drop shadow → background (or an invisible,
//! hit-testable rectangle) → title → content
//! (clipped to [`VisualFrame::content`], or to the rounded inner rect) →
//! border. Visual groups only paint their background. Hidden visuals are
//! skipped. The visual header is never drawn (it only appears on hover in
//! the service).

use pbi_model::{Page, Report, Visual};

use super::{LayoutOptions, PageLayout, RenderMode, TextAlign, TitleBox, VisualFrame};
use crate::conditional::{
    ExtendedCfSpec, evaluate_dataview_paint, evaluate_dataview_text, evaluate_text_expr,
};
use crate::dataview::DataView;
use crate::images::{ImageScaling, place};
use crate::scene::{
    Clip, Color, Group, HitId, Paint, PathBuilder, PathData, PathNode, Rect, RectNode, Scene,
    TextAnchor,
};
use crate::text::{FontBook, MeasureOptions, TextLayout};
use crate::theme::{PropLookup, ThemeResolver};

/// CSS class of every visual container group.
pub const VISUAL_CLASS: &str = "pbi-visual";
/// CSS class of the page group.
pub const PAGE_CLASS: &str = "pbi-page";
/// Color of placeholder labels.
pub const PLACEHOLDER_COLOR: Color = Color::rgb(0xB3, 0xB0, 0xAD);

/// Options for [`render_page_frames`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameOptions {
    /// Viewport in CSS pixels (`None`: the page at scale 1).
    pub viewport: Option<(f64, f64)>,
    /// Draw a light label with the visual type in each content area.
    pub placeholders: bool,
    /// Desktop or 9:16 mobile layout.
    pub mode: RenderMode,
}

impl Default for FrameOptions {
    fn default() -> Self {
        Self {
            viewport: None,
            placeholders: true,
            mode: RenderMode::Desktop,
        }
    }
}

/// Renders the page canvas and every visual's container (background,
/// border, rounded corners, drop shadow, title) with a placeholder label
/// showing the visual type.
pub fn render_page_frames(
    report: &Report,
    page: &Page,
    theme: &ThemeResolver,
    opts: &FrameOptions,
) -> Scene {
    let placeholders = opts.placeholders;
    render_page_with(report, page, theme, opts, |frame, _visual| {
        placeholders.then(|| placeholder(frame, theme))
    })
}

/// Renders a page, asking `content` for each visual's content group (in
/// page units; it is clipped to the frame's content box). `None` leaves the
/// content area empty. Groups are never passed to `content`.
pub fn render_page_with<F>(
    report: &Report,
    page: &Page,
    theme: &ThemeResolver,
    opts: &FrameOptions,
    mut content: F,
) -> Scene
where
    F: FnMut(&VisualFrame, &Visual) -> Option<Group>,
{
    render_page_with_frames(report, page, theme, opts, |frame, visual| {
        (None, content(frame, visual))
    })
}

/// Renders a page, allowing `content` to return an updated [`VisualFrame`]
/// (e.g. with container conditional formatting applied) alongside the
/// visual's content group.
pub fn render_page_with_frames<F>(
    report: &Report,
    page: &Page,
    theme: &ThemeResolver,
    opts: &FrameOptions,
    mut content: F,
) -> Scene
where
    F: FnMut(&VisualFrame, &Visual) -> (Option<VisualFrame>, Option<Group>),
{
    let mut layout_opts = LayoutOptions::for_report(report, opts.viewport);
    layout_opts.mode = opts.mode;
    let layout = PageLayout::compute_with(page, theme, &layout_opts);
    let mut scene = Scene::new(layout.canvas_size.0, layout.canvas_size.1);
    let page_props = theme.page(page);
    let objects = page_props.objects();

    let outspace_obj = if objects.color("outspace", "color").is_some()
        || objects.number("outspace", "transparency").is_some()
        || objects.image("outspace", "image").is_some()
        || objects.bool("outspace", "show").is_some()
    {
        "outspace"
    } else {
        "wallpaper"
    };
    if objects.bool(outspace_obj, "show").unwrap_or(true) {
        let outspace = objects.color(outspace_obj, "color").unwrap_or(Color::WHITE);
        let outspace_t = objects
            .number(outspace_obj, "transparency")
            .unwrap_or(0.0)
            .clamp(0.0, 100.0);
        let canvas = Rect::new(0.0, 0.0, scene.width, scene.height);
        scene
            .root
            .push(RectNode::new(canvas).fill(Paint::with_transparency(outspace, outspace_t)));
        if let Some(wallpaper) = image_group(&objects, outspace_obj, canvas, outspace_t) {
            scene.root.push(wallpaper);
        }
    }

    let mut page_group = Group::new()
        .with_transform(layout.page_transform())
        .with_clip(Clip::rect(layout.page_rect()))
        .with_class(PAGE_CLASS);
    if objects.bool("background", "show").unwrap_or(true) {
        let bg = objects.color("background", "color").unwrap_or(Color::WHITE);
        let bg_t = objects
            .number("background", "transparency")
            .unwrap_or(100.0)
            .clamp(0.0, 100.0);
        let bg_paint = Paint::with_transparency(bg, bg_t);
        if bg_paint.is_visible() {
            page_group.push(RectNode::new(layout.page_rect()).fill(bg_paint));
        }
        if let Some(image) = image_group(&objects, "background", layout.page_rect(), bg_t) {
            page_group.push(image);
        }
    }

    for frame in layout.visible() {
        let Some(visual) = page.visual(&frame.name) else {
            continue;
        };
        let (override_frame, inner) = if frame.is_group {
            (None, None)
        } else {
            content(frame, visual)
        };
        let resolved_frame = override_frame.as_ref().unwrap_or(frame);
        page_group.push(frame_group(resolved_frame, inner));
    }
    scene.root.push(page_group);
    scene
}

/// `object.image` drawn in `area` (clipped to it) at `transparency`
/// percent; `Fit` unless the image says otherwise.
fn image_group(
    objects: &PropLookup<'_>,
    object: &str,
    area: Rect,
    transparency: f64,
) -> Option<Group> {
    let (image, scaling) = objects.image(object, "image")?;
    let nodes = place(&image, area, scaling.unwrap_or(ImageScaling::Fit));
    if nodes.is_empty() || transparency >= 100.0 {
        return None;
    }
    let mut g = Group::new()
        .with_clip(Clip::rect(area))
        .with_opacity(1.0 - transparency / 100.0);
    for node in nodes {
        g.push(node);
    }
    Some(g)
}

/// A visual's container group (hit id `HitId::visual(name)`, class
/// [`VISUAL_CLASS`]) with its chrome around `content`.
pub fn frame_group(frame: &VisualFrame, content: Option<Group>) -> Group {
    let mut g = Group::new()
        .with_id(HitId::visual(frame.name.clone()))
        .with_class(VISUAL_CLASS);
    if let Some(shadow) = &frame.drop_shadow
        && !shadow.inner
    {
        push_shadow(&mut g, frame, shadow);
    }
    match frame.background {
        Some(bg) => {
            g.push(RectNode::new(frame.outer).radius(frame.radius).fill(bg));
        }
        // Invisible but hit-testable, so every visual has a hit region.
        None if !frame.is_group => {
            g.push(
                RectNode::new(frame.outer)
                    .radius(frame.radius)
                    .fill(Paint::new(Color::BLACK, 0.0)),
            );
        }
        None => {}
    }
    if let Some(title) = &frame.title {
        draw_title_box(&mut g, title);
    }
    if let Some(mut content) = content
        && !content.is_empty()
    {
        if content.clip.is_none() {
            content.clip = Some(Clip::rect(frame.content));
        }
        let inner_radius = (frame.radius - frame.border.as_ref().map_or(0.0, |b| b.width)).max(0.0);
        if inner_radius > 0.0 {
            let mut rounded = Group::new().with_clip(Clip::rounded(frame.inner, inner_radius));
            rounded.push(content);
            g.push(rounded);
        } else {
            g.push(content);
        }
    }
    if let Some((rect, stroke)) = frame.border_stroke() {
        let radius = (frame.radius - stroke.width / 2.0).max(0.0);
        g.push(RectNode::new(rect).radius(radius).stroke(stroke));
    }
    g
}

/// Draws a laid-out [`TitleBox`] (title or subtitle) into `g`.
fn draw_title_box(g: &mut Group, title: &TitleBox) {
    if let Some(bg) = title.background {
        g.push(RectNode::new(title.rect).fill(bg));
    }
    let (x, anchor) = match title.alignment {
        TextAlign::Left => (title.rect.x, TextAnchor::Start),
        TextAlign::Center => (title.rect.x + title.rect.width / 2.0, TextAnchor::Middle),
        TextAlign::Right => (title.rect.right(), TextAnchor::End),
    };
    let lines = TextLayout {
        lines: title.lines.clone(),
        ..TextLayout::default()
    };
    for node in lines.to_nodes(x, title.rect.y, anchor, &title.style) {
        g.push(node);
    }
}

/// Resolves a container `subTitle` box (with optional conditional formatting).
pub fn subtitle_box(
    frame: &VisualFrame,
    visual: &Visual,
    data: Option<&DataView>,
    theme: &ThemeResolver,
) -> Option<TitleBox> {
    let props = theme.visual(visual);
    let c = props.container();
    if !c.bool("subTitle", "show").unwrap_or(false) {
        return None;
    }
    let ext = ExtendedCfSpec::parse(visual);
    let text = ext
        .container_text_rule("subTitle", "text")
        .and_then(|r| data.and_then(|dv| evaluate_dataview_text(r, dv)))
        .or_else(|| {
            c.get("subTitle", "text")
                .and_then(|p| data.and_then(|dv| evaluate_text_expr(&p.value, dv)))
        })
        .or_else(|| c.text("subTitle", "text"))?;
    if text.trim().is_empty() {
        return None;
    }
    let mut style = c.text_style("subTitle", "label");
    if let Some(dv) = data
        && let Some(rule) = ext.container_rule("subTitle", "fontColor")
        && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
    {
        style.color = paint.color;
    }
    let mut background = c
        .color("subTitle", "background")
        .map(|color| {
            let t = c
                .number("subTitle", "transparency")
                .unwrap_or(0.0)
                .clamp(0.0, 100.0);
            Paint::with_transparency(color, t)
        })
        .filter(Paint::is_visible);
    if let Some(dv) = data
        && let Some(rule) = ext.container_rule("subTitle", "background")
        && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
    {
        background = Some(paint);
    }
    let alignment = c
        .text("subTitle", "alignment")
        .map_or(TextAlign::Left, |a| TextAlign::parse(&a));
    let wrap = c.bool("subTitle", "titleWrap").unwrap_or(false);
    let width = (frame.inner.width - frame.padding.left - frame.padding.right).max(0.0);
    let top = frame
        .title
        .as_ref()
        .map_or(frame.inner.y, |t| t.rect.bottom());
    let avail_h = (frame.inner.bottom() - top).max(0.0);
    let line_height = style.line_height();
    let max_lines = if wrap && line_height > 0.0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = ((avail_h / 2.0) / line_height).floor().max(1.0) as usize;
        Some(n)
    } else {
        Some(1)
    };
    let layout = FontBook::shared().measure_with(
        &text,
        &style,
        &MeasureOptions {
            max_width: Some(width),
            wrap,
            max_lines,
            ellipsis: true,
        },
    );
    let height = layout.height.max(line_height).min(avail_h);
    Some(TitleBox {
        rect: Rect::new(frame.inner.x + frame.padding.left, top, width, height),
        text,
        style,
        alignment,
        wrap,
        background,
        lines: layout.lines,
    })
}

/// Renders a laid-out `subTitle` into a `pbi-subtitle` group.
pub fn render_subtitle(title: &TitleBox) -> Group {
    let mut g = Group::new().with_class("pbi-subtitle");
    draw_title_box(&mut g, title);
    g
}

/// Applies container-level [`ExtendedCfSpec`] rules (`title`, `subTitle`,
/// `background`, `border`, `dropShadow`, `visualHeader`) to `frame` using `data`.
pub fn apply_container_cf(
    frame: &mut VisualFrame,
    visual: &Visual,
    data: Option<&DataView>,
    theme: &ThemeResolver,
) {
    let ext = ExtendedCfSpec::parse(visual);
    let container_props = theme.visual(visual);
    let c = container_props.container();
    if let Some(dv) = data {
        if let Some(title) = &mut frame.title {
            if let Some(rule) = ext.container_rule("title", "fontColor")
                && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
            {
                title.style.color = paint.color;
            }
            if let Some(rule) = ext.container_rule("title", "background")
                && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
            {
                title.background = Some(paint);
            }
            let dyn_text = ext
                .container_text_rule("title", "text")
                .and_then(|r| evaluate_dataview_text(r, dv))
                .or_else(|| {
                    c.get("title", "text")
                        .and_then(|p| evaluate_text_expr(&p.value, dv))
                });
            if let Some(new_text) = dyn_text {
                title.text = new_text.clone();
                let line_height = title.style.line_height();
                let max_lines = if title.wrap && line_height > 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let n = ((frame.inner.height / 2.0) / line_height).floor().max(1.0) as usize;
                    Some(n)
                } else {
                    Some(1)
                };
                title.lines = FontBook::shared()
                    .measure_with(
                        &new_text,
                        &title.style,
                        &MeasureOptions {
                            max_width: Some(title.rect.width),
                            wrap: title.wrap,
                            max_lines,
                            ellipsis: true,
                        },
                    )
                    .lines;
            }
        }
        if let Some(rule) = ext.container_rule("background", "color")
            && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
        {
            let opacity = frame.background.map_or(paint.opacity, |bg| bg.opacity);
            frame.background = Some(Paint::new(paint.color, opacity));
        }
        if let Some(border) = &mut frame.border
            && let Some(rule) = ext.container_rule("border", "color")
            && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
        {
            border.color = paint.color;
        }
        if let Some(shadow) = &mut frame.drop_shadow
            && let Some(rule) = ext.container_rule("dropShadow", "color")
            && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
        {
            shadow.color = paint.color;
        }
        if let Some(rule) = ext.container_rule("visualHeader", "background")
            && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
        {
            frame.header.background = Some(paint.color);
        }
        if let Some(rule) = ext.container_rule("visualHeader", "foreground")
            && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
        {
            frame.header.foreground = Some(paint.color);
        }
        if let Some(rule) = ext.container_rule("visualHeader", "border")
            && let Some(paint) = evaluate_dataview_paint(rule, dv, theme)
        {
            frame.header.border = Some(paint.color);
        }
    }
    if let Some(sub) = subtitle_box(frame, visual, data, theme)
        && frame.content.y < sub.rect.bottom()
    {
        let shift = (sub.rect.bottom() - frame.content.y).max(0.0);
        frame.content.y += shift;
        frame.content.height = (frame.content.height - shift).max(0.0);
    }
}

/// Approximates a blurred box shadow with four stacked rings that exclude
/// the visual itself (like CSS `box-shadow`).
fn push_shadow(g: &mut Group, frame: &VisualFrame, shadow: &super::DropShadow) {
    const LAYERS: u32 = 4;
    let base = frame.outer.translate(shadow.offset.0, shadow.offset.1);
    let per_layer = shadow.opacity / f64::from(LAYERS);
    for i in 0..LAYERS {
        let t = f64::from(i + 1) / f64::from(LAYERS);
        let grow = shadow.spread + shadow.blur * (t - 0.5);
        let rect = base.inset_uniform(-grow);
        if rect.is_empty() {
            continue;
        }
        // The hole must lie inside the outer rect for the nonzero rule.
        let hole = frame.outer.intersect(&rect);
        let d = ring(rect, (frame.radius + grow).max(0.0), hole);
        g.push(PathNode::new(d).fill(Paint::new(shadow.color, per_layer)));
    }
}

/// `outer` (rounded) minus `hole`, using opposite windings (nonzero rule).
fn ring(outer: Rect, radius: f64, hole: Option<Rect>) -> PathData {
    let mut d = PathData::rounded_rect(outer, radius);
    let Some(hole) = hole else {
        return d;
    };
    let mut b = PathBuilder::new();
    b.move_to(hole.x, hole.y)
        .line_to(hole.x, hole.bottom())
        .line_to(hole.right(), hole.bottom())
        .line_to(hole.right(), hole.y)
        .close();
    d.segs.extend(b.build().segs);
    d
}

/// A centred, light label with the visual type (ellipsized; omitted when
/// the content box is too small).
pub fn placeholder(frame: &VisualFrame, theme: &ThemeResolver) -> Group {
    let mut g = Group::new();
    let style = theme.text_class("smallLabel").with_color(PLACEHOLDER_COLOR);
    let c = frame.content;
    if c.height < style.line_height() || c.width <= 0.0 {
        return g;
    }
    let layout = FontBook::shared().measure_with(
        &frame.visual_type,
        &style,
        &MeasureOptions {
            max_width: Some(c.width),
            wrap: false,
            max_lines: Some(1),
            ellipsis: true,
        },
    );
    let (cx, cy) = c.center();
    for node in layout.to_nodes(cx, cy - layout.height / 2.0, TextAnchor::Middle, &style) {
        g.push(node);
    }
    g
}
