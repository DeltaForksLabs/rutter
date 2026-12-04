// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{ImageRenderCache, draw_focus_outline, draw_spinner_arc, draw_svg_image};
use crate::widgets::badge::{ART_SIZE, FONT_SIZE};
use crate::{Badge, BadgeAdornment, BadgeVariant, Theme, i18n::LayoutDirection, spacing};
use skia_safe::{Canvas, Contains, Paint, Point, Rect, paint};

pub(super) struct BadgePaint<'a, 'b, Msg> {
    pub canvas: &'a Canvas,
    pub cache: &'a mut ImageRenderCache,
    pub badge: &'a Badge<'b, Msg>,
    pub bounds: Rect,
    pub content: Rect,
    pub theme: &'a Theme,
    pub direction: LayoutDirection,
    pub mouse: Point,
    pub focused: bool,
    pub effects: bool,
    pub angle: f32,
    pub scale: f32,
}

pub(super) fn palette<Msg>(
    badge: &Badge<'_, Msg>,
    theme: &Theme,
) -> (skia_safe::Color, skia_safe::Color) {
    badge.colors.unwrap_or_else(|| match badge.variant {
        BadgeVariant::Primary => (theme.primary, theme.on_primary),
        BadgeVariant::Secondary => (Theme::alpha(theme.on_surface, 24), theme.on_surface),
        BadgeVariant::Success => (Theme::alpha(theme.success, 32), theme.on_surface),
        BadgeVariant::Danger => (Theme::alpha(theme.error, 32), theme.on_surface),
        BadgeVariant::Outline => (skia_safe::Color::TRANSPARENT, theme.on_surface),
    })
}

/// Partition the allocated content box once, in logical order. Very narrow
/// allocations shrink artwork rather than letting it overlap the label/peer slot.
pub(super) fn slots<Msg>(
    badge: &Badge<'_, Msg>,
    mut content: Rect,
    direction: LayoutDirection,
) -> (Rect, Option<Rect>, Option<Rect>) {
    let count = usize::from(badge.start != BadgeAdornment::None)
        + usize::from(badge.end != BadgeAdornment::None);
    // Keep full-size artwork at intrinsic width even for a one-character label.
    // Under constraints reserve one pixel for text before shrinking the slots.
    let slot_limit = if count == 0 {
        ART_SIZE
    } else {
        ((content.width() - count as f32 * spacing::XS - 1.0) / count as f32).max(0.0)
    };
    let art = ART_SIZE.min(content.height().max(0.0)).min(slot_limit);
    let mut take = |present: bool, start: bool| {
        if !present {
            return None;
        }
        let left = start != (direction == LayoutDirection::Rtl);
        let x = if left {
            content.left
        } else {
            content.right - art
        };
        let rect = Rect::from_xywh(x, content.center_y() - art / 2.0, art, art);
        let advance = (art + spacing::XS).min(content.width().max(0.0));
        if left {
            content.left += advance;
        } else {
            content.right -= advance;
        }
        Some(rect)
    };
    let start = take(badge.start != BadgeAdornment::None, true);
    let end = take(badge.end != BadgeAdornment::None, false);
    (content, start, end)
}

pub(super) fn draw<Msg>(input: BadgePaint<'_, '_, Msg>) {
    let BadgePaint {
        canvas,
        cache,
        badge,
        bounds,
        content,
        theme,
        direction,
        mouse,
        focused,
        effects,
        angle,
        scale,
    } = input;
    if bounds.is_empty() {
        return;
    }
    let radius = badge
        .radius
        .unwrap_or(theme.radius_sm)
        .min(bounds.width().min(bounds.height()) / 2.0);
    let (background, foreground) = palette(badge, theme);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    canvas.save();
    canvas.clip_rect(bounds, None, false);
    paint.set_color(background);
    canvas.draw_round_rect(bounds, radius, radius, &paint);
    if badge.is_interactive() && effects && bounds.contains(mouse) {
        paint.set_color(Theme::alpha(foreground, 24));
        canvas.draw_round_rect(bounds, radius, radius, &paint);
    }
    let border = badge.border.or_else(|| {
        (badge.variant == BadgeVariant::Outline)
            .then_some((Theme::alpha(theme.on_surface, 100), 1.0))
    });
    if let Some((color, width)) = border {
        let width = width.min(bounds.width().min(bounds.height()));
        if width > 0.0 {
            let mut outline = bounds;
            outline.inset((width / 2.0, width / 2.0));
            paint.set_color(color);
            paint.set_style(paint::Style::Stroke);
            paint.set_stroke_width(width);
            canvas.draw_round_rect(
                outline,
                (radius - width / 2.0).max(0.0),
                (radius - width / 2.0).max(0.0),
                &paint,
            );
        }
    }
    let (text, start, end) = slots(badge, content, direction);
    canvas.save();
    canvas.clip_rect(content, None, false);
    for (adornment, rect) in [(badge.start, start), (badge.end, end)] {
        let Some(rect) = rect.filter(|rect| !rect.is_empty()) else {
            continue;
        };
        match adornment {
            BadgeAdornment::None => {}
            BadgeAdornment::Svg(bytes) => {
                canvas.save();
                canvas.translate((rect.left, rect.top));
                draw_svg_image(
                    canvas,
                    bytes,
                    (rect.width(), rect.height()),
                    0.0,
                    scale,
                    cache,
                );
                canvas.restore();
            }
            BadgeAdornment::Spinner => {
                let radius = (rect.width().min(rect.height()) / 2.0 - 1.5).max(0.0);
                draw_spinner_arc(canvas, angle, rect.center(), radius, 2.0, foreground);
            }
        }
    }
    cache.rich_text_renderer().draw_single_line(
        canvas,
        badge.label(),
        FONT_SIZE,
        text,
        foreground,
        direction,
    );
    if badge.is_link() && text.width() > 0.0 {
        paint.set_style(paint::Style::Stroke);
        paint.set_stroke_width(1.0);
        paint.set_color(foreground);
        canvas.draw_line(
            (text.left, text.bottom - 1.0),
            (text.right, text.bottom - 1.0),
            &paint,
        );
    }
    canvas.restore();
    if badge.is_interactive() && effects && focused {
        let mut ring = bounds;
        ring.inset((
            2.0_f32.min(bounds.width() / 2.0),
            2.0_f32.min(bounds.height() / 2.0),
        ));
        draw_focus_outline(canvas, ring, radius, theme);
    }
    canvas.restore();
}

#[cfg(test)]
#[path = "../../tests/unit/badge_render_unit_tests.rs"]
mod tests;
