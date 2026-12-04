use super::*;
use crate::layout::{build_layout_tree, compute_layout_with_renderer};
use crate::render::{RichTextRenderer, draw_widgets_with_cache};
use crate::{BadgeContext, Widget};
use cosmic_text::{FontSystem, SwashCache};
use skia_safe::{Color, Rect, surfaces};
use std::collections::HashMap;
use taffy::prelude::*;
use winit::dpi::PhysicalSize;

const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path fill="#ff0000" d="M0 0h6v12H0z"/><path fill="#0000ff" d="M6 0h6v12H6z"/></svg>"##;
const LABEL: &str =
    "Ready · القاهرة · 東京 · a long localized category\nwith a second line flattened";

#[test]
fn badge_intrinsic_shape_padding_and_interactive_allocations_are_consistent() {
    let renderer = RichTextRenderer::default();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let plain = Badge::<()>::new(LABEL).unwrap();
        let measured = BadgeContext::new(&plain).measure(&renderer, direction);
        let shaped = renderer.measure_single_line(LABEL, FONT_SIZE, direction);
        assert_eq!(measured.width, shaped.width);
        assert_eq!(measured.height, shaped.height);
        for interactive in [false, true] {
            for custom_padding in [false, true] {
                let badge = if interactive {
                    plain.clone().on_press(())
                } else {
                    plain.clone()
                };
                let widget = Widget::badge(
                    badge,
                    Style {
                        padding: if custom_padding {
                            taffy::Rect::length(10.0)
                        } else {
                            taffy::Rect::zero()
                        },
                        ..Default::default()
                    },
                );
                let mut tree = TaffyTree::new();
                let root = build_layout_tree(&mut tree, &widget, direction);
                compute_layout_with_renderer(
                    &mut tree,
                    root,
                    PhysicalSize::new(800, 100),
                    &renderer,
                );
                let layout = tree.layout(root).unwrap();
                let padding = if custom_padding { 10.0 } else { spacing::SM };
                assert_eq!(layout.padding.left, padding);
                assert!((layout.size.width - (shaped.width + padding * 2.0)).abs() <= 1.0);
                let height = shaped.height
                    + if custom_padding {
                        20.0
                    } else {
                        2.0 * spacing::XS
                    };
                assert!(
                    (layout.size.height
                        - if interactive {
                            height.max(32.0)
                        } else {
                            height
                        })
                    .abs()
                        <= 1.0
                );
            }
        }
    }
}

#[test]
fn badge_slots_mirror_logical_positions_without_overlap_even_under_tiny_constraints() {
    let badge = Badge::<()>::new("Status")
        .unwrap()
        .with_start(BadgeAdornment::Svg(SVG))
        .with_end(BadgeAdornment::Spinner);
    let short = Badge::<()>::new("A")
        .unwrap()
        .with_start(BadgeAdornment::Spinner)
        .with_end(BadgeAdornment::Spinner);
    let renderer = RichTextRenderer::default();
    let natural = BadgeContext::new(&short).measure(&renderer, LayoutDirection::Ltr);
    let (_, start, end) = slots(
        &short,
        Rect::from_xywh(0.0, 0.0, natural.width, natural.height),
        LayoutDirection::Ltr,
    );
    assert_eq!(start.unwrap().width(), ART_SIZE);
    assert_eq!(end.unwrap().width(), ART_SIZE);
    for width in [0.0, 8.0, 32.0, 80.0, 320.0, 800.0] {
        for height in [0.0, 4.0, 24.0, 32.0] {
            let bounds = Rect::from_xywh(0.0, 0.0, width, height);
            let (ltr_text, ltr_start, ltr_end) = slots(&badge, bounds, LayoutDirection::Ltr);
            let (rtl_text, rtl_start, rtl_end) = slots(&badge, bounds, LayoutDirection::Rtl);
            let (start, end) = (ltr_start.unwrap(), ltr_end.unwrap());
            assert!(start.right <= ltr_text.left && ltr_text.right <= end.left);
            assert!(ltr_text.width() >= 0.0);
            assert!((start.left - (width - rtl_start.unwrap().right)).abs() <= 1.0);
            assert!((end.left - (width - rtl_end.unwrap().right)).abs() <= 1.0);
            assert_eq!(ltr_text.width(), rtl_text.width());
        }
    }
}

