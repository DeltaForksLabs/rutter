// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, Paint, RRect, Rect, paint};

use crate::render::RichTextRenderer;
use crate::{Kbd, LayoutDirection, Theme, spacing};

const FONT_SIZE: f32 = 12.0;
const INLINE_PADDING: f32 = spacing::SM;
const BLOCK_PADDING: f32 = spacing::XS;
const KEY_GAP: f32 = spacing::XS;

struct Keycap<'a> {
    label: &'a str,
    row: usize,
    inline_offset: f32,
    width: f32,
}

/// A measured keycap group, shared by widgets and inline overlay content.
pub(crate) struct KbdLayout<'a> {
    caps: Vec<Keycap<'a>>,
    direction: LayoutDirection,
    cap_height: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl<'a> KbdLayout<'a> {
    /// Wraps in logical order within a content width; infinity allows one row.
    pub(crate) fn new(
        renderer: &RichTextRenderer,
        keys: Kbd<'a>,
        direction: LayoutDirection,
        max_width: f32,
    ) -> Self {
        Self::from_labels(
            renderer,
            keys.labels().iter().copied(),
            direction,
            max_width,
        )
    }

    pub(crate) fn from_labels(
        renderer: &RichTextRenderer,
        labels: impl Iterator<Item = &'a str>,
        direction: LayoutDirection,
        max_width: f32,
    ) -> Self {
        let mut layout = Self {
            caps: Vec::new(),
            direction,
            cap_height: 0.0,
            width: 0.0,
            height: 0.0,
        };
        if max_width.is_nan() || max_width <= 0.0 {
            return layout;
        }

        let (mut row, mut row_width) = (0, 0.0);
        for label in labels {
            let text = renderer.measure_single_line(label, FONT_SIZE, direction);
            let width = (text.width + 2.0 * INLINE_PADDING).min(max_width);
            let mut inline_offset = 0.0;
            if row_width > 0.0 {
                let next_offset = row_width + KEY_GAP;
                if next_offset + width <= max_width {
                    inline_offset = next_offset;
                } else {
                    row += 1;
                }
            }
            row_width = inline_offset + width;
            layout.width = layout.width.max(row_width);
            layout.cap_height = layout
                .cap_height
                .max(text.height.max(FONT_SIZE) + 2.0 * BLOCK_PADDING);
            layout.caps.push(Keycap {
                label,
                row,
                inline_offset,
                width,
            });
        }
        if !layout.caps.is_empty() {
            layout.height = layout.cap_height + row as f32 * (layout.cap_height + KEY_GAP);
        }
        layout
    }

    /// Paints at the physical top-left of the measured bounds. Short rows
    /// align at inline-start inside those bounds.
    pub(crate) fn paint(
        &self,
        canvas: &Canvas,
        renderer: &RichTextRenderer,
        origin: (f32, f32),
        theme: &Theme,
    ) {
        let mut fill = Paint::default();
        fill.set_anti_alias(true);
        // A content button can change the local foreground. Tint the actual
        // surface underneath instead of painting the window color over it.
        fill.set_color(Theme::alpha(theme.on_surface, 24));
        let mut border = Paint::default();
        border.set_anti_alias(true);
        border.set_style(paint::Style::Stroke);
        border.set_stroke_width(1.0);
        border.set_color(Theme::alpha(theme.on_surface, 100));

        for cap in &self.caps {
            let bounds = self.cap_bounds(cap, origin);
            let radius = theme.radius_sm;
            canvas.draw_rrect(RRect::new_rect_xy(bounds, radius, radius), &fill);
            if bounds.width() > 1.0 {
                let outline = bounds.with_inset((0.5, 0.5));
                let radius = (radius - 0.5).max(0.0);
                canvas.draw_rrect(RRect::new_rect_xy(outline, radius, radius), &border);
            }
            // Retain room for an ellipsis when the cap is narrower than its padding.
            let padding = INLINE_PADDING.min(bounds.width() * 0.25);
            renderer.draw_single_line_aligned(
                canvas,
                cap.label,
                FONT_SIZE,
                bounds.with_inset((padding, BLOCK_PADDING)),
                theme.on_surface,
                self.direction,
                TextAlign::Center,
            );
        }
    }

    fn cap_bounds(&self, cap: &Keycap<'_>, origin: (f32, f32)) -> Rect {
        Rect::from_xywh(
            origin.0
                + self
                    .direction
                    .inline_x(self.width, cap.inline_offset, cap.width),
            origin.1 + cap.row as f32 * (self.cap_height + KEY_GAP),
            cap.width,
            self.cap_height,
        )
    }
}

pub(crate) fn min_content_width(renderer: &RichTextRenderer, direction: LayoutDirection) -> f32 {
    // Allow the chord to shrink to one cap per row without requiring the
    // longest translated key to fit at its full width.
    renderer
        .measure_single_line("…", FONT_SIZE, direction)
        .width
        + 2.0 * INLINE_PADDING
}

/// Shared allocation for a field's text viewport and inline-end keycaps.
pub(crate) struct FieldKeyHint<'a> {
    caps: KbdLayout<'a>,
    pub(crate) text_width: f32,
    /// Extra physical-left inset, used by both painting and caret mapping in RTL.
    pub(crate) leading_text_inset: f32,
    origin: (f32, f32),
}

impl<'a> FieldKeyHint<'a> {
    pub(crate) fn new(
        renderer: &RichTextRenderer,
        keys: Kbd<'a>,
        direction: LayoutDirection,
        body: (f32, f32),
        spacing: f32,
    ) -> Option<Self> {
        let caps = KbdLayout::new(renderer, keys, direction, f32::INFINITY);
        let pad_x = spacing * 2.0;
        let available = body.0 - 2.0 * pad_x;
        let reserved = caps.width + crate::spacing::SM;
        let text_width = available - reserved;
        // Keep the chord on one line and leave a usable editor before showing it.
        if caps.width <= 0.0 || text_width < 72.0 || caps.height + 2.0 * BLOCK_PADDING > body.1 {
            return None;
        }
        let x = pad_x + direction.inline_x(available, available - caps.width, caps.width);
        let y = (body.1 - caps.height) / 2.0;
        Some(Self {
            caps,
            text_width,
            leading_text_inset: match direction {
                LayoutDirection::Ltr => 0.0,
                LayoutDirection::Rtl => reserved,
            },
            origin: (x, y),
        })
    }

    pub(crate) fn paint(
        &self,
        canvas: &Canvas,
        renderer: &RichTextRenderer,
        body_origin: (f32, f32),
        theme: &Theme,
    ) {
        let origin = (body_origin.0 + self.origin.0, body_origin.1 + self.origin.1);
        self.caps.paint(canvas, renderer, origin, theme);
    }
}

#[cfg(test)]
mod tests;
