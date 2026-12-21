// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Paints cosmic-text layout runs from device-resolution Swash glyph bitmaps.

use cosmic_text::{FontSystem, LayoutRun, SwashCache, SwashContent, SwashImage};
use skia_safe::{AlphaType, Canvas, Color, ColorType, Data, ImageInfo, Paint, Point, Rect, images};

/// Paints shaped runs at a logical `origin` on a canvas already scaled by `scale`.
///
/// Swash rasterizes at device resolution. Mask glyphs use `color`; color glyphs
/// retain their intrinsic colors.
pub fn render_text_runs<'a>(
    canvas: &Canvas,
    runs: impl Iterator<Item = LayoutRun<'a>>,
    origin: Point,
    color: Color,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    scale: f32,
) {
    let mut color_paint = Paint::default();
    color_paint.set_anti_alias(true);
    let mut mask_paint = color_paint.clone();
    mask_paint.set_color(color);

    for run in runs {
        // cosmic-text scales the glyph-local coordinates but expects its
        // offset to be physical already, including the line baseline.
        let offset = (origin.x * scale, (origin.y + run.line_y) * scale);
        for glyph in run.glyphs {
            let physical = glyph.physical(offset, scale);
            if let Some(image) = swash.get_image(fs, physical.cache_key) {
                draw_glyph(
                    canvas,
                    image,
                    (physical.x, physical.y),
                    scale,
                    &mask_paint,
                    &color_paint,
                );
            }
        }
    }
}

fn draw_glyph(
    canvas: &Canvas,
    image: &SwashImage,
    baseline: (i32, i32),
    scale: f32,
    mask_paint: &Paint,
    color_paint: &Paint,
) {
    let placement = image.placement;
    if placement.width == 0 || placement.height == 0 {
        return;
    }
    let size = (placement.width as i32, placement.height as i32);
    let (info, paint) = match image.content {
        SwashContent::Color => (
            ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None),
            color_paint,
        ),
        // Swash is configured for alpha; retain the existing alpha-only fallback
        // for subpixel bitmaps rather than blending RGB coverage as color.
        SwashContent::Mask | SwashContent::SubpixelMask => (ImageInfo::new_a8(size), mask_paint),
    };
    let Some(bytes) = image.data.get(..info.compute_min_byte_size()) else {
        return;
    };
    let Some(bitmap) = images::raster_from_data(&info, Data::new_copy(bytes), info.min_row_bytes())
    else {
        return;
    };

    // The canvas maps logical pixels to device pixels. Convert both the
    // destination origin and extent, otherwise the glyph gets scaled twice.
    let destination = Rect::from_xywh(
        (baseline.0 + placement.left) as f32 / scale,
        (baseline.1 - placement.top) as f32 / scale,
        placement.width as f32 / scale,
        placement.height as f32 / scale,
    );
    canvas.draw_image_rect(&bitmap, None, destination, paint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn hidpi_glyph_bitmaps_keep_logical_size_and_color_for_every_content_type() {
        let mut mask_paint = Paint::default();
        mask_paint.set_color(Color::BLUE);
        let color_paint = Paint::default();

        for scale in [1.0, 1.5, 2.0] {
            let device = |logical: f32| (logical * scale) as i32;
            let (width, height) = (device(8.0), device(6.0));
            for content in [
                SwashContent::Mask,
                SwashContent::Color,
                SwashContent::SubpixelMask,
            ] {
                let mut glyph = SwashImage::new();
                glyph.placement.width = width as u32;
                glyph.placement.height = height as u32;
                glyph.placement.left = -device(2.0);
                glyph.placement.top = device(4.0);
                glyph.content = content;
                let (bytes, expected) = match content {
                    SwashContent::Mask => (&[255][..], Color::BLUE),
                    SwashContent::Color => (&[255, 0, 0, 255][..], Color::RED),
                    SwashContent::SubpixelMask => (&[255; 4][..], Color::BLUE),
                };
                glyph.data = bytes.repeat((width * height) as usize);
                let mut surface =
                    surfaces::raster_n32_premul((device(52.0), device(48.0))).unwrap();
                surface.canvas().clear(Color::TRANSPARENT);
                surface.canvas().scale((scale, scale));
                draw_glyph(
                    surface.canvas(),
                    &glyph,
                    (device(20.0), device(24.0)),
                    scale,
                    &mask_paint,
                    &color_paint,
                );
                let pixels = surface.peek_pixels().unwrap();
                for y in 0..pixels.height() {
                    for x in 0..pixels.width() {
                        let inside = (device(18.0)..device(26.0)).contains(&x)
                            && (device(20.0)..device(26.0)).contains(&y);
                        assert_eq!(
                            pixels.get_color((x, y)),
                            if inside { expected } else { Color::TRANSPARENT },
                            "{content:?} at {scale}x: physical pixel ({x}, {y})",
                        );
                    }
                }
            }
        }
    }
}
