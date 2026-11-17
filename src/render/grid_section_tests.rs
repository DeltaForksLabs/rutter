//! Section headers reserve paint, hit-test and semantic bounds at every scale.
use super::*;
use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
use crate::engine::widget_state::VirtualGridState;
use crate::render::hit_test::{
    HitResult, find_context_menu_target_with_metadata, find_scrollbar_drag_hit, hit_test,
};
use crate::{GridSection, GridSections, KeyedVirtualItems, VirtualItemKey};
use skia_safe::{Color, surfaces};
use std::cell::Cell;
use taffy::prelude::{Size, Style};

const LABEL: &str =
    "Pastas compartilhadas — 東京 القاهرة מסמכים — a very long localized section heading";
fn content<'a>(index: usize) -> Option<Widget<'a, ()>> {
    Some(Widget::Text {
        content: format!("File {index}"),
        size: 14.0,
        color: None,
        style: Style::default(),
    })
}
fn sections(label: &str) -> [GridSection<'_>; 2] {
    [
        GridSection {
            key: VirtualItemKey::new(1).unwrap(),
            first_index: 0,
            label,
        },
        GridSection {
            key: VirtualItemKey::new(2).unwrap(),
            first_index: 5,
            label,
        },
    ]
}
fn style(width: f32) -> Style {
    Style {
        size: Size::from_lengths(width, 96.0),
        flex_shrink: 0.0,
        ..Style::default()
    }
}

#[test]
fn keyed_scrollbar_respects_foreground_controls_modals_and_rounded_clips() {
    use crate::layout::{build_layout_tree, compute_layout_with_renderer};
    use taffy::prelude::{LengthPercentageAuto, Position};
    let keys: Vec<_> = (1..=20)
        .map(|key| VirtualItemKey::new(key).unwrap())
        .collect();
    let items = KeyedVirtualItems::try_new(&keys, &content)
        .unwrap()
        .with_selection(crate::VirtualSelection::multiple(&[], |_| ()));
    let fixed = || Style {
        size: Size::from_lengths(320.0, 120.0),
        flex_shrink: 0.0,
        ..Style::default()
    };
    let grid =
        || Widget::interactive_virtual_grid_content(3, 40.0, items, |_| (), fixed()).with_id(71);
    let states = HashMap::from([(
        71,
        WidgetState::VGrid(VirtualGridState {
            viewport_w: 320.0,
            viewport_h: 120.0,
            ..Default::default()
        }),
    )]);
    let renderer = RichTextRenderer::new();
    for layer in [0, 1, 2, 3] {
        let widget = match layer {
            0 => grid(),
            1 => Widget::Column {
                children: vec![
                    grid(),
                    Widget::Button {
                        text: "Foreground",
                        on_press: (),
                        color: None,
                        variant: Default::default(),
                        style: Style {
                            position: Position::Absolute,
                            inset: taffy::Rect {
                                top: LengthPercentageAuto::length(0.0),
                                right: LengthPercentageAuto::length(0.0),
                                ..taffy::Rect::auto()
                            },
                            ..fixed()
                        },
                    },
                ],
                style: fixed(),
            },
            2 => Widget::Column {
                children: vec![
                    grid(),
                    Widget::modal(
                        true,
                        Widget::Text {
                            content: "Blocking".into(),
                            size: 14.0,
                            color: None,
                            style: Style::default(),
                        },
                        None,
                        Style {
                            position: Position::Absolute,
                            ..fixed()
                        },
                    )
                    .with_id(90),
                ],
                style: fixed(),
            },
            _ => Widget::Container {
                child: Box::new(grid()),
                radius: 40.0,
                color: None,
                style: fixed(),
            },
        };
        let mut tree = TaffyTree::new();
        let root = build_layout_tree(&mut tree, &widget, crate::i18n::LayoutDirection::Ltr);
        compute_layout_with_renderer(&mut tree, root, PhysicalSize::new(320, 120), &renderer);
        for point in [Point::new(314.0, 1.0), Point::new(314.0, 60.0)] {
            let hit =
                find_scrollbar_drag_hit(&widget, &tree, root, point, Point::new(0.0, 0.0), &states);
            let expected = layer == 0 || (layer == 3 && point.y == 60.0);
            assert_eq!(hit.is_some(), expected, "layer {layer} at {point:?}");
            if layer == 3 && point.y == 1.0 {
                assert!(
                    crate::render::hit_test::find_scroll_focus(
                        &widget,
                        &tree,
                        root,
                        point,
                        Point::new(0.0, 0.0),
                        &states
                    )
                    .is_none()
                );
            }
        }
    }
}

