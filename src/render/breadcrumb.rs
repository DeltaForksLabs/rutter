// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{RichTextRenderer, draw_focus_outline};
use crate::widgets::breadcrumb::geometry::{
    BreadcrumbPlan, BreadcrumbTarget, GROUP_MARK_WIDTH, target_id,
};
use crate::{
    BreadcrumbModel, BreadcrumbOptions, BreadcrumbSeparator, i18n::LayoutDirection, spacing,
    theme::Theme,
};
use skia_safe::{Canvas, Contains, Paint, Point, Rect};

pub(super) struct BreadcrumbPaint<'a, 'b, Msg> {
    pub canvas: &'a Canvas,
    pub renderer: &'a RichTextRenderer,
    pub model: &'a BreadcrumbModel<'b, Msg>,
    pub options: &'a BreadcrumbOptions<'b>,
    pub plan: &'a BreadcrumbPlan,
    pub owner: u64,
    pub focus: Option<u64>,
    pub mouse: Point,
    pub theme: &'a Theme,
    pub direction: LayoutDirection,
    pub effects: bool,
}

pub(super) fn draw<Msg>(input: BreadcrumbPaint<'_, '_, Msg>) {
    let BreadcrumbPaint {
        canvas,
        renderer,
        model,
        options,
        plan,
        owner,
        focus,
        mouse,
        theme,
        direction,
        effects,
    } = input;
    for slot in &plan.slots {
        let (label, group, interactive, current) = match slot.target {
            BreadcrumbTarget::Overflow => ("…", false, true, false),
            BreadcrumbTarget::Item(index) => {
                let item = &model.items()[index];
                (
                    item.label(),
                    item.entries().is_some(),
                    item.interactive(),
                    item.is_current(),
                )
            }
        };
        let focused = effects && focus == Some(target_id(owner, model, slot.target));
        let hovered = effects && interactive && slot.rect.contains(mouse);
        let color = if current {
            theme.on_surface
        } else if interactive {
            theme.primary
        } else {
            Theme::alpha(theme.on_surface, 120)
        };
        if hovered || focused {
            let mut paint = Paint::default();
            paint.set_color(Theme::alpha(theme.primary, 24));
            canvas.draw_round_rect(slot.rect, theme.radius_sm, theme.radius_sm, &paint);
        }
        if focused {
            let mut outline = slot.rect;
            outline.inset((2.0_f32.min(outline.width() / 2.0), 2.0));
            draw_focus_outline(canvas, outline, theme.radius_sm, theme);
        }
        let mut text_rect = slot.rect;
        text_rect.inset((spacing::XS, 0.0));
        if group {
            let mark = if direction == LayoutDirection::Rtl {
                let mark = Rect::from_xywh(
                    text_rect.left,
                    text_rect.top,
                    GROUP_MARK_WIDTH,
                    text_rect.height(),
                );
                text_rect.left += GROUP_MARK_WIDTH;
                mark
            } else {
                text_rect.right -= GROUP_MARK_WIDTH;
                Rect::from_xywh(
                    text_rect.right,
                    text_rect.top,
                    GROUP_MARK_WIDTH,
                    text_rect.height(),
                )
            };
            renderer.draw_single_line(canvas, "⌄", options.font_size(), mark, color, direction);
        }
        renderer.draw_single_line(
            canvas,
            label,
            options.font_size(),
            text_rect,
            color,
            direction,
        );
        // Ancestors remain identifiable as links without relying on color.
        if interactive && !group && slot.rect.width() > 8.0 {
            let mut paint = Paint::default();
            paint.set_color(Theme::alpha(color, 140));
            paint.set_stroke_width(1.0);
            canvas.draw_line(
                (text_rect.left, text_rect.bottom - 5.0),
                (text_rect.right, text_rect.bottom - 5.0),
                &paint,
            );
        }
    }
    for rect in &plan.separators {
        match options.separator {
            BreadcrumbSeparator::Text { text, rtl_text } => renderer.draw_single_line(
                canvas,
                if direction == LayoutDirection::Rtl {
                    rtl_text.unwrap_or(text)
                } else {
                    text
                },
                options.font_size(),
                *rect,
                Theme::alpha(theme.on_surface, 140),
                direction,
            ),
            BreadcrumbSeparator::Chevron => {
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                paint.set_color(Theme::alpha(theme.on_surface, 140));
                paint.set_stroke_width(1.5);
                let sign = if direction == LayoutDirection::Rtl {
                    -1.0
                } else {
                    1.0
                };
                let center = rect.center();
                canvas.draw_line(
                    (center.x - sign * 2.0, center.y - 4.0),
                    (center.x + sign * 2.0, center.y),
                    &paint,
                );
                canvas.draw_line(
                    (center.x + sign * 2.0, center.y),
                    (center.x - sign * 2.0, center.y + 4.0),
                    &paint,
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/breadcrumb_render_unit_tests.rs"]
mod tests;
