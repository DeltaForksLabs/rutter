// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::collections::HashMap;

use accesskit::{Action, Role, TextDirection};
use skia_safe::{Color, Point, surfaces};
use taffy::prelude::{Dimension, NodeId, Size, Style, TaffyTree};
use winit::dpi::PhysicalSize;

use super::*;
use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
use crate::layout::{RutterContext, build_layout_tree, compute_layout_with_renderer};
use crate::render::{
    ImageRenderCache, draw_kbd_content,
    hit_test::{HitResult, hit_test},
};
use crate::{Widget, WidgetIdSnapshot};

const LONG: &str = "WWWWWWWWWWWWWWWWWWWWWWW — 東京 القاهرة — full key label";

fn layout_widget(
    widget: &Widget<'_, ()>,
    renderer: &RichTextRenderer,
    viewport_width: u32,
) -> (TaffyTree<RutterContext>, NodeId) {
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, widget, LayoutDirection::Ltr);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(viewport_width, 96),
        renderer,
    );
    (tree, root)
}

fn constrained_style() -> Style {
    Style {
        size: Size {
            width: Dimension::length(56.0),
            height: Dimension::auto(),
        },
        padding: taffy::Rect::length(spacing::XS),
        ..Style::default()
    }
}

#[test]
fn kbd_intrinsic_size_and_wrapping_share_the_same_keycap_metrics() {
    let keys = ["Ctrl", LONG, "S"];
    let renderer = RichTextRenderer::new();
    let intrinsic: Widget<'_, ()> = Widget::kbd_group(&keys, Style::default());
    let capped = Widget::kbd_group(&keys, constrained_style());
    let (wide, wide_root) = layout_widget(&intrinsic, &renderer, 800);
    let (narrow, narrow_root) = layout_widget(&capped, &renderer, 320);
    let wide = wide.layout(wide_root).unwrap();
    let narrow = narrow.layout(narrow_root).unwrap();
    assert!(wide.size.width > 56.0 && wide.size.width < 800.0);
    assert_eq!(narrow.content_box_width(), 48.0);
    assert_eq!(
        narrow.content_box_height(),
        3.0 * wide.size.height + 2.0 * spacing::XS
    );

    let empty = Widget::kbd_group(&[], Style::default());
    let (empty, empty_root) = layout_widget(&empty, &renderer, 320);
    assert_eq!(empty.layout(empty_root).unwrap().size, Size::ZERO);
}

#[test]
fn kbd_mirrors_each_wrapped_row_without_reordering_labels() {
    let renderer = RichTextRenderer::new();
    let keys = Kbd::Group(&["M", "N", "X"]);
    let first_two = KbdLayout::new(
        &renderer,
        Kbd::Group(&["M", "N"]),
        LayoutDirection::Ltr,
        f32::INFINITY,
    );
    let width = first_two.width;
    let ltr = KbdLayout::new(&renderer, keys, LayoutDirection::Ltr, width);
    let rtl = KbdLayout::new(&renderer, keys, LayoutDirection::Rtl, width);
    assert_eq!(ltr.height, 2.0 * first_two.height + spacing::XS);
    assert_eq!(ltr.height, rtl.height);
    for (left, right) in ltr.caps.iter().zip(&rtl.caps) {
        assert_eq!(left.label, right.label);
        let left = ltr.cap_bounds(left, (0.0, 0.0));
        let right = rtl.cap_bounds(right, (0.0, 0.0));
        assert_eq!(left.left, width - right.right);
        assert_eq!(left.right, width - right.left);
        assert_eq!(left.top, right.top);
    }
    assert_eq!(ltr.caps[2].row, 1);
    assert_eq!(rtl.caps[2].inline_offset, 0.0);
}

