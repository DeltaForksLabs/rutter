// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use skia_safe::font_style::{Slant, Weight, Width};
use skia_safe::textlayout::{
    FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, TextDecoration, TextDirection,
    TextStyle,
};
use skia_safe::{Canvas, Color, ConditionallySend, FontMgr, FontStyle, Sendable};
use std::{cell::RefCell, collections::VecDeque};

use crate::text_controls::{TextControlPolicy, normalize_text_controls};
use crate::widgets::rich_text::{
    OwnedRichTextSpec, RichTextColor, RichTextSlant, RichTextSpanStyle, RichTextStyle,
};

const UNCONSTRAINED_PARAGRAPH_WIDTH: f32 = 1_000_000.0;
const MAX_PAINT_CACHE_ENTRIES: usize = 32;
const MAX_PAINT_CACHE_BYTES: usize = 64 * 1024;
const MAX_PAINT_ENTRY_BYTES: usize = 16 * 1024;

struct CachedPaintParagraph {
    content: OwnedRichTextSpec,
    width: f32,
    color: Color,
    direction: RichTextDirection,
    paragraph: Paragraph,
    bytes: usize,
}

#[derive(Default)]
struct PaintParagraphCache {
    entries: VecDeque<CachedPaintParagraph>,
    bytes: usize,
}

impl PaintParagraphCache {
    fn insert(&mut self, entry: CachedPaintParagraph) {
        while self.entries.len() >= MAX_PAINT_CACHE_ENTRIES
            || self.bytes + entry.bytes > MAX_PAINT_CACHE_BYTES
        {
            let Some(oldest) = self.entries.pop_front() else {
                break;
            };
            self.bytes -= oldest.bytes;
        }
        self.bytes += entry.bytes;
        self.entries.push_back(entry);
    }
}

