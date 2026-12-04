use super::*;
use skia_safe::{Color, EncodedImageFormat, surfaces};

fn encoded_face() -> Vec<u8> {
    let mut source = surfaces::raster_n32_premul((60, 20)).unwrap();
    source.canvas().clear(Color::RED);
    let mut paint = Paint::default();
    paint.set_color(Color::GREEN);
    source
        .canvas()
        .draw_rect(Rect::from_xywh(20.0, 0.0, 20.0, 20.0), &paint);
    source
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .unwrap()
        .as_bytes()
        .to_vec()
}

#[test]
fn avatar_raster_alternate_cover_and_circular_clip_reuse_source() {
    let bytes = encoded_face();
    let mut cache = ImageRenderCache::default();
    for scale in [1.0, 1.5, 2.0] {
        for theme in [Theme::dark(), Theme::light()] {
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                let mut surface =
                    surfaces::raster_n32_premul(((48.0 * scale) as i32, (48.0 * scale) as i32))
                        .unwrap();
                surface.canvas().clear(Color::TRANSPARENT);
                surface.canvas().scale((scale, scale));
                let avatar = Avatar::new("Profile")
                    .unwrap()
                    .with_image(b"invalid")
                    .with_alternate_image(&bytes);
                draw(AvatarPaint {
                    canvas: surface.canvas(),
                    cache: &mut cache,
                    avatar: &avatar,
                    bounds: Rect::from_xywh(0.0, 0.0, 48.0, 48.0),
                    theme: &theme,
                    direction,
                    focused: false,
                });
                let pixels = surface.peek_pixels().unwrap();
                assert_eq!(
                    pixels.get_color((pixels.width() / 2, pixels.height() / 2)),
                    Color::GREEN
                );
                assert_eq!(pixels.get_color((0, 0)), Color::TRANSPARENT);
            }
        }
    }
    let first = profile_image(&bytes, &mut cache).unwrap();
    let second = profile_image(&bytes, &mut cache).unwrap();
    assert_eq!(first.image.unique_id(), second.image.unique_id());
    assert_eq!(
        cache.avatar_validation(stable_bytes_hash(b"invalid")),
        Some(false)
    );
}

#[test]
fn avatar_raster_rejects_oversized_and_corrupt_payloads() {
    let valid = encoded_face();
    let corrupt = &valid[..valid.len() / 2];
    let oversized = vec![0; MAX_ENCODED_IMAGE_BYTES + 1];
    let mut cache = ImageRenderCache::default();
    for primary in [corrupt, oversized.as_slice(), b"broken".as_slice()] {
        assert!(profile_image(primary, &mut cache).is_none());
        let avatar = Avatar::new("Fallback")
            .unwrap()
            .with_image(primary)
            .with_alternate_image(&valid);
        let mut surface = surfaces::raster_n32_premul((48, 48)).unwrap();
        draw(AvatarPaint {
            canvas: surface.canvas(),
            cache: &mut cache,
            avatar: &avatar,
            bounds: Rect::from_xywh(0.0, 0.0, 48.0, 48.0),
            theme: &Theme::dark(),
            direction: LayoutDirection::Ltr,
            focused: false,
        });
        assert_eq!(
            surface.peek_pixels().unwrap().get_color((24, 24)),
            Color::GREEN
        );
    }
}

#[test]
fn avatar_decorations_stay_inside_all_presets_and_mirror() {
    for size in [24.0, 32.0, 48.0, 64.0, 96.0] {
        let bounds = Rect::from_xywh(0.0, 0.0, size, size);
        for fraction in [0.22, 0.4] {
            for top in [true, false] {
                let ltr = decoration_rect(bounds, LayoutDirection::Ltr, top, fraction);
                let rtl = decoration_rect(bounds, LayoutDirection::Rtl, top, fraction);
                assert!((ltr.left - (size - rtl.right)).abs() < 0.01);
                assert!(
                    ltr.left >= 0.0 && ltr.right <= size && ltr.top >= 0.0 && ltr.bottom <= size
                );
            }
        }
    }
}

#[test]
fn avatar_focus_ring_does_not_cover_status_or_notifications() {
    use crate::AvatarSize;

    let avatar = Avatar::new("Profile")
        .unwrap()
        .with_status(Color::GREEN, "Online")
        .unwrap()
        .with_notifications(128, "unread notifications")
        .unwrap();
    let mut cache = ImageRenderCache::default();
    for size in [
        AvatarSize::Small,
        AvatarSize::Medium,
        AvatarSize::Large,
        AvatarSize::ExtraLarge,
        AvatarSize::Hero,
    ] {
        let diameter = size.diameter();
        let bounds = Rect::from_wh(diameter, diameter);
        for theme in [Theme::dark(), Theme::light()] {
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                for scale in [1.0_f32, 1.5, 2.0] {
                    let extent = (diameter * scale) as i32;
                    let [mut normal, mut focused] = [false, true].map(|focused| {
                        let mut surface = surfaces::raster_n32_premul((extent, extent)).unwrap();
                        surface.canvas().clear(theme.surface);
                        surface.canvas().scale((scale, scale));
                        draw(AvatarPaint {
                            canvas: surface.canvas(),
                            cache: &mut cache,
                            avatar: &avatar,
                            bounds,
                            theme: &theme,
                            direction,
                            focused,
                        });
                        surface
                    });
                    let normal = normal.peek_pixels().unwrap();
                    let focused = focused.peek_pixels().unwrap();
                    let status = decoration_rect(bounds, direction, false, 0.22);
                    let notifications = decoration_rect(bounds, direction, true, 0.4);
                    let mut changed_badge_pixels = [0, 0];
                    let mut sample_counts = [0, 0];
                    for (index, badge) in [status, notifications].into_iter().enumerate() {
                        // Skip the anti-aliased edge, not the ring's intersection
                        // with the interior. Compare any text without assuming a font.
                        let radius = badge.width() / 2.0 - 1.0 / scale;
                        for y in 0..extent {
                            for x in 0..extent {
                                let dx = (x as f32 + 0.5) / scale - badge.center_x();
                                let dy = (y as f32 + 0.5) / scale - badge.center_y();
                                if dx * dx + dy * dy < radius * radius {
                                    sample_counts[index] += 1;
                                    changed_badge_pixels[index] += usize::from(
                                        normal.get_color((x, y)) != focused.get_color((x, y)),
                                    );
                                }
                            }
                        }
                    }
                    assert!(sample_counts.into_iter().all(|count| count > 0));
                    assert_eq!(
                        changed_badge_pixels,
                        [0, 0],
                        "focus changed status or notification pixels: {size:?}, {direction:?}, {scale}x"
                    );
                    // The ring is still visible on the opposite side.
                    let inset = (2.0 * scale) as i32;
                    let x = match direction {
                        LayoutDirection::Ltr => inset,
                        LayoutDirection::Rtl => extent - 1 - inset,
                    };
                    assert_ne!(
                        normal.get_color((x, extent / 2)),
                        focused.get_color((x, extent / 2))
                    );
                }
            }
        }
    }
}
