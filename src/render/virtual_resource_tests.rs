//! Resource budgets are structural, never wall-clock performance assertions.
use super::*;
use crate::accessibility::{
    AccessibilityInputs, build_accessibility_update, build_accessibility_update_with_native,
};
use crate::engine::widget_state::{SearchState, VirtualGridState, VirtualListState};
use crate::{KeyedVirtualItems, RichText, RichTextSpan, VirtualItemKey};
use skia_safe::{Color, surfaces};
use std::cell::Cell;
use taffy::prelude::{Size, Style};

fn fixed(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Default::default()
    }
}

#[test]
fn impossible_search_popup_builds_no_virtual_items_or_font_resources() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let builds = Cell::new(0);
    let build = |_| -> Option<Widget<'_, ()>> {
        builds.set(builds.get() + 1);
        Some(Widget::Text {
            content: "plain card".into(),
            size: 14.0,
            color: None,
            style: Style::default(),
        })
    };
    let widget = Widget::interactive_virtual_grid_content(
        1,
        72.0,
        KeyedVirtualItems::try_new(&keys, &build).unwrap(),
        |_| (),
        fixed(320.0, 120.0),
    )
    .with_id(100);
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
    let renderer = RichTextRenderer::new();
    compute_layout_with_renderer(&mut tree, root, PhysicalSize::new(320, 120), &renderer);
    let mut fonts = FontSystem::new();
    let inputs = HashMap::from([(42, InputWidgetState::new(&mut fonts))]);
    let mut states = HashMap::from([(
        100,
        WidgetState::VGrid(VirtualGridState {
            viewport_h: 120.0,
            viewport_w: 320.0,
            ..Default::default()
        }),
    )]);
    for (focus, has_input, search_state) in [
        (None, true, Some(false)),
        (Some(42), true, None),
        (Some(42), false, Some(false)),
        (Some(42), true, Some(true)),
        (Some(100), true, Some(false)),
    ] {
        states.remove(&42);
        if let Some(dismissed) = search_state {
            states.insert(
                42,
                WidgetState::Search(SearchState {
                    dismissed,
                    ..Default::default()
                }),
            );
        }
        let empty = HashMap::new();
        let count = RichTextRenderer::construction_count();
        let overlays = select_overlay::collector::collect_open_search_overlays(
            &widget,
            &tree,
            root,
            &states,
            if has_input { &inputs } else { &empty },
            focus,
            (320.0, 120.0),
        );
        assert!(overlays.is_empty());
        assert_eq!(
            builds.get(),
            0,
            "impossible popup must not reconstruct cards"
        );
        assert_eq!(RichTextRenderer::construction_count(), count);
    }
}

fn rich_card<'a>(_: usize) -> Option<Widget<'a, ()>> {
    Some(Widget::ButtonContent {
        label: "Open localized document",
        color: None,
        variant: crate::ButtonVariant::Primary,
        on_press: (),
        child: Box::new(Widget::rich_text(
            RichText::from_spans([
                RichTextSpan::new("Long wrapped القاهرة 東京 ").bold(),
                RichTextSpan::new("fallback מסמכים content with another line"),
            ]),
            Style::default(),
        )),
        style: Style {
            size: Size::from_percent(1.0, 1.0),
            ..Default::default()
        },
    })
}

