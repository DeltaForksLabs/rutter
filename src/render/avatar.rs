// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{
    ImageRenderCache, cached_raster_image, draw_focus_outline, image::MAX_ENCODED_IMAGE_BYTES,
    stable_bytes_hash,
};
use crate::{Avatar, Theme, i18n::LayoutDirection};
use skia_safe::{Canvas, ClipOp, Paint, RRect, Rect, textlayout::TextAlign};

pub(crate) fn content_rect(layout: &taffy::Layout) -> Rect {
    let left = layout.padding.left + layout.border.left;
    let top = layout.padding.top + layout.border.top;
    Rect::new(
        left,
        top,
        (layout.size.width - layout.padding.right - layout.border.right).max(left),
        (layout.size.height - layout.padding.bottom - layout.border.bottom).max(top),
    )
}

/// Profile validation forces pixel decoding: Skia's encoded Image can accept a
/// header whose payload fails later during painting. Keep the shared source cache
/// and a bounded success/failure memo; no source bytes are retained by this memo.
fn profile_image(
    bytes: &[u8],
    cache: &mut ImageRenderCache,
) -> Option<super::image::RutterDecodedImage> {
    if bytes.len() > MAX_ENCODED_IMAGE_BYTES {
        return None;
    }
    let key = stable_bytes_hash(bytes);
    match cache.avatar_validation(key) {
        Some(false) => return None,
        Some(true) => return cached_raster_image(bytes, cache),
        None => {}
    }
    let decoded = cached_raster_image(bytes, cache).and_then(|mut decoded| {
        let mut codec = skia_safe::Codec::from_data(skia_safe::Data::new_copy(bytes))?;
        let info = skia_safe::ImageInfo::new_n32_premul((decoded.width, decoded.height), None);
        let row_bytes = info.min_row_bytes();
        let mut pixels = vec![0; info.compute_byte_size(row_bytes)];
        if codec.get_pixels_with_options(&info, &mut pixels, row_bytes, None)
            != skia_safe::codec::Result::Success
        {
            return None;
        }
        decoded.image = skia_safe::images::raster_from_data(
            &info,
            skia_safe::Data::new_copy(&pixels),
            row_bytes,
        )?;
        cache.insert_raster_image(key, decoded.clone());
        Some(decoded)
    });
    cache.insert_avatar_validation(key, decoded.is_some());
    decoded
}

pub(super) struct AvatarPaint<'a, 'b> {
    pub canvas: &'a Canvas,
    pub cache: &'a mut ImageRenderCache,
    pub avatar: &'a Avatar<'b>,
    pub bounds: Rect,
    pub theme: &'a Theme,
    pub direction: LayoutDirection,
    pub focused: bool,
}

