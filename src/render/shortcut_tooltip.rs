// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use skia_safe::{Canvas, Contains, Paint, Point, RRect, Rect};

use super::RichTextRenderer;
use super::kbd::KbdLayout;
use crate::{Kbd, LayoutDirection, Theme, spacing};

pub(super) struct Anchor {
    bounds: Rect,
    clip: Rect,
}

impl Anchor {
    pub(super) fn visible(
        canvas: &Canvas,
        mut bounds: Rect,
        mouse: Point,
        focused: bool,
    ) -> Option<Self> {
        if !focused && !bounds.contains(mouse) {
            return None;
        }
        // Map the live device clip back to this widget; Skia's local_clip_bounds
        // adds a one-device-pixel outset that would cut off edge-aligned content.
        let device_clip = Rect::from(canvas.device_clip_bounds()?);
        let (clip, _) = canvas
            .local_to_device_as_3x3()
            .invert()?
            .map_rect(device_clip);
        if !bounds.intersect(clip) || (!focused && !bounds.contains(mouse)) {
            return None;
        }
        Some(Self { bounds, clip })
    }

    fn popup_bounds(&self, size: (f32, f32), direction: LayoutDirection) -> Option<Rect> {
        let (width, height) = size;
        let x = self.bounds.left + direction.inline_x(self.bounds.width(), 0.0, width);
        let x = x.clamp(
            self.clip.left,
            (self.clip.right - width).max(self.clip.left),
        );
        let above = self.bounds.top - spacing::XS - height;
        let below = self.bounds.bottom + spacing::XS;
        let y = if above >= self.clip.top {
            above
        } else if below + height <= self.clip.bottom {
            below
        } else {
            // Do not cover the control, or show only part of a shortcut.
            return None;
        };
        Some(Rect::from_xywh(x, y, width, height))
    }
}

pub(super) fn draw(
    canvas: &Canvas,
    renderer: &RichTextRenderer,
    anchor: Anchor,
    text: &str,
    keys: Kbd<'_>,
    direction: LayoutDirection,
    theme: &Theme,
) {
    let padding = spacing::SM.min(anchor.clip.width() / 8.0);
    let max_width = anchor.clip.width() - 2.0 * padding;
    let mut caps = KbdLayout::new(renderer, keys, direction, f32::INFINITY);
    if caps.width > max_width {
        caps = KbdLayout::new(renderer, keys, direction, max_width);
    }
    let label = if text.is_empty() {
        Default::default()
    } else {
        renderer.measure_single_line(text, theme.font_small, direction)
    };
    if text.is_empty() && caps.height == 0.0 {
        return;
    }
    let label_width = label.width.min(max_width);
    let gap = if text.is_empty() || caps.height == 0.0 {
        0.0
    } else {
        spacing::XS
    };
    let stacked = label_width + gap + caps.width > max_width;
    let (width, height) = if stacked {
        (
            label_width.max(caps.width),
            label.height + gap + caps.height,
        )
    } else {
        (
            label_width + gap + caps.width,
            label.height.max(caps.height),
        )
    };
    let Some(popup) = anchor.popup_bounds(
        (width + 2.0 * padding, height + 2.0 * spacing::XS),
        direction,
    ) else {
        return;
    };

    let mut background = Paint::default();
    background.set_color(theme.on_surface);
    background.set_anti_alias(true);
    let radius = theme.radius_sm;
    canvas.draw_rrect(RRect::new_rect_xy(popup, radius, radius), &background);

    let content = popup.with_inset((padding, spacing::XS));
    // Put the label at inline-start and the chord at inline-end in either row layout.
    let label_x = content.left + direction.inline_x(width, 0.0, label_width);
    let label_y = content.top
        + if stacked {
            0.0
        } else {
            (height - label.height) / 2.0
        };
    renderer.draw_single_line(
        canvas,
        text,
        theme.font_small,
        Rect::from_xywh(label_x, label_y, label_width, label.height),
        theme.surface,
        direction,
    );
    let caps_x = content.left + direction.inline_x(width, width - caps.width, caps.width);
    let caps_y = content.top
        + if stacked {
            label.height + gap
        } else {
            (height - caps.height) / 2.0
        };
    caps.paint(
        canvas,
        renderer,
        (caps_x, caps_y),
        &Theme {
            on_surface: theme.surface,
            ..theme.clone()
        },
    );
}

#[cfg(test)]
mod tests;
