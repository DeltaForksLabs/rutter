// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use crate::{DrawerSide, Theme, spacing};
use skia_safe::{Canvas, Color4f, Paint, RRect, Rect, TileMode, gradient};

/// Shade only the free edge, using a narrow gradient strip instead of a
/// filtered layer so the shadow can follow the panel during a drag.
pub(super) fn draw_edge_shadow(
    canvas: &Canvas,
    host: Rect,
    shape: RRect,
    side: DrawerSide,
    theme: &Theme,
) {
    let panel = *shape.rect();
    if panel.is_empty() {
        return;
    }
    let depth = spacing::SM;
    let (band, near, far) = match side {
        DrawerSide::Top => (
            Rect::from_xywh(panel.left, panel.bottom, panel.width(), depth),
            (panel.left, panel.bottom),
            (panel.left, panel.bottom + depth),
        ),
        DrawerSide::Right => (
            Rect::from_xywh(panel.left - depth, panel.top, depth, panel.height()),
            (panel.left, panel.top),
            (panel.left - depth, panel.top),
        ),
        DrawerSide::Bottom => (
            Rect::from_xywh(panel.left, panel.top - depth, panel.width(), depth),
            (panel.left, panel.top),
            (panel.left, panel.top - depth),
        ),
        DrawerSide::Left => (
            Rect::from_xywh(panel.right, panel.top, depth, panel.height()),
            (panel.right, panel.top),
            (panel.right + depth, panel.top),
        ),
    };
    let mut visible_band = band;
    if !visible_band.intersect(host) {
        return;
    }

    // A slightly stronger alpha on dark surfaces stays legible over the dimmed backdrop.
    let opacity = if super::color_luminance(theme.surface) > 0.5 {
        0.20
    } else {
        0.38
    };
    let colors = [opacity, opacity * 0.3, 0.0].map(|alpha| Color4f::new(0.0, 0.0, 0.0, alpha));
    let gradient = gradient::Gradient::new(
        gradient::Colors::new_evenly_spaced(&colors, TileMode::Clamp, None),
        gradient::Interpolation::default(),
    );
    if let Some(shader) = gradient::shaders::linear_gradient((near, far), &gradient, None) {
        let mut paint = Paint::default();
        paint.set_shader(shader);
        if shape.is_rect() {
            canvas.draw_rect(visible_band, &paint);
        } else {
            // Extend just the free edge and subtract the panel itself. This
            // follows both curved corners without a blur or an offscreen layer.
            let radii = shape.simple_radii();
            let outer = RRect::new_rect_xy(Rect::join2(panel, band), radii.x, radii.y);
            paint.set_anti_alias(true);
            canvas.save();
            canvas.clip_rect(host, None, false);
            canvas.draw_drrect(outer, shape, &paint);
            canvas.restore();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{build_taffy_tree, compute_layout};
    use crate::render::{RichTextRenderer, draw_widgets, text::TextBufferCache};
    use crate::widget::drawer::DrawerPanel;
    use crate::{DrawerOptions, Widget};
    use cosmic_text::{FontSystem, SwashCache};
    use skia_safe::{Color, surfaces};
    use std::{cell::RefCell, collections::HashMap, rc::Rc};
    use taffy::prelude::{Size, Style, TaffyTree};
    use winit::dpi::PhysicalSize;

    #[test]
    fn drawer_shadow_fades_at_the_free_edge_and_respects_host_bounds() {
        for (side, panel, edge, outward) in [
            (
                DrawerSide::Top,
                Rect::new(8.0, 8.0, 60.0, 45.0),
                (32.0, 45.0),
                (0.0, 1.0),
            ),
            (
                DrawerSide::Right,
                Rect::new(38.0, 8.0, 60.0, 52.0),
                (38.0, 32.0),
                (-1.0, 0.0),
            ),
            (
                DrawerSide::Bottom,
                Rect::new(8.0, 38.0, 60.0, 52.0),
                (32.0, 38.0),
                (0.0, -1.0),
            ),
            (
                DrawerSide::Left,
                Rect::new(8.0, 8.0, 34.0, 52.0),
                (34.0, 32.0),
                (1.0, 0.0),
            ),
        ] {
            let host = Rect::new(8.0, 8.0, 60.0, 52.0);
            for theme in [Theme::light(), Theme::dark()] {
                for (scale, radius) in [
                    (1.0_f32, 0.0),
                    (1.5, 0.0),
                    (2.0, 0.0),
                    (1.5, 8.0),
                    (2.0, 8.0),
                ] {
                    let size = (72.0 * scale) as i32;
                    let mut surface = surfaces::raster_n32_premul((size, size)).unwrap();
                    surface.canvas().clear(Color::TRANSPARENT);
                    surface.canvas().scale((scale, scale));
                    draw_edge_shadow(
                        surface.canvas(),
                        host,
                        RRect::new_rect_xy(panel, radius, radius),
                        side,
                        &theme,
                    );
                    let pixels = surface.peek_pixels().unwrap();
                    let alpha = |x: f32, y: f32| {
                        pixels
                            .get_color(((x * scale) as i32, (y * scale) as i32))
                            .a()
                    };
                    let at = |distance: f32| {
                        alpha(edge.0 + outward.0 * distance, edge.1 + outward.1 * distance)
                    };
                    assert!(at(1.0) > at(4.0) && at(4.0) > 0, "{side:?} at {scale}x");
                    assert_eq!(at(-2.0), 0, "panel interior is untouched");
                    assert_eq!(
                        at(spacing::SM + 1.0),
                        0,
                        "shadow stays narrow and inside the host"
                    );
                    if side == DrawerSide::Top {
                        assert_eq!(at(7.25), 0, "host cuts off the last part of the gradient");
                    }
                    assert_eq!(alpha(6.0, 6.0), 0);
                }
            }
        }
    }

    #[test]
    fn drawer_rounds_fill_and_clips_content_only_when_floating() {
        let fonts = Rc::new(RefCell::new(FontSystem::new()));
        let renderer = RichTextRenderer::default();
        let states = HashMap::new();
        for ((w, h), scale, theme) in [
            ((320, 120), 1.0_f32, Theme::light()),
            ((320, 120), 1.5, Theme::dark()),
            ((800, 360), 2.0, Theme::light()),
        ] {
            for side in [
                DrawerSide::Left,
                DrawerSide::Right,
                DrawerSide::Top,
                DrawerSide::Bottom,
            ] {
                for (floating, child_color) in [
                    (false, Some(Color::BLUE)),
                    (true, None),
                    (true, Some(Color::BLUE)),
                ] {
                    let fill = Style {
                        size: Size::percent(1.0),
                        ..Style::default()
                    };
                    let panel = Widget::drawer(
                        "Test drawer",
                        true,
                        DrawerOptions {
                            side,
                            floating,
                            modal: false,
                            swipe_handle: false,
                            ..Default::default()
                        },
                        Widget::Container {
                            child: Box::new(Widget::Spacer {
                                style: Style::default(),
                            }),
                            style: fill.clone(),
                            color: child_color,
                            radius: 0.0,
                        },
                        |_| (),
                    );
                    let view = Widget::Column {
                        children: vec![panel],
                        style: fill,
                    };
                    let mut tree = TaffyTree::new();
                    let root = build_taffy_tree(&mut tree, &view, fonts.clone(), &states);
                    compute_layout(
                        &mut tree,
                        root,
                        PhysicalSize::new(w, h),
                        fonts.clone(),
                        &renderer,
                    );
                    let host = tree.child_at_index(root, 0).unwrap();
                    let panel = DrawerPanel::get(&tree, host, (0.0, 0.0).into())
                        .unwrap()
                        .rect;
                    let mut surface = surfaces::raster_n32_premul((
                        (w as f32 * scale) as i32,
                        (h as f32 * scale) as i32,
                    ))
                    .unwrap();
                    let canvas = surface.canvas();
                    canvas.clear(Color::TRANSPARENT);
                    canvas.scale((scale, scale));
                    draw_widgets(
                        canvas,
                        &tree,
                        root,
                        &view,
                        &mut fonts.borrow_mut(),
                        &mut SwashCache::new(),
                        (-1.0, -1.0).into(),
                        None,
                        &HashMap::new(),
                        &states,
                        &mut HashMap::new(),
                        &mut TextBufferCache::default(),
                        false,
                        &theme,
                        scale,
                    );
                    let pixels = surface.peek_pixels().unwrap();
                    let sample =
                        |x: f32, y: f32| pixels.get_color(((x * scale) as i32, (y * scale) as i32));
                    let interior = child_color.unwrap_or(theme.surface);
                    for x in [panel.left + 0.5, panel.right - 0.5] {
                        for y in [panel.top + 0.5, panel.bottom - 0.5] {
                            if floating {
                                let corner = sample(x, y);
                                assert_eq!(
                                    (corner.r(), corner.g(), corner.b()),
                                    (0, 0, 0),
                                    "only the shadow may paint a rounded corner on {side:?} at {scale}×"
                                );
                            } else {
                                assert_eq!(sample(x, y), interior, "docked corners stay square");
                            }
                        }
                    }
                    assert_eq!(sample(panel.center_x(), panel.center_y()), interior);
                    assert_eq!(sample(panel.center_x(), panel.top + 0.5), interior);
                }
            }
        }
    }
}
