// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::collections::HashMap;

use accesskit::{Action, Role};
use cosmic_text::{FontSystem, SwashCache};
use skia_safe::{Color, surfaces};
use taffy::prelude::{AlignItems, FlexDirection, NodeId, Size, Style, TaffyTree};
use winit::dpi::PhysicalSize;

use super::*;
use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
use crate::layout::{RutterContext, build_layout_tree, compute_layout_with_renderer};
use crate::render::hit_test::{HitResult, hit_test};
use crate::render::{
    ImageRenderCache, PaintFocus, TextBufferCache, draw_widgets_with_cache_and_custom_state,
};
use crate::{Widget, WidgetIdSnapshot};

const VIEWPORT: (u32, u32) = (320, 144);
const KEYS: Kbd<'static> = Kbd::Group(&["Ctrl", "S"]);

fn layout<Msg>(
    widget: &Widget<'_, Msg>,
    cache: &ImageRenderCache,
) -> (TaffyTree<RutterContext>, NodeId) {
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, widget, LayoutDirection::Ltr);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(VIEWPORT.0, VIEWPORT.1),
        cache.rich_text_renderer(),
    );
    (tree, root)
}

fn button() -> Widget<'static, u8> {
    Widget::Button {
        text: "Save",
        on_press: 7,
        color: None,
        variant: Default::default(),
        style: Style {
            size: Size::from_lengths(80.0, 32.0),
            ..Style::default()
        },
    }
}

fn scene(
    anchor: Widget<'static, u8>,
    direction: LayoutDirection,
    label: &'static str,
) -> Widget<'static, u8> {
    Widget::direction_provider(
        direction,
        Widget::Column {
            children: vec![Widget::tooltip_with_kbd(
                anchor,
                label,
                KEYS,
                Style::default(),
            )],
            style: Style {
                size: Size::from_lengths(VIEWPORT.0 as f32, VIEWPORT.1 as f32),
                flex_direction: FlexDirection::Column,
                align_items: Some(AlignItems::Center),
                padding: taffy::Rect::length(spacing::SM),
                ..Style::default()
            },
        },
    )
}

#[test]
fn shortcut_popup_obeys_focus_hover_disabled_state_direction_and_live_clip() {
    let mut cache = ImageRenderCache::default();
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    let mut font_cache = HashMap::new();
    let mut text_cache = TextBufferCache::default();
    let scale = 1.5;
    let theme = Theme::dark();
    let focus = button().keyboard_focus_id(&[0, 0]);
    let mouse_on_button = Point::new(160.0, 24.0);
    let mouse_away = Point::new(10.0, 24.0);
    let full_clip = Rect::new(0.0, 0.0, 320.0, 144.0);

    let mut raster = |widget: &Widget<'_, u8>, mouse, focus: PaintFocus, clip| {
        let (tree, root) = layout(widget, &cache);
        let dimensions = (
            (VIEWPORT.0 as f32 * scale) as i32,
            (VIEWPORT.1 as f32 * scale) as i32,
        );
        let mut surface = surfaces::raster_n32_premul(dimensions).unwrap();
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        canvas.scale((scale, scale));
        canvas.clip_rect(clip, None, false);
        draw_widgets_with_cache_and_custom_state(
            canvas,
            &tree,
            root,
            widget,
            &mut fonts,
            &mut swash,
            mouse,
            focus,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            &mut font_cache,
            &mut text_cache,
            &mut cache,
            false,
            &theme,
            scale,
            None,
            None,
        );
        let pixels = surface.peek_pixels().unwrap();
        let mut ink: Option<(i32, i32)> = None;
        // Ignore the button and its focus outline. The popup flips below it.
        for y in (46.0 * scale) as i32..dimensions.1 {
            for x in 0..dimensions.0 {
                if pixels.get_color((x, y)) != Color::TRANSPARENT {
                    let (left, right) = ink.unwrap_or((x, x));
                    ink = Some((left.min(x), right.max(x)));
                }
            }
        }
        ink
    };

    let ltr = scene(button(), LayoutDirection::Ltr, "Save file");
    let rtl = scene(button(), LayoutDirection::Rtl, "Save file");
    let ltr_ink = raster(&ltr, mouse_on_button, None.into(), full_clip).unwrap();
    let rtl_ink = raster(&rtl, mouse_away, focus.into(), full_clip).unwrap();
    // The 80px button is centered, so the popup starts at x=120 in LTR and
    // ends at x=200 in RTL. Allow a device pixel for antialiasing.
    assert!((ltr_ink.0 - 180).abs() <= 1);
    assert!((rtl_ink.1 - 299).abs() <= 1);
    assert_eq!(raster(&ltr, mouse_away, None.into(), full_clip), None);
    // Pointer focus is still present, but the hint follows hover instead of sticking.
    let pointer_focus = PaintFocus {
        widget: focus,
        shortcut_hint: false,
    };
    for widget in [&ltr, &rtl] {
        assert_eq!(raster(widget, mouse_away, pointer_focus, full_clip), None);
        assert!(raster(widget, mouse_on_button, pointer_focus, full_clip).is_some());
    }

    let disabled_anchor = scene(button().enabled(false), LayoutDirection::Ltr, "Save file");
    let disabled_ancestor = scene(button(), LayoutDirection::Ltr, "Save file").enabled(false);
    for widget in [disabled_anchor, disabled_ancestor] {
        assert_eq!(
            raster(&widget, mouse_on_button, focus.into(), full_clip),
            None
        );
    }

    let long = scene(
        button(),
        LayoutDirection::Rtl,
        "Save the current file — حفظ الملف الحالي",
    );
    let tight = Rect::new(130.0, 0.0, 190.0, 144.0);
    let (left, right) = raster(&long, mouse_on_button, None.into(), tight).unwrap();
    assert!(left >= (tight.left * scale) as i32 && right < (tight.right * scale) as i32);
    assert!(right - left > 30);
    assert_eq!(
        raster(&long, Point::new(125.0, 24.0), None.into(), tight),
        None
    );
    assert_eq!(
        raster(
            &long,
            mouse_away,
            focus.into(),
            Rect::new(0.0, 46.0, 320.0, 144.0)
        ),
        None
    );
    assert_eq!(
        raster(
            &ltr,
            mouse_on_button,
            None.into(),
            Rect::new(0.0, 0.0, 320.0, 58.0)
        ),
        None
    );
}

