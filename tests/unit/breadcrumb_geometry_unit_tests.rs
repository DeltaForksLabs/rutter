use super::*;
use crate::engine::widget_state::{ScrollState, WidgetState};
use crate::layout::{build_layout_tree, compute_layout_with_renderer};
use crate::render::{
    hit_test::{HitResult, hit_test},
    select_overlay::collector::{collect_dropdown_triggers, collect_open_dropdown_overlays},
};
use crate::{BreadcrumbItem as Item, Widget};
use skia_safe::Point;
use std::collections::HashMap;
use taffy::prelude::{Dimension, Size, Style};
use winit::dpi::PhysicalSize;

fn model() -> BreadcrumbModel<'static, u64> {
    BreadcrumbModel::new(vec![
        Item::link(1, "Home", 1),
        Item::group(
            2,
            "Workspace",
            vec![crate::DropdownMenuEntry::item("Other workspace", 20)],
        ),
        Item::link(3, "Shared projects", 3),
        Item::link(4, "Components", 4),
        Item::link(5, "Navigation", 5),
        Item::current(6, "Current document"),
    ])
    .unwrap()
}

fn fixed_width(width: f32) -> Style {
    Style {
        size: Size {
            width: Dimension::length(width),
            height: Dimension::auto(),
        },
        flex_shrink: 0.0,
        ..Default::default()
    }
}

fn layout(
    widget: &Widget<'_, u64>,
    direction: LayoutDirection,
) -> (TaffyTree<RutterContext>, NodeId) {
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, widget, direction);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(1000, 100),
        &RichTextRenderer::default(),
    );
    (tree, root)
}

#[test]
fn breadcrumb_width_320_collapses_middle_800_restores_all_and_retains_nearest_ancestors() {
    let model = model();
    let renderer = RichTextRenderer::default();
    let mut context = BreadcrumbContext::new(&model, &Default::default());
    context.measure(&renderer, LayoutDirection::Ltr);
    let wide = context.plan(800.0);
    let narrow = context.plan(320.0);
    assert!(wide.hidden.is_empty());
    assert!(!narrow.hidden.is_empty());
    assert_eq!(narrow.slots[0].target, BreadcrumbTarget::Item(0));
    assert_eq!(narrow.slots[1].target, BreadcrumbTarget::Overflow);
    assert_eq!(
        narrow.slots.last().unwrap().target,
        BreadcrumbTarget::Item(5)
    );
    let visible: Vec<_> = narrow
        .slots
        .iter()
        .filter_map(|slot| match slot.target {
            BreadcrumbTarget::Item(index) if index > 0 => Some(index),
            _ => None,
        })
        .collect();
    assert_eq!(visible, (narrow.hidden.end..6).collect::<Vec<_>>());
    for plan in [wide, narrow] {
        for pair in plan.slots.windows(2) {
            assert!(pair[0].rect.right <= pair[1].rect.left);
        }
    }
}

#[test]
fn breadcrumb_parent_allocation_not_window_width_controls_collapse_with_padding() {
    let mut style = fixed_width(240.0);
    style.padding = taffy::Rect::length(12.0);
    let widget = Widget::Container {
        child: Box::new(Widget::breadcrumb(model(), Default::default(), style)),
        style: fixed_width(800.0),
        color: None,
        radius: 0.0,
    };
    let (tree, root) = layout(&widget, LayoutDirection::Ltr);
    let child = tree.children(root).unwrap()[0];
    let plan = plan_for_node(&tree, child).unwrap();
    assert!(!plan.hidden.is_empty());
    assert!(
        plan.slots
            .iter()
            .all(|slot| slot.rect.left >= 12.0 && slot.rect.right <= 228.1)
    );
    assert!((tree.layout(child).unwrap().size.height - plan.height - 24.0).abs() <= 1.0);
}