#[test]
fn input_key_hint_reserves_the_editor_viewport_at_inline_end() {
    let renderer = RichTextRenderer::new();
    let keys = Kbd::Group(&["Ctrl", "Enter"]);
    let body = (260.0, 40.0);
    let theme = Theme::light();
    let pad = theme.spacing * 2.0;
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let hint = FieldKeyHint::new(&renderer, keys, direction, body, theme.spacing).unwrap();
        let cap_start = hint.origin.0;
        let cap_end = cap_start + hint.caps.width;
        let text_start = pad + hint.leading_text_inset;
        let text_end = text_start + hint.text_width;
        assert!(hint.origin.1 > 0.0 && hint.origin.1 + hint.caps.height < body.1);
        match direction {
            LayoutDirection::Ltr => {
                assert_eq!(text_start, pad);
                assert_eq!(cap_end, body.0 - pad);
                assert_eq!(cap_start - text_end, spacing::SM);
            }
            LayoutDirection::Rtl => {
                assert_eq!(cap_start, pad);
                assert_eq!(text_end, body.0 - pad);
                assert_eq!(text_start - cap_end, spacing::SM);
            }
        }
        assert!(
            FieldKeyHint::new(&renderer, keys, direction, (100.0, 40.0), theme.spacing).is_none()
        );
    }
}

#[test]
fn kbd_raster_paints_long_label_inside_its_own_allocated_row() {
    let cache = ImageRenderCache::default();
    let widget = Widget::kbd_group(&["Ctrl", LONG, "S"], constrained_style());
    let (tree, root) = layout_widget(&widget, cache.rich_text_renderer(), 320);
    let content_height = tree.layout(root).unwrap().content_box_height();
    let middle = (spacing::XS + content_height / 2.0) as i32;
    for theme in [Theme::light(), Theme::dark()] {
        for scale in [1.0, 1.5, 2.0] {
            let size = (
                (64.0 * scale) as i32,
                ((content_height + 16.0) * scale) as i32,
            );
            let mut surface = surfaces::raster_n32_premul(size).unwrap();
            let canvas = surface.canvas();
            canvas.clear(Color::TRANSPARENT);
            canvas.scale((scale, scale));
            draw_kbd_content(
                canvas,
                &tree,
                root,
                Kbd::Group(&["Ctrl", LONG, "S"]),
                &cache,
                &theme,
            );
            let pixels = surface.peek_pixels().unwrap();
            let at = |x: i32, y: i32| {
                pixels.get_color(((x as f32 * scale) as i32, (y as f32 * scale) as i32))
            };
            assert_eq!(at(2, middle), Color::TRANSPARENT);
            assert_eq!(at(54, middle), Color::TRANSPARENT);
            let cap_fill = at(6, middle);
            assert_ne!(cap_fill, Color::TRANSPARENT);
            let text_top = spacing::XS + (content_height + spacing::XS) / 3.0 + BLOCK_PADDING;
            let text_bottom = 2.0 * (content_height + spacing::XS) / 3.0 - BLOCK_PADDING;
            assert!(
                (text_top.ceil() as i32..text_bottom.floor() as i32)
                    .any(|y| (13..43).any(|x| at(x, y) != cap_fill))
            );
        }
    }
}

#[test]
fn kbd_accessibility_keeps_the_full_chord_as_one_passive_leaf() {
    let keys = ["Ctrl", LONG, "S"];
    let widget = Widget::direction_provider(
        LayoutDirection::Rtl,
        Widget::kbd_group(&keys, constrained_style()),
    );
    let renderer = RichTextRenderer::new();
    let (tree, root) = layout_widget(&widget, &renderer, 320);
    let states = HashMap::new();
    let update = build_accessibility_update(
        &tree,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &states,
            focused_widget_id: None,
            viewport: (320.0, 96.0),
            direction: LayoutDirection::Ltr,
        },
    );
    assert_eq!(update.nodes.len(), 2);
    let (id, label) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Label)
        .unwrap();
    assert_eq!(label.label(), Some(keys.join(" + ").as_str()));
    assert_eq!(label.text_direction(), Some(TextDirection::RightToLeft));
    assert!(label.children().is_empty());
    assert!(!label.supports_action(Action::Focus));
    assert!(!label.supports_action(Action::Click));
    assert_ne!(*id, update.focus);
    let layout = tree.layout(root).unwrap();
    let inside = Point::new(layout.location.x + layout.size.width / 2.0, 16.0);
    assert!(hit_test(&widget, &tree, root, inside, Point::default(), &states).is_none());

    let rebuilt: Widget<'_, ()> = Widget::kbd("Esc", Style::default());
    WidgetIdSnapshot::capture(&widget)
        .unwrap()
        .validate_reconstruction(&WidgetIdSnapshot::capture(&rebuilt).unwrap())
        .unwrap();
}