#[test]
fn shortcut_tooltip_preserves_the_legacy_child_hit_and_identity() {
    let legacy = Widget::Tooltip {
        child: Box::new(button()),
        text: "Save file",
        style: Style::default(),
    };
    let shortcut = Widget::tooltip_with_kbd(button(), "Save file", KEYS, Style::default());
    WidgetIdSnapshot::capture(&legacy)
        .unwrap()
        .validate_reconstruction(&WidgetIdSnapshot::capture(&shortcut).unwrap())
        .unwrap();
    let cache = ImageRenderCache::default();
    let states = HashMap::new();
    for widget in [legacy, shortcut] {
        let (tree, root) = layout(&widget, &cache);
        let hit = |x, y| {
            hit_test(
                &widget,
                &tree,
                root,
                Point::new(x, y),
                Point::default(),
                &states,
            )
        };
        assert!(matches!(
            hit(40.0, 16.0), Some(HitResult::Message { focus_id, msg: 7 })
                if focus_id == button().keyboard_focus_id(&[0])
        ));
        assert!(
            hit(40.0, 48.0).is_none(),
            "the popup must not receive a hit"
        );
    }
}

#[test]
fn shortcut_tooltip_appends_to_the_control_description_without_a_new_node() {
    const ID: u64 = 71;
    let control = Widget::TextInput {
        model_value: None,
        on_change: |_| (),
        on_submit: None,
        style: Style::default(),
        id: ID,
        label: "Destination",
        placeholder: "",
        state: crate::widget::InputState::Error,
        error_msg: Some("Choose a destination".into()),
        is_password: false,
    };
    let widget = Widget::tooltip_with_kbd(control, "Save destination", KEYS, Style::default());
    let (tree, root) = layout(&widget, &ImageRenderCache::default());
    let update = build_accessibility_update(
        &tree,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &HashMap::new(),
            focused_widget_id: Some(ID),
            viewport: (VIEWPORT.0 as f32, VIEWPORT.1 as f32),
            direction: LayoutDirection::Ltr,
        },
    );
    assert_eq!(update.nodes.len(), 2);
    let (id, anchor) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::TextInput)
        .unwrap();
    assert_eq!(*id, update.focus);
    assert!(anchor.supports_action(Action::Focus));
    assert_eq!(anchor.label(), Some("Destination"));
    assert_eq!(
        anchor.description(),
        Some("Choose a destination. Save destination. Ctrl + S")
    );
}