#[test]
fn badge_raster_text_adornments_and_focus_are_bounded_both_themes_directions_and_scales() {
    let mut cache = ImageRenderCache::default();
    let constructions = RichTextRenderer::construction_count();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for width in [80.0, 320.0, 800.0] {
            for scale in [1.0, 1.5, 2.0] {
                for theme in [Theme::light(), Theme::dark()] {
                    for adornments in [false, true] {
                        let mut badge = Badge::new(LABEL)
                            .unwrap()
                            .with_variant(BadgeVariant::Primary)
                            .on_press(());
                        if adornments {
                            badge = badge
                                .with_start(BadgeAdornment::Svg(SVG))
                                .with_end(BadgeAdornment::Spinner);
                        }
                        let mut surface = surfaces::raster_n32_premul((
                            ((width + 20.0) * scale) as i32,
                            (52.0 * scale) as i32,
                        ))
                        .unwrap();
                        let canvas = surface.canvas();
                        canvas.clear(Color::MAGENTA);
                        canvas.scale((scale, scale));
                        canvas.translate((10.0, 10.0));
                        let bounds = Rect::from_xywh(0.0, 0.0, width, 32.0);
                        let content = Rect::from_xywh(8.0, 4.0, width - 16.0, 24.0);
                        draw(BadgePaint {
                            canvas,
                            cache: &mut cache,
                            badge: &badge,
                            bounds,
                            content,
                            theme: &theme,
                            direction,
                            mouse: Point::new(-1.0, -1.0),
                            focused: true,
                            effects: true,
                            angle: 37.0,
                            scale,
                        });
                        let pixels = surface.peek_pixels().unwrap();
                        for y in 0..pixels.height() {
                            for x in 0..pixels.width() {
                                if pixels.get_color((x, y)) != Color::MAGENTA {
                                    assert!(
                                        x as f32 >= 10.0 * scale - 1.0
                                            && x as f32 <= (width + 10.0) * scale + 1.0
                                    );
                                    assert!(
                                        y as f32 >= 10.0 * scale - 1.0
                                            && y as f32 <= 42.0 * scale + 1.0
                                    );
                                }
                            }
                        }
                        let (text, _, _) = slots(&badge, content, direction);
                        // Check foreground ink away from focus and adornments. A
                        // solid background alone cannot satisfy this regression.
                        assert!(
                            (((text.left + 10.0) * scale) as i32
                                ..((text.right + 10.0) * scale) as i32)
                                .any(|x| {
                                    (((text.top + 11.0) * scale) as i32
                                        ..((text.bottom + 9.0) * scale) as i32)
                                        .any(|y| {
                                            let color = pixels.get_color((x, y));
                                            color != theme.primary && color != Color::MAGENTA
                                        })
                                })
                        );
                    }
                }
            }
        }
    }
    assert_eq!(RichTextRenderer::construction_count(), constructions);
}

fn artwork_image(
    badge: &Badge<'_, ()>,
    direction: LayoutDirection,
    angle: f32,
    theme: &Theme,
    cache: &mut ImageRenderCache,
) -> Vec<Color> {
    let mut surface = surfaces::raster_n32_premul((160, 32)).unwrap();
    surface.canvas().clear(Color::WHITE);
    draw(BadgePaint {
        canvas: surface.canvas(),
        cache,
        badge,
        bounds: Rect::from_xywh(0.0, 0.0, 160.0, 32.0),
        content: Rect::from_xywh(8.0, 4.0, 144.0, 24.0),
        theme,
        direction,
        mouse: Point::new(-1.0, -1.0),
        focused: false,
        effects: false,
        angle,
        scale: 1.0,
    });
    let pixels = &surface.peek_pixels().unwrap();
    (0..32)
        .flat_map(|y| (0..160).map(move |x| pixels.get_color((x, y))))
        .collect()
}