#[test]
fn breadcrumb_rtl_mirrors_geometry_and_hit_positions_but_preserves_logical_order() {
    let widget = Widget::breadcrumb(model(), Default::default(), fixed_width(320.0)).with_id(42);
    let (ltr_tree, ltr_root) = layout(&widget, LayoutDirection::Ltr);
    let (rtl_tree, rtl_root) = layout(&widget, LayoutDirection::Rtl);
    let ltr = plan_for_node(&ltr_tree, ltr_root).unwrap();
    let rtl = plan_for_node(&rtl_tree, rtl_root).unwrap();
    for (left, right) in ltr.slots.iter().zip(&rtl.slots) {
        assert_eq!(left.target, right.target);
        assert!((left.rect.left - (320.0 - right.rect.right)).abs() <= 1.0);
    }
    let origin = rtl_tree.layout(rtl_root).unwrap().location;
    let offset = skia_safe::Point::new(origin.x, origin.y);
    let root = rtl.slots[0].rect.with_offset(offset).center();
    assert!(matches!(
        hit_test(
            &widget,
            &rtl_tree,
            rtl_root,
            root,
            Point::default(),
            &HashMap::new()
        ),
        Some(HitResult::Message { msg: 1, .. })
    ));
    let overflow = rtl.slots[1].rect.with_offset(offset).center();
    assert!(
        matches!(hit_test(&widget, &rtl_tree, rtl_root, overflow, Point::default(), &HashMap::new()), Some(HitResult::DropdownMenuToggle(id)) if id == super::super::overflow_id(42))
    );
    assert!(
        hit_test(
            &widget,
            &rtl_tree,
            rtl_root,
            rtl.slots.last().unwrap().rect.with_offset(offset).center(),
            Point::default(),
            &HashMap::new()
        )
        .is_none()
    );
}

#[test]
fn breadcrumb_extremely_narrow_layout_stacks_and_reports_reachable_intrinsic_height() {
    for width in [1.0, 24.0, 80.0] {
        let widget = Widget::breadcrumb(model(), Default::default(), fixed_width(width));
        let (tree, root) = layout(&widget, LayoutDirection::Rtl);
        let plan = plan_for_node(&tree, root).unwrap();
        assert_eq!(plan.slots.len(), 3);
        assert!(plan.separators.is_empty());
        assert!(plan.height > 90.0);
        assert!((tree.layout(root).unwrap().size.height - plan.height).abs() <= 1.0);
        for pair in plan.slots.windows(2) {
            assert!(pair[0].rect.bottom < pair[1].rect.top);
        }
        assert!(
            plan.slots
                .iter()
                .all(|slot| slot.rect.width() > 0.0 && slot.rect.right <= width)
        );
    }
}

#[test]
fn breadcrumb_collapsed_group_remains_a_submenu_with_live_messages() {
    let model = model();
    let mut context = BreadcrumbContext::new(&model, &Default::default());
    context.measure(&RichTextRenderer::default(), LayoutDirection::Ltr);
    let plan = context.plan(240.0);
    let entries = target_entries(&model, &plan, BreadcrumbTarget::Overflow).unwrap();
    assert_eq!(entries[0].label(), Some("Workspace"));
    assert_eq!(
        entries[0].submenu_entries().unwrap()[0].action_message(),
        Some(&20)
    );
    assert_eq!(entries.len(), plan.hidden.len());
}

#[test]
fn breadcrumb_live_scroll_moves_popup_anchor_and_clipping_suppresses_overlay() {
    let widget = Widget::scroll_view(
        Widget::Column {
            children: vec![
                Widget::Spacer {
                    style: Style {
                        size: Size::from_lengths(320.0, 40.0),
                        flex_shrink: 0.0,
                        ..Default::default()
                    },
                },
                Widget::breadcrumb(model(), Default::default(), fixed_width(320.0)).with_id(42),
                Widget::Spacer {
                    style: Style {
                        size: Size::from_lengths(320.0, 200.0),
                        flex_shrink: 0.0,
                        ..Default::default()
                    },
                },
            ],
            style: Style {
                flex_direction: taffy::FlexDirection::Column,
                ..fixed_width(320.0)
            },
        },
        Style {
            size: Size::from_lengths(320.0, 100.0),
            ..Default::default()
        },
    )
    .with_id(9);
    let (tree, root) = layout(&widget, LayoutDirection::Ltr);
    let trigger = super::super::overflow_id(42);
    let mut state = crate::dropdown_menu::DropdownMenuState::default();
    state.open_at_index(Some(0));
    let mut states = HashMap::from([
        (trigger, WidgetState::DropdownMenu(state)),
        (9, WidgetState::Scroll(ScrollState::default())),
    ]);
    let initial = collect_open_dropdown_overlays(&widget, &tree, root, &states, (320.0, 100.0));
    assert_eq!(initial.len(), 1);
    let y = initial[0].anchor.top;
    drop(initial);
    states
        .get_mut(&9)
        .unwrap()
        .as_scroll_mut()
        .unwrap()
        .offset_y = 20.0;
    let moved = collect_open_dropdown_overlays(&widget, &tree, root, &states, (320.0, 100.0));
    assert_eq!(moved[0].anchor.top, y - 20.0);
    drop(moved);
    states
        .get_mut(&9)
        .unwrap()
        .as_scroll_mut()
        .unwrap()
        .offset_y = 100.0;
    assert!(
        collect_open_dropdown_overlays(&widget, &tree, root, &states, (320.0, 100.0)).is_empty()
    );
    assert!(collect_dropdown_triggers(&widget, &tree, root, &states, (320.0, 100.0)).is_empty());
    states
        .get_mut(&9)
        .unwrap()
        .as_scroll_mut()
        .unwrap()
        .offset_y = 0.0;
    assert_eq!(
        collect_open_dropdown_overlays(&widget, &tree, root, &states, (320.0, 100.0)).len(),
        1
    );
}