pub(super) fn draw(input: AvatarPaint<'_, '_>) {
    let AvatarPaint {
        canvas,
        cache,
        avatar,
        bounds,
        theme,
        direction,
        focused,
    } = input;
    if bounds.is_empty() {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(Theme::alpha(theme.on_surface, 28));
    canvas.save();
    canvas.clip_rrect(RRect::new_oval(bounds), None, true);
    canvas.draw_oval(bounds, &paint);
    let image = avatar
        .primary
        .and_then(|bytes| profile_image(bytes, cache))
        .or_else(|| {
            avatar
                .alternate
                .and_then(|bytes| profile_image(bytes, cache))
        });
    if let Some(decoded) = image {
        let scale =
            (bounds.width() / decoded.width as f32).max(bounds.height() / decoded.height as f32);
        canvas.save();
        canvas.translate((
            bounds.center_x() - decoded.width as f32 * scale / 2.0,
            bounds.center_y() - decoded.height as f32 * scale / 2.0,
        ));
        canvas.scale((scale, scale));
        canvas.draw_image(&decoded.image, (0.0, 0.0), None);
        canvas.restore();
    } else if let Some(initials) = avatar.initials {
        let mut text = bounds;
        text.inset((bounds.width() * 0.12, 0.0));
        cache.rich_text_renderer().draw_single_line_aligned(
            canvas,
            initials,
            bounds.height() * 0.34,
            text,
            theme.on_surface,
            direction,
            TextAlign::Center,
        );
    } else {
        paint.set_color(Theme::alpha(theme.on_surface, 180));
        let d = bounds.width();
        canvas.draw_circle((bounds.center_x(), bounds.top + d * 0.36), d * 0.16, &paint);
        canvas.draw_oval(
            Rect::from_xywh(
                bounds.left + d * 0.19,
                bounds.top + d * 0.58,
                d * 0.62,
                d * 0.54,
            ),
            &paint,
        );
    }
    canvas.restore();
    let status = avatar
        .status
        .map(|(color, _)| (color, decoration_rect(bounds, direction, false, 0.22)));
    let notifications = avatar
        .notifications
        .map(|(count, _)| (count, decoration_rect(bounds, direction, true, 0.4)));
    if focused {
        let mut ring = bounds;
        ring.inset((2.0, 2.0));
        // Keep the focus cue around the portrait without letting it show over
        // or through the decorations, even with translucent custom colors.
        canvas.save();
        if let Some((_, rect)) = status {
            canvas.clip_rrect(
                RRect::new_oval(rect.with_outset((1.0, 1.0))),
                ClipOp::Difference,
                true,
            );
        }
        if let Some((_, rect)) = notifications {
            canvas.clip_rrect(RRect::new_oval(rect), ClipOp::Difference, true);
        }
        draw_focus_outline(canvas, ring, ring.width() / 2.0, theme);
        canvas.restore();
    }
    if let Some((color, rect)) = status {
        paint.set_color(theme.surface);
        canvas.draw_oval(rect.with_outset((1.0, 1.0)), &paint);
        paint.set_color(color);
        canvas.draw_oval(rect, &paint);
    }
    if let Some((count, rect)) = notifications {
        paint.set_color(theme.error);
        canvas.draw_oval(rect, &paint);
        let label = if count > 99 {
            "99+".to_owned()
        } else {
            count.to_string()
        };
        cache.rich_text_renderer().draw_single_line_aligned(
            canvas,
            &label,
            rect.height() * 0.42,
            rect,
            theme.on_primary,
            direction,
            TextAlign::Center,
        );
    }
}

/// Decorations stay within the portrait allocation, at logical end. The small
/// status outline reserves a one-pixel inset rather than bleeding into peers.
pub(crate) fn decoration_rect(
    bounds: Rect,
    direction: LayoutDirection,
    top: bool,
    fraction: f32,
) -> Rect {
    let d = bounds.width() * fraction;
    let x = if direction == LayoutDirection::Rtl {
        bounds.left + 1.0
    } else {
        bounds.right - d - 1.0
    };
    let y = if top {
        bounds.top + 1.0
    } else {
        bounds.bottom - d - 1.0
    };
    Rect::from_xywh(x, y, d, d)
}

pub(super) fn draw_counter(
    canvas: &Canvas,
    cache: &mut ImageRenderCache,
    label: &str,
    bounds: Rect,
    theme: &Theme,
    direction: LayoutDirection,
) {
    if bounds.is_empty() {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(Theme::alpha(theme.on_surface, 28));
    canvas.draw_oval(bounds, &paint);
    // Fit the whole omitted count rather than dropping digits or overflowing.
    let renderer = cache.rich_text_renderer();
    let size = bounds.height() * 0.30;
    let measured = renderer.measure_single_line(label, size, direction).width;
    let size = size * (bounds.width() * 0.8 / measured.max(1.0)).min(1.0);
    renderer.draw_single_line_aligned(
        canvas,
        label,
        size,
        bounds,
        theme.on_surface,
        direction,
        TextAlign::Center,
    );
}

#[cfg(test)]
#[path = "../../tests/unit/avatar_render_unit_tests.rs"]
mod tests;