#[test]
fn badge_svg_colors_orientation_malformed_sources_and_shared_spinner_phase() {
    let mut cache = ImageRenderCache::default();
    let theme = Theme::light();
    let base = Badge::<()>::new("Status")
        .unwrap()
        .with_colors(Color::WHITE, Color::BLACK);
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let badge = base
            .clone()
            .with_start(BadgeAdornment::Svg(SVG))
            .with_end(BadgeAdornment::Svg(SVG));
        let image = artwork_image(&badge, direction, 0.0, &theme, &mut cache);
        for left in [8, 140] {
            assert_eq!(image[16 * 160 + left + 2], Color::RED);
            assert_eq!(image[16 * 160 + left + 9], Color::BLUE);
        }
        let empty = base.clone().with_start(BadgeAdornment::Svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#,
        ));
        let expected = artwork_image(&empty, direction, 0.0, &theme, &mut cache);
        let oversized = vec![b' '; crate::render::svg::MAX_SVG_BYTES + 1];
        for source in [
            b"not SVG".as_slice(),
            b"<svg><broken",
            &[0xff, 0xfe],
            oversized.as_slice(),
        ] {
            let malformed = base.clone().with_start(BadgeAdornment::Svg(source));
            assert_eq!(
                artwork_image(&malformed, direction, 0.0, &theme, &mut cache),
                expected
            );
        }
        let spinner = base
            .clone()
            .with_start(BadgeAdornment::Spinner)
            .with_end(BadgeAdornment::Spinner);
        let image = artwork_image(&spinner, direction, 37.0, &theme, &mut cache);
        for y in 10..22 {
            for x in 0..12 {
                assert_eq!(image[y * 160 + 8 + x], image[y * 160 + 140 + x]);
            }
        }
        assert_ne!(
            image,
            artwork_image(&spinner, direction, 127.0, &theme, &mut cache)
        );
    }
}

#[test]
fn badge_theme_palette_is_resolved_at_paint_time_and_custom_pairs_override_it() {
    let mut cache = ImageRenderCache::default();
    for variant in [
        BadgeVariant::Primary,
        BadgeVariant::Secondary,
        BadgeVariant::Success,
        BadgeVariant::Danger,
        BadgeVariant::Outline,
    ] {
        let badge = Badge::<()>::new("Status").unwrap().with_variant(variant);
        assert_ne!(
            artwork_image(
                &badge,
                LayoutDirection::Ltr,
                0.0,
                &Theme::light(),
                &mut cache
            ),
            artwork_image(
                &badge,
                LayoutDirection::Ltr,
                0.0,
                &Theme::dark(),
                &mut cache
            )
        );
        let custom = badge
            .with_colors(Color::CYAN, Color::BLACK)
            .with_border(Color::RED, 1.0)
            .unwrap()
            .with_radius(0.0)
            .unwrap();
        assert_eq!(
            palette(&custom, &Theme::dark()),
            (Color::CYAN, Color::BLACK)
        );
        assert_eq!(
            artwork_image(
                &custom,
                LayoutDirection::Ltr,
                0.0,
                &Theme::light(),
                &mut cache
            ),
            artwork_image(
                &custom,
                LayoutDirection::Ltr,
                0.0,
                &Theme::dark(),
                &mut cache
            )
        );
    }
}

#[test]
fn badge_native_disabled_compositing_removes_hover_and_focus_effects() {
    let mut cache = ImageRenderCache::default();
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    for theme in [Theme::light(), Theme::dark()] {
        let widget = Widget::badge(
            Badge::new("Disabled")
                .unwrap()
                .with_variant(BadgeVariant::Primary)
                .on_press(()),
            Style {
                size: Size::from_lengths(120.0, 32.0),
                ..Default::default()
            },
        )
        .with_id(42)
        .enabled(false);
        let mut tree = TaffyTree::new();
        let root = build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
        compute_layout_with_renderer(
            &mut tree,
            root,
            PhysicalSize::new(320, 100),
            cache.rich_text_renderer(),
        );
        let mut images = Vec::new();
        for effects in [false, true] {
            let mut surface = surfaces::raster_n32_premul((120, 32)).unwrap();
            surface.canvas().clear(Color::TRANSPARENT);
            draw_widgets_with_cache(
                surface.canvas(),
                &tree,
                root,
                &widget,
                &mut fonts,
                &mut swash,
                if effects {
                    Point::new(5.0, 5.0)
                } else {
                    Point::new(-1.0, -1.0)
                },
                effects.then_some(42),
                &HashMap::new(),
                &HashMap::new(),
                &mut HashMap::new(),
                &mut Default::default(),
                &mut cache,
                true,
                &theme,
                1.0,
            );
            let pixels = &surface.peek_pixels().unwrap();
            assert_eq!(pixels.get_color((60, 2)).a(), theme.disabled_alpha());
            images.push(
                (0..32)
                    .flat_map(|y| (0..120).map(move |x| pixels.get_color((x, y))))
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(images[0], images[1]);
    }
}
