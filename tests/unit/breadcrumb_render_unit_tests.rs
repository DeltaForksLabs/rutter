use super::*;
use crate::widgets::breadcrumb::geometry::BreadcrumbContext;
use crate::{BreadcrumbItem as Item, BreadcrumbModel};
use skia_safe::{Color, surfaces};

#[test]
fn breadcrumb_raster_text_separator_focus_and_ellipsis_stay_inside_allocation_at_each_scale() {
    let renderer = RichTextRenderer::default();
    let model = BreadcrumbModel::new(vec![
        Item::link(1, "Home / الرئيسية", ()),
        Item::group(
            2,
            "資料庫 Projects with a long name",
            vec![crate::DropdownMenuEntry::item("Open", ())],
        ),
        Item::link(3, "Navigation", ()),
        Item::current(4, "東京 القاهرة\nlong localized current page label"),
    ])
    .unwrap();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for width in [80.0, 320.0, 800.0] {
            for scale in [1.0, 1.5, 2.0] {
                for theme in [Theme::light(), Theme::dark()] {
                    let options =
                        BreadcrumbOptions::default().with_separator(BreadcrumbSeparator::Text {
                            text: "/",
                            rtl_text: Some("\\"),
                        });
                    let mut context = BreadcrumbContext::new(&model, &options);
                    context.measure(&renderer, direction);
                    let plan = context.plan(width);
                    let height = plan.height;
                    let mut surface = surfaces::raster_n32_premul((
                        ((width + 20.0) * scale) as i32,
                        ((height + 20.0) * scale) as i32,
                    ))
                    .unwrap();
                    let canvas = surface.canvas();
                    canvas.clear(Color::MAGENTA);
                    canvas.scale((scale, scale));
                    canvas.translate((10.0, 10.0));
                    draw(BreadcrumbPaint {
                        canvas,
                        renderer: &renderer,
                        model: &model,
                        options: &options,
                        plan: &plan,
                        owner: 42,
                        focus: Some(crate::widgets::breadcrumb::item_id(42, 1)),
                        mouse: Point::new(-1.0, -1.0),
                        theme: &theme,
                        direction,
                        effects: true,
                    });
                    let pixels = surface.peek_pixels().unwrap();
                    let mut ink = 0;
                    for y in 0..pixels.height() {
                        for x in 0..pixels.width() {
                            if pixels.get_color((x, y)) != Color::MAGENTA {
                                assert!(
                                    x as f32 >= 10.0 * scale - 1.0
                                        && x as f32 <= (width + 10.0) * scale + 1.0
                                );
                                assert!(
                                    y as f32 >= 10.0 * scale - 1.0
                                        && y as f32 <= (height + 10.0) * scale + 1.0
                                );
                                ink += 1;
                            }
                        }
                    }
                    assert!(ink > 0);
                    // The terminal label must actually paint, not merely fit a box.
                    let rect = plan.slots.last().unwrap().rect;
                    let current_ink =
                        ((rect.top + 10.0) * scale) as i32..((rect.bottom + 10.0) * scale) as i32;
                    assert!(current_ink.into_iter().any(|y| {
                        (((rect.left + 10.0) * scale) as i32..((rect.right + 10.0) * scale) as i32)
                            .any(|x| pixels.get_color((x, y)) != Color::MAGENTA)
                    }));
                }
            }
        }
    }
}

#[test]
fn breadcrumb_default_chevron_raster_mirrors_in_rtl() {
    let renderer = RichTextRenderer::default();
    let model =
        BreadcrumbModel::new(vec![Item::link(1, "Home", ()), Item::current(2, "Page")]).unwrap();
    let options = BreadcrumbOptions::default();
    let mut images = Vec::new();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut context = BreadcrumbContext::new(&model, &options);
        context.measure(&renderer, direction);
        let plan = context.plan(320.0);
        let mut surface = surfaces::raster_n32_premul((320, 32)).unwrap();
        surface.canvas().clear(Color::MAGENTA);
        draw(BreadcrumbPaint {
            canvas: surface.canvas(),
            renderer: &renderer,
            model: &model,
            options: &options,
            plan: &plan,
            owner: 42,
            focus: None,
            mouse: Point::new(-1.0, -1.0),
            theme: &Theme::light(),
            direction,
            effects: true,
        });
        let rect = plan.separators[0];
        let pixels = surface.peek_pixels().unwrap();
        images.push(
            (rect.left as i32..rect.right as i32)
                .map(|x| {
                    (0..32)
                        .map(|y| pixels.get_color((x, y)))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>(),
        );
    }
    images[1].reverse();
    for (ltr, rtl) in images[0].iter().flatten().zip(images[1].iter().flatten()) {
        // Skia's antialias coverage can differ by a couple of channel levels
        // under reflection; geometry and the direction of the mark must agree.
        assert!(ltr.r().abs_diff(rtl.r()) <= 3);
        assert!(ltr.g().abs_diff(rtl.g()) <= 3);
        assert!(ltr.b().abs_diff(rtl.b()) <= 3);
    }
}