#[test]
fn kbd_in_button_and_input_addon_does_not_add_an_action_or_rename_the_owner() {
    let renderer = RichTextRenderer::new();
    let widget = Widget::Row {
        children: vec![
            Widget::button_content(
                "Save",
                Widget::kbd_group(&["Ctrl", "S"], Style::default()),
                (),
                Style::default(),
                None,
                Default::default(),
            ),
            Widget::text_input(
                |_| (),
                None,
                Style {
                    size: Size::from_lengths(120.0, 40.0),
                    ..Style::default()
                },
                "Command",
                "Type here",
                crate::InputState::Idle,
                None,
                false,
            )
            .with_id(990),
            Widget::input_group_addon(
                Widget::kbd_group(&["Ctrl", "Enter"], Style::default()),
                Style::default(),
            ),
        ],
        style: Style::default(),
    }
    .with_direction(LayoutDirection::Rtl);
    let (tree, root) = layout_widget(&widget, &renderer, 320);
    let states = HashMap::new();
    let update = build_accessibility_update(
        &tree,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &states,
            focused_widget_id: Some(990),
            viewport: (320.0, 96.0),
            direction: LayoutDirection::Ltr,
        },
    );
    let node_with_label = |label| {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .unwrap()
    };
    let (button_id, button) = node_with_label("Save");
    assert!(button.supports_action(Action::Click));
    assert_eq!(button.description(), Some("Ctrl + S"));
    assert!(
        !update
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Ctrl + S"))
    );
    let (input_id, input) = node_with_label("Command");
    assert_eq!(*input_id, accesskit::NodeId(990));
    assert_eq!(update.focus, *input_id);
    assert!(input.supports_action(Action::Focus));
    let (_, addon) = node_with_label("Ctrl + Enter");
    assert_eq!(addon.role(), Role::Label);
    assert!(!addon.supports_action(Action::Focus));
    assert!(!addon.supports_action(Action::Click));

    let root_layout = tree.layout(root).unwrap();
    let [button_node, input_node, addon_node] = tree.children(root).unwrap().try_into().unwrap();
    let button_layout = tree.layout(button_node).unwrap();
    let input_layout = tree.layout(input_node).unwrap();
    let addon_layout = tree.layout(addon_node).unwrap();
    assert!(addon_layout.location.x < input_layout.location.x);
    assert!(input_layout.location.x < button_layout.location.x);

    let hit_at = |x, y| {
        hit_test(
            &widget,
            &tree,
            root,
            Point::new(root_layout.location.x + x, root_layout.location.y + y),
            Point::default(),
            &states,
        )
    };
    let keys = tree.children(button_node).unwrap()[0];
    let keys = tree.layout(keys).unwrap();
    assert!(matches!(
        hit_at(
            button_layout.location.x + keys.location.x + keys.size.width / 2.0,
            button_layout.location.y + keys.location.y + keys.size.height / 2.0,
        ),
        Some(HitResult::Message {
            focus_id: Some(id),
            msg: ()
        }) if id == button_id.0
    ));
    assert!(matches!(
        hit_at(
            input_layout.location.x + input_layout.size.width / 2.0,
            input_layout.location.y + input_layout.size.height - 4.0,
        ),
        Some(HitResult::InputFocus { id: 990, .. })
    ));
    assert!(
        hit_at(
            addon_layout.location.x + addon_layout.size.width / 2.0,
            addon_layout.location.y + addon_layout.size.height / 2.0,
        )
        .is_none()
    );
}