#[test]
fn retained_nested_keyed_accessibility_hits_and_paint_discover_no_fonts() {
    let outer_keys = [VirtualItemKey::new(1).unwrap()];
    let inner_keys: Vec<_> = (1..=4).map(|k| VirtualItemKey::new(k).unwrap()).collect();
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    let mut font_cache = HashMap::new();
    let mut text_cache = TextBufferCache::default();
    let inputs = HashMap::new();
    for width in [320, 800] {
        let outer = |_| {
            Some(
                Widget::interactive_virtual_grid_content(
                    2,
                    100.0,
                    KeyedVirtualItems::try_new(&inner_keys, &rich_card).unwrap(),
                    |_| (),
                    fixed(width as f32 - 16.0, 200.0),
                )
                .with_id(200),
            )
        };
        let widget = Widget::interactive_virtual_list_content(
            220.0,
            KeyedVirtualItems::try_new(&outer_keys, &outer).unwrap(),
            |_| (),
            fixed(width as f32, 220.0),
        )
        .with_id(100);
        let mut path = Vec::new();
        crate::widget::push_interactive_virtual_item_path(&mut path, outer_keys[0]);
        let nested_id = outer(0).unwrap().resolved_id(&path).unwrap();
        let states = HashMap::from([
            (
                100,
                WidgetState::VList(VirtualListState {
                    viewport_h: 220.0,
                    ..Default::default()
                }),
            ),
            (
                nested_id,
                WidgetState::VGrid(VirtualGridState {
                    viewport_h: 200.0,
                    viewport_w: width as f32 - 16.0,
                    ..Default::default()
                }),
            ),
        ]);
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            let mut cache = ImageRenderCache::default();
            let mut tree = TaffyTree::new();
            let root = build_layout_tree(&mut tree, &widget, direction);
            compute_layout_with_renderer(
                &mut tree,
                root,
                PhysicalSize::new(width, 220),
                cache.rich_text_renderer(),
            );
            let a11y = AccessibilityInputs {
                input_states: &inputs,
                widget_states: &states,
                focused_widget_id: None,
                viewport: (width as f32, 220.0),
                direction,
            };
            let before = RichTextRenderer::construction_count();
            let expected = build_accessibility_update(&tree, &widget, root, a11y);
            assert_eq!(
                RichTextRenderer::construction_count() - before,
                1,
                "standalone nested traversal has one lazy fallback"
            );
            let resources = RichTextResources::new(Some(cache.rich_text_renderer()));
            let retained = build_accessibility_update_with_native(
                &tree,
                &widget,
                root,
                a11y,
                None,
                Some(resources.renderer()),
            );
            assert_eq!(retained.nodes, expected.nodes);
            let buttons: Vec<_> = retained
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == accesskit::Role::Button)
                .collect();
            assert_eq!(buttons.len(), 4);
            let bounds = buttons[0].1.bounds().unwrap();
            let point = Point::new(
                ((bounds.x0 + bounds.x1) * 0.5) as f32,
                ((bounds.y0 + bounds.y1) * 0.5) as f32,
            );
            let before = RichTextRenderer::construction_count();
            assert!(
                matches!(hit_test::hit_test(&widget, &tree, root, point, Point::default(), &states), Some(hit_test::HitResult::Message { focus_id: Some(hit), .. }) if hit == buttons[0].0.0)
            );
            assert_eq!(
                RichTextRenderer::construction_count() - before,
                1,
                "standalone nested hit has one lazy fallback"
            );
            let before = RichTextRenderer::construction_count();
            for _ in 0..2 {
                for (id, node) in &buttons {
                    let bounds = node.bounds().unwrap();
                    let point = Point::new(
                        ((bounds.x0 + bounds.x1) * 0.5) as f32,
                        ((bounds.y0 + bounds.y1) * 0.5) as f32,
                    );
                    match hit_test::hit_test_with_resources(
                        &widget,
                        &tree,
                        root,
                        point,
                        Point::default(),
                        &states,
                        &resources,
                    ) {
                        Some(hit_test::HitResult::Message { focus_id, .. }) => {
                            assert_eq!(focus_id, Some(id.0), "{direction:?} {bounds:?}")
                        }
                        Some(hit_test::HitResult::VGridSelect { index, .. }) => panic!(
                            "grid fallback {index} at {point:?}, button={bounds:?}, {direction:?}"
                        ),
                        _ => {
                            panic!("missing button at {point:?}, button={bounds:?}, {direction:?}")
                        }
                    }
                }
            }
            assert_eq!(RichTextRenderer::construction_count(), before);
            for theme in [Theme::light(), Theme::dark()] {
                for scale in [1.0, 1.5, 2.0] {
                    let mut surface = surfaces::raster_n32_premul((
                        (width as f32 * scale) as i32,
                        (220.0 * scale) as i32,
                    ))
                    .unwrap();
                    surface.canvas().scale((scale, scale));
                    surface.canvas().clear(Color::TRANSPARENT);
                    draw_widgets(
                        surface.canvas(),
                        &tree,
                        root,
                        &widget,
                        &mut fonts,
                        &mut swash,
                        Point::new(-1.0, -1.0),
                        None,
                        &inputs,
                        &states,
                        &mut font_cache,
                        &mut text_cache,
                        false,
                        &theme,
                        scale,
                    );
                    let standalone_pixels =
                        surface.peek_pixels().unwrap().bytes().unwrap().to_vec();
                    let mut frames = Vec::new();
                    let before = RichTextRenderer::construction_count();
                    for _ in 0..2 {
                        surface.canvas().clear(Color::TRANSPARENT);
                        draw_widgets_with_cache(
                            surface.canvas(),
                            &tree,
                            root,
                            &widget,
                            &mut fonts,
                            &mut swash,
                            Point::new(-1.0, -1.0),
                            None,
                            &inputs,
                            &states,
                            &mut font_cache,
                            &mut text_cache,
                            &mut cache,
                            false,
                            &theme,
                            scale,
                        );
                        frames.push(surface.peek_pixels().unwrap().bytes().unwrap().to_vec());
                    }
                    assert_eq!(RichTextRenderer::construction_count(), before);
                    assert_eq!(frames[0], frames[1]);
                    assert_eq!(frames[0], standalone_pixels);
                    assert!(frames[0].iter().any(|&v| v != 0));
                }
            }
        }
    }
}