fn paint_spec_bytes(content: &OwnedRichTextSpec) -> usize {
    // Bound retained owned input bytes as well as entry count. Skia exposes no
    // paragraph allocation size; native storage is limited indirectly by these
    // input limits, not represented as an exact native-heap byte measurement.
    std::mem::size_of::<CachedPaintParagraph>()
        + content
            .spans()
            .iter()
            .map(|span| std::mem::size_of_val(span) + span.text().len())
            .sum::<usize>()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RichTextDirection {
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RichTextWidth {
    Definite(f32),
    MinContent,
    MaxContent,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct RichTextMetrics {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ResolvedRichTextStyle {
    size: f32,
    color: Color,
    weight: u16,
    slant: RichTextSlant,
    underline: bool,
}

/// Retains the font resources used to measure and paint rich text consistently.
pub struct RichTextRenderer {
    font_collection: FontCollection,
    paint_cache: RefCell<PaintParagraphCache>,
    #[cfg(test)]
    paragraph_builds: std::cell::Cell<usize>,
}

/// A uniquely owned CPU font collection warmed before creating a popup. The
/// paragraph and paint caches of a live renderer never cross threads.
pub(crate) struct PreparedPopupFonts(Sendable<FontCollection>);

impl PreparedPopupFonts {
    pub(crate) fn prepare() -> Result<Self, &'static str> {
        let mut collection = system_font_collection();
        let _ = collection.find_typefaces(&["sans-serif"], FontStyle::normal());
        // Skia permits a thread transfer only while this handle is unique.
        collection
            .wrap_send()
            .map(Self)
            .map_err(|_| "prepared font collection is not uniquely owned")
    }
}

fn system_font_collection() -> FontCollection {
    let mut collection = FontCollection::new();
    collection.set_default_font_manager(FontMgr::new(), Some("sans-serif"));
    collection.paragraph_cache_mut().turn_on(false);
    collection.paragraph_cache_mut().reset();
    collection
}

/// One operation borrows the surface renderer, or discovers fonts lazily once
/// for standalone helpers. Nested virtual items share this same resource.
pub(crate) struct RichTextResources<'a> {
    retained: Option<&'a RichTextRenderer>,
    fallback: std::cell::OnceCell<RichTextRenderer>,
}

impl<'a> RichTextResources<'a> {
    pub(crate) fn new(retained: Option<&'a RichTextRenderer>) -> Self {
        Self {
            retained,
            fallback: std::cell::OnceCell::new(),
        }
    }

    pub(crate) fn renderer(&self) -> &RichTextRenderer {
        self.retained
            .unwrap_or_else(|| self.fallback.get_or_init(RichTextRenderer::new))
    }
}

#[cfg(test)]
thread_local! {
    static RENDERER_CONSTRUCTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Default for RichTextRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl RichTextRenderer {
    pub(crate) fn measure_single_line(
        &self,
        text: &str,
        font_size: f32,
        direction: crate::i18n::LayoutDirection,
    ) -> RichTextMetrics {
        let mut paragraph = self.single_line_paragraph(text, font_size, Color::BLACK, direction);
        paragraph.layout(UNCONSTRAINED_PARAGRAPH_WIDTH);
        RichTextMetrics {
            width: paragraph.max_intrinsic_width().ceil(),
            height: paragraph.height().ceil(),
        }
    }

    /// Shapes, ellipsizes and paints with the same fallback paragraph metrics.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_single_line(
        &self,
        canvas: &Canvas,
        text: &str,
        font_size: f32,
        bounds: skia_safe::Rect,
        color: Color,
        direction: crate::i18n::LayoutDirection,
    ) {
        self.draw_single_line_aligned(
            canvas,
            text,
            font_size,
            bounds,
            color,
            direction,
            skia_safe::textlayout::TextAlign::Start,
        );
    }

    /// Alignment is independent of bidi direction (e.g. inline-end shortcuts).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_single_line_aligned(
        &self,
        canvas: &Canvas,
        text: &str,
        font_size: f32,
        bounds: skia_safe::Rect,
        color: Color,
        direction: crate::i18n::LayoutDirection,
        alignment: skia_safe::textlayout::TextAlign,
    ) {
        if text.is_empty() || !valid_paint_bounds((bounds.width(), bounds.height())) {
            return;
        }
        let mut paragraph =
            self.single_line_paragraph_aligned(text, font_size, color, direction, alignment);
        paragraph.layout(bounds.width());
        canvas.save();
        canvas.clip_rect(bounds, None, false);
        paragraph.paint(
            canvas,
            (
                bounds.left,
                bounds.top + ((bounds.height() - paragraph.height()) / 2.0).max(0.0),
            ),
        );
        canvas.restore();
    }

    fn single_line_paragraph(
        &self,
        text: &str,
        font_size: f32,
        color: Color,
        direction: crate::i18n::LayoutDirection,
    ) -> Paragraph {
        self.single_line_paragraph_aligned(
            text,
            font_size,
            color,
            direction,
            skia_safe::textlayout::TextAlign::Start,
        )
    }

    fn single_line_paragraph_aligned(
        &self,
        text: &str,
        font_size: f32,
        color: Color,
        direction: crate::i18n::LayoutDirection,
        alignment: skia_safe::textlayout::TextAlign,
    ) -> Paragraph {
        let mut text_style = TextStyle::new();
        text_style.set_font_families(&["sans-serif"]);
        text_style.set_font_size(font_size);
        text_style.set_color(color);
        let mut style = ParagraphStyle::new();
        style.set_text_style(&text_style);
        style.set_max_lines(1);
        style.set_ellipsis("…");
        style.set_text_align(alignment);
        style.set_text_direction(match direction {
            crate::i18n::LayoutDirection::Ltr => TextDirection::LTR,
            crate::i18n::LayoutDirection::Rtl => TextDirection::RTL,
        });
        let mut builder = ParagraphBuilder::new(&style, self.font_collection.clone());
        builder
            .add_text(normalize_text_controls(text, TextControlPolicy::FlattenLineBreaks).as_ref());
        builder.build()
    }

    pub(crate) fn new() -> Self {
        Self::with_prepared_popup_fonts(None)
    }

    pub(crate) fn with_prepared_popup_fonts(prepared: Option<PreparedPopupFonts>) -> Self {
        #[cfg(test)]
        RENDERER_CONSTRUCTIONS.with(|count| count.set(count.get() + 1));
        Self {
            font_collection: prepared
                .map_or_else(system_font_collection, |fonts| fonts.0.into_inner()),
            paint_cache: RefCell::default(),
            #[cfg(test)]
            paragraph_builds: std::cell::Cell::new(0),
        }
    }

    #[cfg(test)]
    pub(crate) fn construction_count() -> usize {
        RENDERER_CONSTRUCTIONS.with(std::cell::Cell::get)
    }

    pub(crate) fn clear(&mut self) {
        *self.paint_cache.get_mut() = PaintParagraphCache::default();
        self.font_collection.paragraph_cache_mut().reset();
        self.font_collection.clear_caches();
    }

    pub(crate) fn measure_plain(
        &self,
        text: &str,
        font_size: f32,
        width: RichTextWidth,
        direction: RichTextDirection,
    ) -> RichTextMetrics {
        if text.is_empty() {
            return RichTextMetrics::default();
        }
        let mut paragraph = self.plain_paragraph(text, font_size, Color::BLACK, direction);
        paragraph.layout(initial_layout_width(width));
        let measured_width = match width {
            RichTextWidth::Definite(limit) => paragraph.longest_line().min(limit.max(0.0)),
            RichTextWidth::MinContent => paragraph.min_intrinsic_width(),
            RichTextWidth::MaxContent => paragraph.max_intrinsic_width(),
        }
        .max(0.0)
        .ceil();
        if !matches!(width, RichTextWidth::Definite(_)) {
            paragraph.layout(measured_width.max(1.0));
        }
        RichTextMetrics {
            width: measured_width,
            height: paragraph.height().ceil(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_plain(
        &self,
        canvas: &Canvas,
        text: &str,
        font_size: f32,
        bounds: (f32, f32),
        color: Color,
        direction: RichTextDirection,
    ) {
        if text.is_empty() || !valid_paint_bounds(bounds) {
            return;
        }
        let mut paragraph = self.plain_paragraph(text, font_size, color, direction);
        paragraph.layout(bounds.0);
        canvas.save();
        canvas.clip_rect(
            skia_safe::Rect::from_xywh(0.0, 0.0, bounds.0, bounds.1),
            None,
            false,
        );
        paragraph.paint(
            canvas,
            (0.0, ((bounds.1 - paragraph.height()) / 2.0).max(0.0)),
        );
        canvas.restore();
    }

    fn plain_paragraph(
        &self,
        text: &str,
        font_size: f32,
        color: Color,
        direction: RichTextDirection,
    ) -> Paragraph {
        let mut text_style = TextStyle::new();
        text_style.set_font_families(&["sans-serif"]);
        text_style.set_font_size(font_size);
        text_style.set_color(color);
        text_style.set_height(1.2);
        text_style.set_height_override(true);
        let mut style = ParagraphStyle::new();
        style.set_text_style(&text_style);
        style.set_text_direction(match direction {
            RichTextDirection::LeftToRight => TextDirection::LTR,
            RichTextDirection::RightToLeft => TextDirection::RTL,
        });
        let mut builder = ParagraphBuilder::new(&style, self.font_collection.clone());
        let normalized = normalize_text_controls(text, TextControlPolicy::PreserveLineBreaks);
        builder.add_text(normalized.as_ref());
        builder.build()
    }

    pub(crate) fn measure(
        &self,
        content: &OwnedRichTextSpec,
        width: RichTextWidth,
        direction: RichTextDirection,
    ) -> RichTextMetrics {
        if owned_spec_is_empty(content) {
            return RichTextMetrics::default();
        }
        let mut paragraph = self.build_paragraph(content, Color::BLACK, direction);
        let layout_width = initial_layout_width(width);
        paragraph.layout(layout_width);
        finish_paragraph_measurement(paragraph, width)
    }

    pub(crate) fn draw(
        &self,
        canvas: &Canvas,
        content: &OwnedRichTextSpec,
        bounds: (f32, f32),
        fallback_color: Color,
        direction: RichTextDirection,
    ) {
        if !valid_paint_bounds(bounds) || owned_spec_is_empty(content) {
            return;
        }
        // Keep paint separate from measurement's second layout at rounded
        // measured width. Height and visual offsets remain paint-time inputs.
        let mut cache = self.paint_cache.borrow_mut();
        if let Some(index) = cache.entries.iter().position(|entry| {
            entry.width.to_bits() == bounds.0.to_bits()
                && entry.color == fallback_color
                && entry.direction == direction
                && entry.content == *content
        }) {
            let entry = cache
                .entries
                .remove(index)
                .expect("located cached paragraph");
            paint_paragraph(&entry.paragraph, canvas, bounds.1);
            cache.entries.push_back(entry);
            return;
        }
        let mut paragraph = self.build_paragraph(content, fallback_color, direction);
        paragraph.layout(bounds.0);
        paint_paragraph(&paragraph, canvas, bounds.1);
        let bytes = paint_spec_bytes(content);
        if bytes <= MAX_PAINT_ENTRY_BYTES {
            cache.insert(CachedPaintParagraph {
                content: content.clone(),
                width: bounds.0,
                color: fallback_color,
                direction,
                paragraph,
                bytes,
            });
        }
    }

    fn build_paragraph(
        &self,
        content: &OwnedRichTextSpec,
        fallback_color: Color,
        direction: RichTextDirection,
    ) -> Paragraph {
        #[cfg(test)]
        self.paragraph_builds.set(self.paragraph_builds.get() + 1);
        let defaults = resolve_rich_text_style(content.default_style(), None, fallback_color);
        let paragraph_style = paragraph_style(defaults, direction);
        let mut builder = ParagraphBuilder::new(&paragraph_style, self.font_collection.clone());
        for span in content.spans() {
            append_rich_text_span(
                &mut builder,
                span.text(),
                defaults,
                fallback_color,
                span.style(),
            );
        }
        builder.build()
    }
}

fn paint_paragraph(paragraph: &Paragraph, canvas: &Canvas, height: f32) {
    let vertical_offset = ((height - paragraph.height()) / 2.0).max(0.0);
    paragraph.paint(canvas, (0.0, vertical_offset));
}

fn append_rich_text_span(
    builder: &mut ParagraphBuilder,
    text: &str,
    defaults: ResolvedRichTextStyle,
    fallback_color: Color,
    overrides: &RichTextSpanStyle,
) {
    if text.is_empty() {
        return;
    }
    let resolved = resolve_span_style(defaults, fallback_color, overrides);
    let style = skia_text_style(resolved);
    builder.push_style(&style);
    builder.add_text(text);
    builder.pop();
}

fn paragraph_style(
    defaults: ResolvedRichTextStyle,
    direction: RichTextDirection,
) -> ParagraphStyle {
    let mut style = ParagraphStyle::new();
    style.set_text_style(&skia_text_style(defaults));
    style.set_text_direction(match direction {
        RichTextDirection::LeftToRight => TextDirection::LTR,
        RichTextDirection::RightToLeft => TextDirection::RTL,
    });
    style
}

fn skia_text_style(resolved: ResolvedRichTextStyle) -> TextStyle {
    let mut style = TextStyle::new();
    style.set_color(resolved.color);
    style.set_font_size(resolved.size);
    style.set_font_families(&["sans-serif"]);
    style.set_font_style(FontStyle::new(
        Weight::from(i32::from(resolved.weight)),
        Width::NORMAL,
        skia_slant(resolved.slant),
    ));
    if resolved.underline {
        style.set_decoration_type(TextDecoration::UNDERLINE);
        style.set_decoration_color(resolved.color);
    }
    style
}

fn resolve_rich_text_style(
    defaults: &RichTextStyle,
    overrides: Option<&RichTextSpanStyle>,
    fallback_color: Color,
) -> ResolvedRichTextStyle {
    let overrides = overrides.copied().unwrap_or_default();
    ResolvedRichTextStyle {
        size: overrides.size().unwrap_or(defaults.size()).get(),
        color: match overrides.color_override() {
            Some(Some(color)) => skia_color(color),
            Some(None) => fallback_color,
            None => defaults.color().map(skia_color).unwrap_or(fallback_color),
        },
        weight: overrides.weight().unwrap_or(defaults.weight()).get(),
        slant: overrides.slant().unwrap_or(defaults.slant()),
        underline: overrides.underline().unwrap_or(defaults.underline()),
    }
}

fn resolve_span_style(
    defaults: ResolvedRichTextStyle,
    fallback_color: Color,
    overrides: &RichTextSpanStyle,
) -> ResolvedRichTextStyle {
    ResolvedRichTextStyle {
        size: overrides
            .size()
            .map(|size| size.get())
            .unwrap_or(defaults.size),
        color: match overrides.color_override() {
            None => defaults.color,
            Some(Some(color)) => skia_color(color),
            Some(None) => fallback_color,
        },
        weight: overrides
            .weight()
            .map(|weight| weight.get())
            .unwrap_or(defaults.weight),
        slant: overrides.slant().unwrap_or(defaults.slant),
        underline: overrides.underline().unwrap_or(defaults.underline),
    }
}

fn finish_paragraph_measurement(mut paragraph: Paragraph, width: RichTextWidth) -> RichTextMetrics {
    let measured_width = match width {
        RichTextWidth::Definite(limit) => paragraph.longest_line().min(limit.max(0.0)),
        RichTextWidth::MinContent => paragraph.min_intrinsic_width(),
        RichTextWidth::MaxContent => paragraph.max_intrinsic_width(),
    }
    .max(0.0)
    .ceil();
    paragraph.layout(measured_width.max(1.0));
    RichTextMetrics {
        width: measured_width,
        height: paragraph.height().max(0.0).ceil(),
    }
}

fn initial_layout_width(width: RichTextWidth) -> f32 {
    match width {
        RichTextWidth::Definite(value) if value.is_finite() => value.max(0.0),
        RichTextWidth::Definite(_) => 0.0,
        RichTextWidth::MinContent | RichTextWidth::MaxContent => UNCONSTRAINED_PARAGRAPH_WIDTH,
    }
}

fn owned_spec_is_empty(content: &OwnedRichTextSpec) -> bool {
    content.spans().iter().all(|span| span.text().is_empty())
}

fn valid_paint_bounds(bounds: (f32, f32)) -> bool {
    bounds.0.is_finite() && bounds.1.is_finite() && bounds.0 > 0.0 && bounds.1 > 0.0
}

fn skia_color(color: RichTextColor) -> Color {
    Color::from_argb(color.alpha(), color.red(), color.green(), color.blue())
}

fn skia_slant(slant: RichTextSlant) -> Slant {
    match slant {
        RichTextSlant::Upright => Slant::Upright,
        RichTextSlant::Italic => Slant::Italic,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/rich_text_renderer_unit_tests.rs"]
mod tests;