#[test]
fn breadcrumb_accessibility_exposes_navigation_current_page_and_collapsed_menu_semantics() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
    use accesskit::{Action, AriaCurrent, HasPopup, Role};
    let widget = Widget::breadcrumb(model(), Default::default(), fixed_width(240.0)).with_id(42);
    let (tree, root) = layout(&widget, LayoutDirection::Rtl);
    let trigger = super::super::overflow_id(42);
    let mut open = crate::dropdown_menu::DropdownMenuState::default();
    open.open_at_index(Some(0));
    let states = HashMap::from([(trigger, WidgetState::DropdownMenu(open))]);
    let update = build_accessibility_update(
        &tree,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &states,
            focused_widget_id: Some(trigger),
            viewport: (1000.0, 100.0),
            direction: LayoutDirection::Rtl,
        },
    );
    let node = |id| {
        &update
            .nodes
            .iter()
            .find(|(node_id, _)| node_id.0 == id)
            .unwrap()
            .1
    };
    assert_eq!(node(42).role(), Role::Navigation);
    assert_eq!(node(super::super::item_id(42, 1)).role(), Role::Link);
    let current = node(super::super::item_id(42, 6));
    assert_eq!(current.aria_current(), Some(AriaCurrent::Page));
    assert!(!current.supports_action(Action::Click));
    assert_eq!(current.label(), Some("Current document"));
    assert_eq!(node(trigger).has_popup(), Some(HasPopup::Menu));
    assert_eq!(node(trigger).is_expanded(), Some(true));
    assert!(!node(trigger).controls().is_empty());
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::MenuItem && node.label() == Some("Workspace"))
    );
    assert!(
        !update
            .nodes
            .iter()
            .any(|(id, _)| id.0 == super::super::item_id(42, 2))
    );
}

#[test]
fn breadcrumb_disabled_tree_retains_labels_without_actions_or_open_menus() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
    let widget = Widget::breadcrumb(model(), Default::default(), fixed_width(800.0))
        .with_id(42)
        .enabled(false);
    let (tree, root) = layout(&widget, LayoutDirection::Ltr);
    let update = build_accessibility_update(
        &tree,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &HashMap::new(),
            focused_widget_id: None,
            viewport: (1000.0, 100.0),
            direction: LayoutDirection::Ltr,
        },
    );
    let group = &update
        .nodes
        .iter()
        .find(|(id, _)| id.0 == super::super::item_id(42, 2))
        .unwrap()
        .1;
    assert!(group.is_disabled());
    assert_eq!(group.label(), Some("Workspace"));
    assert!(!group.supports_action(accesskit::Action::Click));
    assert!(
        collect_dropdown_triggers(&widget, &tree, root, &HashMap::new(), (1000.0, 100.0))
            .is_empty()
    );
}

#[test]
fn breadcrumb_open_overflow_hit_testing_matches_rows_and_dismisses_outside() {
    use crate::render::dropdown_menu_overlay::{
        DropdownMenuOverlayHit, hit_test_dropdown_menu_overlay,
    };
    use crate::widgets::dropdown_menu::{build_open_menu_surfaces, row_rect};
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let widget =
            Widget::breadcrumb(model(), Default::default(), fixed_width(240.0)).with_id(42);
        let (tree, root) = layout(&widget, direction);
        let trigger = super::super::overflow_id(42);
        let mut state = crate::dropdown_menu::DropdownMenuState::default();
        state.open_at_index(Some(0));
        let states = HashMap::from([(trigger, WidgetState::DropdownMenu(state))]);
        let viewport = (1000.0, 100.0);
        let overlays = collect_open_dropdown_overlays(&widget, &tree, root, &states, viewport);
        let overlay = &overlays[0];
        let surfaces = build_open_menu_surfaces(
            overlay.anchor,
            &overlay.entries,
            &overlay.state,
            Rect::from_xywh(0.0, 0.0, viewport.0, viewport.1),
            direction,
        );
        let row = row_rect(&surfaces[0], &overlay.entries, 0).unwrap();
        assert!(
            matches!(hit_test_dropdown_menu_overlay(&overlays, row.center(), viewport, direction), Some(DropdownMenuOverlayHit::Entry { id, path, .. }) if id == trigger && path == [0])
        );
        assert!(
            matches!(hit_test_dropdown_menu_overlay(&overlays, overlay.visible_anchor.center(), viewport, direction), Some(DropdownMenuOverlayHit::Trigger { id }) if id == trigger)
        );
        assert!(
            matches!(hit_test_dropdown_menu_overlay(&overlays, Point::new(-1.0, -1.0), viewport, direction), Some(DropdownMenuOverlayHit::Dismiss { id }) if id == trigger)
        );
    }
}

