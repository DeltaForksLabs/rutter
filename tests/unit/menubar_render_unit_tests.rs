use super::*;
use crate::layout::{build_taffy_tree_with_direction, compute_layout};
use crate::{MenubarMenu, MenubarModel, MenubarOptions, Widget};
use skia_safe::{Color, surfaces};
use std::{cell::RefCell, rc::Rc};
use taffy::prelude::{Size, Style, TaffyTree};

#[test]
fn menubar_raster_localized_labels_focus_disabled_and_scroll_clip_both_themes_and_scales() {
    let fonts = Rc::new(RefCell::new(cosmic_text::FontSystem::new()));
    let renderer = RichTextRenderer::default();
    let model = MenubarModel::<()>::new(vec![
        MenubarMenu::new(1, "File / ملف", vec![]),
        MenubarMenu::new(2, "Disabled", vec![]).enabled(false),
        MenubarMenu::new(3, "A long localized title / قائمة تحرير المستندات", vec![]),
    ])
    .unwrap();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for width in [80.0, 320.0, 800.0] {
            let widget = Widget::menubar(
                model.clone(),
                MenubarOptions::default(),
                Style {
                    size: Size::from_lengths(width, 32.0),
                    ..Default::default()
                },
            )
            .with_id(42);
            let states = HashMap::from([(
                42,
                WidgetState::Menubar(crate::widgets::menubar::MenubarState {
                    active: Some(3),
                    ..Default::default()
                }),
            )]);
            let mut tree = TaffyTree::new();
            let root = build_taffy_tree_with_direction(
                &mut tree,
                &widget,
                fonts.clone(),
                &states,
                direction,
            );
            compute_layout(
                &mut tree,
                root,
                winit::dpi::PhysicalSize::new(width as u32, 32),
                fonts.clone(),
                &renderer,
            );
            let plan =
                crate::widgets::menubar::geometry::plan_for_node(&tree, root, 42, &states).unwrap();
            for scale in [1.0, 1.5, 2.0] {
                for theme in [Theme::light(), Theme::dark()] {
                    let mut surface = surfaces::raster_n32_premul((
                        ((width + 20.0) * scale) as i32,
                        (52.0 * scale) as i32,
                    ))
                    .unwrap();
                    let canvas = surface.canvas();
                    canvas.clear(Color::MAGENTA);
                    canvas.scale((scale, scale));
                    canvas.translate((10.0, 10.0));
                    draw(MenubarPaint {
                        canvas,
                        renderer: &renderer,
                        model: &model,
                        plan: &plan,
                        owner: 42,
                        focus: Some(menu_id(42, 3)),
                        mouse: Point::new(-1.0, -1.0),
                        theme: &theme,
                        direction,
                        effects: true,
                        states: &states,
                    });
                    let pixels = surface.peek_pixels().unwrap();
                    if let Some(scroll) = plan.scroll {
                        for control in scroll.controls {
                            assert!(matches!(crate::render::hit_test::hit_test_with_resources(
                                &widget, &tree, root, control.rect.center(), Point::new(0.0, 0.0),
                                &states, &crate::render::RichTextResources::new(Some(&renderer)),
                            ), Some(crate::render::hit_test::HitResult::MenubarScroll { owner: 42, forward }) if forward == control.forward));
                            // Sample inside the control, excluding rounded corners:
                            // a background rectangle alone cannot prove arrow paint.
                            let center = control.rect.center();
                            assert!(
                                (((center.x + 5.0) * scale) as i32
                                    ..((center.x + 15.0) * scale) as i32)
                                    .any(|x| {
                                        (((center.y + 5.0) * scale) as i32
                                            ..((center.y + 15.0) * scale) as i32)
                                            .any(|y| pixels.get_color((x, y)) != theme.surface)
                                    })
                            );
                        }
                    }
                    let mut ink = 0;
                    for y in 0..pixels.height() {
                        for x in 0..pixels.width() {
                            if pixels.get_color((x, y)) == Color::MAGENTA {
                                continue;
                            }
                            assert!(
                                x as f32 >= 10.0 * scale - 1.0
                                    && x as f32 <= (width + 10.0) * scale + 1.0
                            );
                            assert!(
                                y as f32 >= 10.0 * scale - 1.0 && y as f32 <= 42.0 * scale + 1.0
                            );
                            ink += 1;
                        }
                    }
                    assert!(ink > 0);
                    // Remove focus/background so a passing rectangle alone cannot
                    // substitute for actually painting localized text.
                    surface.canvas().clear(Color::MAGENTA);
                    draw(MenubarPaint {
                        canvas: surface.canvas(),
                        renderer: &renderer,
                        model: &model,
                        plan: &plan,
                        owner: 42,
                        focus: None,
                        mouse: Point::new(-1.0, -1.0),
                        theme: &theme,
                        direction,
                        effects: false,
                        states: &states,
                    });
                    let pixels = surface.peek_pixels().unwrap();
                    let text_bounds = plan.clip.with_offset((10.0, 10.0));
                    assert!(
                        ((text_bounds.top * scale) as i32..(text_bounds.bottom * scale) as i32)
                            .any(|y| {
                                ((text_bounds.left * scale) as i32
                                    ..(text_bounds.right * scale) as i32)
                                    .any(|x| pixels.get_color((x, y)) != Color::MAGENTA)
                            }),
                        "scroll-control paint cannot substitute for localized trigger text"
                    );
                }
            }
        }
    }
}