#[test]
fn grid_sections_raster_headers_are_clipped_and_accessible_at_all_sizes() {
    let keys: Vec<_> = (1..=10_000)
        .map(|v| VirtualItemKey::new(v).unwrap())
        .collect();
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    let mut font_cache = HashMap::new();
    let mut text_cache = TextBufferCache::default();
    let renderer = RichTextRenderer::new();
    for width in [320, 800] {
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for theme in [Theme::light(), Theme::dark()] {
                for enabled in [true, false] {
                    for scroll in [0.0, 120.0] {
                        for scale in [1.0_f32, 1.5, 2.0] {
                            let mut raster = Vec::new();
                            let mut header_bounds = Vec::new();
                            for label in [LABEL, ""] {
                                let calls = Cell::new(0);
                                let declarations = sections(label);
                                let metadata = GridSections::try_new(
                                    &declarations,
                                    keys.len(),
                                    Default::default(),
                                )
                                .unwrap();
                                let geometry = crate::engine::grid_geometry::GridGeometry::new(
                                    keys.len(),
                                    3,
                                    40.0,
                                    Some(metadata),
                                );
                                let visible = geometry.visible_items(scroll, 96.0);
                                let build = |index| {
                                    assert!(
                                        visible.contains(&index),
                                        "built offscreen source index {index}"
                                    );
                                    calls.set(calls.get() + 1);
                                    content(index)
                                };
                                let items = KeyedVirtualItems::try_new(&keys, &build)
                                    .unwrap()
                                    .with_grid_sections(metadata)
                                    .unwrap();
                                let widget = Widget::interactive_virtual_grid_content(
                                    3,
                                    40.0,
                                    items,
                                    |_| (),
                                    style(width as f32),
                                )
                                .with_id(42)
                                .enabled(enabled);
                                let mut tree = TaffyTree::new();
                                let root = build_layout_tree(&mut tree, &widget, direction);
                                compute_layout_with_renderer(
                                    &mut tree,
                                    root,
                                    PhysicalSize::new(width, 96),
                                    &renderer,
                                );
                                let states = HashMap::from([(
                                    42,
                                    WidgetState::VGrid(VirtualGridState {
                                        scroll_y: scroll,
                                        viewport_w: width as f32,
                                        viewport_h: 96.0,
                                        selected_item: Some(0),
                                        ..Default::default()
                                    }),
                                )]);
                                let inputs = HashMap::new();
                                let update = build_accessibility_update(
                                    &tree,
                                    &widget,
                                    root,
                                    AccessibilityInputs {
                                        input_states: &inputs,
                                        widget_states: &states,
                                        focused_widget_id: Some(42),
                                        viewport: (width as f32, 96.0),
                                        direction,
                                    },
                                );
                                let ids: std::collections::HashSet<_> =
                                    update.nodes.iter().map(|(id, _)| *id).collect();
                                assert_eq!(ids.len(), update.nodes.len());
                                let headings: Vec<_> = update
                                    .nodes
                                    .iter()
                                    .filter(|(_, n)| n.role() == accesskit::Role::Heading)
                                    .collect();
                                assert_eq!(headings.len(), 1);
                                assert_eq!(headings[0].1.label(), Some(label));
                                assert!(!headings[0].1.supports_action(accesskit::Action::Click));
                                if label == LABEL {
                                    header_bounds = geometry
                                        .visible_headers(scroll, 96.0)
                                        .map(|i| geometry.header_rect(i, width as f32, scroll))
                                        .collect();
                                }
                                let mut surface = surfaces::raster_n32_premul((
                                    (width as f32 * scale) as i32,
                                    (96.0 * scale) as i32,
                                ))
                                .unwrap();
                                surface.canvas().clear(Color::TRANSPARENT);
                                surface.canvas().scale((scale, scale));
                                draw_widgets(
                                    surface.canvas(),
                                    &tree,
                                    root,
                                    &widget,
                                    &mut fonts,
                                    &mut swash,
                                    Point::new(-1.0, -1.0),
                                    Some(42),
                                    &inputs,
                                    &states,
                                    &mut font_cache,
                                    &mut text_cache,
                                    true,
                                    &theme,
                                    scale,
                                );
                                raster
                                    .push(surface.peek_pixels().unwrap().bytes().unwrap().to_vec());
                                // Accessibility, overlay discovery and painting each traverse
                                // visible children; bound work by visible items, never source size.
                                assert!(
                                    calls.get() <= 8 * visible.len(),
                                    "must not materialize 10,000 files: {}",
                                    calls.get()
                                );
                            }
                            let physical_width = (width as f32 * scale) as usize;
                            let mut differences = 0;
                            for (pixel, (a, b)) in raster[0]
                                .chunks_exact(4)
                                .zip(raster[1].chunks_exact(4))
                                .enumerate()
                            {
                                if a == b {
                                    continue;
                                }
                                differences += 1;
                                let x = (pixel % physical_width) as f32 / scale;
                                let y = (pixel / physical_width) as f32 / scale;
                                assert!(
                                    header_bounds.iter().any(|r| x >= r.left - 1.0
                                        && x <= r.right + 1.0
                                        && y >= r.top - 1.0
                                        && y <= r.bottom + 1.0),
                                    "header paint escaped allocation at {x},{y}"
                                );
                            }
                            assert!(differences > 0, "header label must actually paint");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn grid_sections_hits_context_and_scrollbar_use_real_source_indices() {
    let keys: Vec<_> = (1..=12).map(|v| VirtualItemKey::new(v).unwrap()).collect();
    let declarations = sections(LABEL);
    let items = KeyedVirtualItems::try_new(&keys, &content)
        .unwrap()
        .with_grid_sections(
            GridSections::try_new(&declarations, keys.len(), Default::default()).unwrap(),
        )
        .unwrap();
    let geometry = items.grid_geometry(3, 40.0);
    let grid =
        Widget::interactive_virtual_grid_content(3, 40.0, items, |_| (), style(320.0)).with_id(42);
    let widget = Widget::context_menu(grid, &[], style(320.0)).with_id(50);
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(320, 96),
        &RichTextRenderer::new(),
    );
    let states = HashMap::from([(
        42,
        WidgetState::VGrid(VirtualGridState {
            scroll_y: 144.0,
            viewport_w: 320.0,
            viewport_h: 96.0,
            ..Default::default()
        }),
    )]);
    for point in [Point::new(20.0, 16.0), Point::new(20.0, 38.0)] {
        assert!(hit_test(&widget, &tree, root, point, Point::default(), &states).is_none());
        let target = find_context_menu_target_with_metadata(
            &widget,
            &tree,
            root,
            point,
            Point::default(),
            &states,
        )
        .unwrap();
        assert_eq!(target.virtual_item(), None);
    }
    let rect = geometry.item_rect(5, 320.0, 144.0);
    let point = Point::new(rect.center_x(), rect.center_y());
    assert!(matches!(
        hit_test(&widget, &tree, root, point, Point::default(), &states),
        Some(HitResult::VGridSelect { id: 42, index: 5 })
    ));
    let target = find_context_menu_target_with_metadata(
        &widget,
        &tree,
        root,
        point,
        Point::default(),
        &states,
    )
    .unwrap();
    assert_eq!(
        target.virtual_item(),
        Some(crate::ContextMenuVirtualItem::Grid {
            collection_id: 42,
            index: 5
        })
    );
    let (_, y, h) = geometry.scrollbar(144.0, 96.0).unwrap();
    assert!(
        find_scrollbar_drag_hit(
            &widget,
            &tree,
            root,
            Point::new(316.0, y + h / 2.0),
            Point::default(),
            &states
        )
        .is_some()
    );
}

#[test]
fn keyed_multi_raster_paints_the_controlled_set_instead_of_the_active_singleton() {
    let keys: Vec<_> = (1..=12)
        .map(|key| VirtualItemKey::new(key).unwrap())
        .collect();
    let declarations = sections(LABEL);
    let metadata = GridSections::try_new(&declarations, keys.len(), Default::default()).unwrap();
    let geometry =
        crate::engine::grid_geometry::GridGeometry::new(keys.len(), 3, 40.0, Some(metadata));
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    let mut font_cache = HashMap::new();
    let mut text_cache = TextBufferCache::default();
    for width in [320, 800] {
        for theme in [Theme::light(), Theme::dark()] {
            for scale in [1.0_f32, 1.5, 2.0] {
                let mut raster = Vec::new();
                let selected_bounds = [5, 6].map(|i| geometry.item_rect(i, width as f32, 144.0));
                for selected in [&[][..], &[5, 6, 6, 99][..]] {
                    let items = KeyedVirtualItems::try_new(&keys, &content)
                        .unwrap()
                        .with_grid_sections(metadata)
                        .unwrap()
                        .with_selection(crate::VirtualSelection::multiple(selected, |_| ()));
                    let widget = Widget::interactive_virtual_grid_content(
                        3,
                        40.0,
                        items,
                        |_| (),
                        style(width as f32),
                    )
                    .with_id(42);
                    let mut tree = TaffyTree::new();
                    let root = build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
                    compute_layout_with_renderer(
                        &mut tree,
                        root,
                        PhysicalSize::new(width, 96),
                        &RichTextRenderer::new(),
                    );
                    let states = HashMap::from([(
                        42,
                        WidgetState::VGrid(VirtualGridState {
                            scroll_y: 144.0,
                            viewport_w: width as f32,
                            viewport_h: 96.0,
                            selected_item: Some(7),
                            ..Default::default()
                        }),
                    )]);
                    let mut surface = surfaces::raster_n32_premul((
                        (width as f32 * scale) as i32,
                        (96.0 * scale) as i32,
                    ))
                    .unwrap();
                    surface.canvas().scale((scale, scale));
                    draw_widgets(
                        surface.canvas(),
                        &tree,
                        root,
                        &widget,
                        &mut fonts,
                        &mut swash,
                        Point::new(-1.0, -1.0),
                        None,
                        &HashMap::new(),
                        &states,
                        &mut font_cache,
                        &mut text_cache,
                        true,
                        &theme,
                        scale,
                    );
                    raster.push(surface.peek_pixels().unwrap().bytes().unwrap().to_vec());
                }
                let physical_width = (width as f32 * scale) as usize;
                let mut changed_cells = [false; 2];
                for (pixel, (a, b)) in raster[0]
                    .chunks_exact(4)
                    .zip(raster[1].chunks_exact(4))
                    .enumerate()
                {
                    if a == b {
                        continue;
                    }
                    let x = (pixel % physical_width) as f32 / scale;
                    let y = (pixel / physical_width) as f32 / scale;
                    let cell = selected_bounds
                        .iter()
                        .position(|rect| {
                            x >= rect.left - 1.0
                                && x <= rect.right + 1.0
                                && y >= rect.top - 1.0
                                && y <= rect.bottom + 1.0
                        })
                        .expect("selection paint must stay inside its selected cell allocation");
                    changed_cells[cell] = true;
                }
                assert_eq!(
                    changed_cells,
                    [true, true],
                    "both selected cells must paint"
                );
            }
        }
    }
}