#[test]
fn breadcrumb_accessible_links_follow_live_scroll_offsets() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
    let widget = Widget::scroll_view(
        Widget::Column {
            children: vec![
                Widget::Spacer {
                    style: Style {
                        size: Size::from_lengths(320.0, 40.0),
                        flex_shrink: 0.0,
                        ..Default::default()
                    },
                },
                Widget::breadcrumb(model(), Default::default(), fixed_width(320.0)).with_id(42),
            ],
            style: Style {
                flex_direction: taffy::FlexDirection::Column,
                ..fixed_width(320.0)
            },
        },
        Style {
            size: Size::from_lengths(320.0, 100.0),
            ..Default::default()
        },
    )
    .with_id(9);
    let (tree, root) = layout(&widget, LayoutDirection::Ltr);
    let scroll = ScrollState {
        offset_y: 20.0,
        ..Default::default()
    };
    let states = HashMap::from([(9, WidgetState::Scroll(scroll))]);
    let update = build_accessibility_update(
        &tree,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &states,
            focused_widget_id: None,
            viewport: (1000.0, 100.0),
            direction: LayoutDirection::Ltr,
        },
    );
    let link = &update
        .nodes
        .iter()
        .find(|(id, _)| id.0 == super::super::item_id(42, 1))
        .unwrap()
        .1;
    assert_eq!(link.bounds().unwrap().y0, 20.0);
    assert_eq!(link.bounds().unwrap().y1, 52.0);
}

#[test]
fn breadcrumb_large_font_uses_measured_line_height_even_with_fixed_width_and_custom_separator() {
    let options = BreadcrumbOptions::default()
        .with_font_size(42.0)
        .unwrap()
        .with_separator(BreadcrumbSeparator::Text {
            text: " / ",
            rtl_text: None,
        });
    let widget = Widget::breadcrumb(model(), options, fixed_width(320.0));
    let (tree, root) = layout(&widget, LayoutDirection::Ltr);
    let plan = plan_for_node(&tree, root).unwrap();
    assert!(plan.height > 42.0);
    assert!(
        plan.slots
            .iter()
            .all(|slot| slot.rect.width() > 0.0 && slot.rect.height() > 42.0)
    );
    assert!(plan.slots.iter().all(|slot| slot.rect.right <= 320.0));
    assert!((tree.layout(root).unwrap().size.height - plan.height).abs() <= 1.0);
}

#[test]
fn breadcrumb_permanent_local_clip_bounds_geometry_accessibility_and_menu_triggers() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
    for (width, height, visible) in [
        (80.0, 32.0, 1),
        (80.0, 40.0, 2),
        (0.0, 32.0, 0),
        (80.0, 0.0, 0),
    ] {
        let mut style = fixed_width(width);
        style.size.height = Dimension::length(height);
        let widget = Widget::breadcrumb(model(), Default::default(), style).with_id(42);
        let (tree, root) = layout(&widget, LayoutDirection::Ltr);
        let plan = plan_for_node(&tree, root).unwrap();
        assert_eq!(plan.slots.len(), visible);
        for slot in &plan.slots {
            assert!(slot.rect.left >= 0.0 && slot.rect.top >= 0.0);
            assert!(slot.rect.right <= width && slot.rect.bottom <= height);
            assert!(slot.rect.width() > 0.0 && slot.rect.height() > 0.0);
        }
        let states = HashMap::new();
        let update = build_accessibility_update(
            &tree,
            &widget,
            root,
            AccessibilityInputs {
                input_states: &HashMap::new(),
                widget_states: &states,
                focused_widget_id: None,
                viewport: (1000.0, 100.0),
                direction: LayoutDirection::Ltr,
            },
        );
        let owner = &update.nodes.iter().find(|(id, _)| id.0 == 42).unwrap().1;
        assert_eq!(owner.children().len(), visible);
        for id in owner.children() {
            let bounds = update
                .nodes
                .iter()
                .find(|(node_id, _)| node_id == id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            assert!(bounds.y0 >= 0.0 && bounds.y1 <= height as f64);
            assert!(bounds.x0 >= 0.0 && bounds.x1 <= width as f64);
        }
        if height <= 32.0 || width == 0.0 {
            assert!(
                collect_dropdown_triggers(&widget, &tree, root, &states, (1000.0, 100.0))
                    .is_empty()
            );
        }
    }
}
