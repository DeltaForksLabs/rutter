//! Reproductions from the independent review, written before production fixes.
use super::*;
use crate::widgets::menubar::{geometry::plan_for_node, scroll_id};

pub(super) fn with_overlay<'a>(document: Widget<'a, u64>, overlay: u8) -> Widget<'a, u64> {
    if overlay == 0 {
        return document;
    }
    let foreground = Widget::menubar(
        MenubarModel::new(vec![MenubarMenu::new(
            1,
            "Foreground oversized menu",
            vec![Entry::item("Command", 400)],
        )])
        .unwrap(),
        Default::default(),
        style(80.0, 32.0),
    )
    .with_id(43);
    let overlay_style = Style {
        position: taffy::prelude::Position::Absolute,
        inset: taffy::prelude::Rect {
            left: taffy::prelude::LengthPercentageAuto::length(0.0),
            top: taffy::prelude::LengthPercentageAuto::length(0.0),
            right: taffy::prelude::LengthPercentageAuto::auto(),
            bottom: taffy::prelude::LengthPercentageAuto::auto(),
        },
        ..style(800.0, 220.0)
    };
    let foreground = match overlay {
        1 => Widget::modal(true, foreground, None, overlay_style),
        2 => Widget::dialog(
            "Review",
            "Blocking dialog",
            "Confirm",
            "Cancel",
            true,
            401,
            402,
            None,
            overlay_style,
            foreground,
        ),
        3 => Widget::popover(
            true,
            button(92, "Popover"),
            foreground,
            None,
            style(100.0, 32.0),
            style(100.0, 48.0),
        ),
        _ => unreachable!(),
    }
    .with_id(70);
    Widget::Column {
        children: vec![document, foreground],
        style: style(800.0, 220.0),
    }
}

fn set_ancestor_offset(r: &mut RutterRunner<MenubarApp<false>>, offset: f32) {
    assert!(
        !r.engine.layout_dirty,
        "reproduction must use the live-offset fast path"
    );
    r.engine
        .widget_states
        .get_mut(&9)
        .unwrap()
        .as_scroll_mut()
        .unwrap()
        .offset_y = offset;
    let revision = r.engine.layout_revision;
    publish(r);
    assert_eq!(
        r.engine.layout_revision, revision,
        "must not rebuild layout"
    );
}

#[test]
fn review_invisible_popup_row_rejects_actions_after_clean_ancestor_scroll_and_stays_closed() {
    for keyboard in [false, true] {
        let mut r = runner::<false>(80.0, 1.0);
        r.engine.app_state.scroll = true;
        r.engine.layout_dirty = true;
        publish(&mut r);
        key(&mut r, NamedKey::Tab);
        key(&mut r, NamedKey::Tab);
        let trigger = menu_id(42, 1);
        assert_eq!(r.engine.focused_widget_id, Some(trigger));
        let revealed_offset = r.engine.widget_states[&9].as_scroll().unwrap().offset_y;
        assert!(revealed_offset > 0.0);
        action(&mut r, trigger, A11yAction::Expand);
        let row = crate::widget::resolve_dropdown_item_id(trigger, &[0]);
        assert_eq!(r.engine.focused_widget_id, Some(row));
        set_ancestor_offset(&mut r, 0.0);
        if keyboard {
            key(&mut r, NamedKey::Enter);
        } else {
            action(&mut r, row, A11yAction::Click);
        }
        assert!(
            r.engine.app_state.messages.is_empty(),
            "invisible popup row must not execute a command (keyboard={keyboard})"
        );
        assert!(
            !r.dropdown_is_open(trigger),
            "suppressed popup must close on live offset reconciliation"
        );
        assert_eq!(
            r.engine.focused_widget_id, None,
            "invisible popup row must not retain focus"
        );
        set_ancestor_offset(&mut r, revealed_offset);
        assert!(
            !r.dropdown_is_open(trigger),
            "restoring visibility must not resurrect the stale popup"
        );
        action(&mut r, row, A11yAction::Click);
        assert!(r.engine.app_state.messages.is_empty());
    }
}

fn popup_row_point<const RTL: bool>(r: &mut RutterRunner<MenubarApp<RTL>>, index: usize) -> Point {
    let view = MenubarApp::<RTL>::view(&mut r.engine.app_state);
    let overlays =
        crate::render::select_overlay::collector::collect_open_dropdown_overlays_with_resources(
            &view,
            &r.engine.taffy,
            r.engine.last_root_node,
            &r.engine.widget_states,
            (800.0, 220.0),
            &crate::render::RichTextResources::new(Some(r.engine.image_cache.rich_text_renderer())),
        );
    let menu = overlays
        .iter()
        .find(|menu| menu.id == menu_id(42, 1))
        .unwrap();
    let surfaces = crate::widgets::dropdown_menu::build_open_menu_surfaces(
        menu.anchor,
        &menu.entries,
        &menu.state,
        skia_safe::Rect::from_xywh(0.0, 0.0, 800.0, 220.0),
        MenubarApp::<RTL>::locale().direction(),
    );
    crate::widgets::dropdown_menu::row_rect(&surfaces[0], &menu.entries, index)
        .unwrap()
        .center()
}

fn offsets<const RTL: bool>(r: &RutterRunner<MenubarApp<RTL>>) -> (f32, f32) {
    let node = r.engine.taffy.children(r.engine.last_root_node).unwrap()[1];
    let plan = plan_for_node(&r.engine.taffy, node, 42, &r.engine.widget_states).unwrap();
    (r.engine.runtime_caches.menubars[&42].offset, plan.offset)
}

fn assert_passive_hover<const RTL: bool>() {
    let mut r = runner::<RTL>(80.0, 1.0);
    let trigger = menu_id(42, 1);
    action(&mut r, trigger, A11yAction::Expand);
    let next =
        r.engine.runtime_caches.viewport_geometry.menubar_controls[&scroll_id(42, true)].center();
    click(&mut r, next);
    assert!(
        r.dropdown_is_open(trigger),
        "oversized trigger must still be partly visible"
    );
    let offset = offsets(&r).0;
    assert!(offset > 0.0);
    for index in [0, 2] {
        let point = popup_row_point(&mut r, index);
        move_pointer(&mut r, point);
        assert_eq!(
            offsets(&r),
            (offset, offset),
            "passive popup hover must preserve retained and calculated offsets (row={index}, rtl={RTL})"
        );
    }
    // Explicit accessibility/keyboard navigation still reveals the menu trigger.
    action(
        &mut r,
        crate::widget::resolve_dropdown_item_id(trigger, &[0]),
        A11yAction::Focus,
    );
    assert_eq!(offsets(&r), (0.0, 0.0));
    let next =
        r.engine.runtime_caches.viewport_geometry.menubar_controls[&scroll_id(42, true)].center();
    click(&mut r, next);
    key(&mut r, NamedKey::ArrowDown);
    assert_eq!(offsets(&r), (0.0, 0.0));
}

#[test]
fn review_passive_popup_hover_preserves_pointer_offset_for_same_and_other_rows_ltr_rtl() {
    assert_passive_hover::<false>();
    assert_passive_hover::<true>();
}

fn assert_blocked_scroll(overlay: u8) {
    let mut r = runner::<false>(80.0, 1.0);
    let saved = scroll_id(42, true);
    r.engine.app_state.overlay = overlay;
    r.engine.layout_dirty = true;
    publish(&mut r);
    let focus = r.engine.focused_widget_id;
    action(&mut r, saved, A11yAction::Click);
    assert_eq!(
        r.engine.runtime_caches.menubars[&42].offset, 0.0,
        "background scroll control must reject accessibility Click behind overlay {overlay}"
    );
    assert_eq!(r.engine.focused_widget_id, focus);
    let update = super::overflow::accessibility(&mut r);
    if let Some((_, node)) = update.nodes.iter().find(|(id, _)| id.0 == saved) {
        assert!(
            !node.supports_action(A11yAction::Click),
            "blocked control must not advertise Click"
        );
    }
    if overlay != 2 {
        // Match existing menu scope: Modal and Popover content own their controls;
        // Dialog currently reserves its own scope without collecting menu children.
        let foreground_id = scroll_id(43, true);
        assert!(
            update
                .nodes
                .iter()
                .any(|(id, node)| id.0 == foreground_id && node.supports_action(A11yAction::Click))
        );
        if overlay == 3 {
            let bounds = update
                .nodes
                .iter()
                .find(|(id, _)| id.0 == foreground_id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let rect = r.engine.runtime_caches.viewport_geometry.menubar_controls[&foreground_id];
            for (actual, expected) in [
                (bounds.x0, rect.left),
                (bounds.y0, rect.top),
                (bounds.x1, rect.right),
                (bounds.y1, rect.bottom),
            ] {
                assert!(
                    (actual - f64::from(expected)).abs() <= 1.0,
                    "popover control accessibility bounds must match live pointer bounds"
                );
            }
        }
        action(&mut r, foreground_id, A11yAction::Click);
        assert!(r.engine.runtime_caches.menubars[&43].offset > 0.0);
    }
    r.engine.app_state.overlay = 0;
    r.engine.layout_dirty = true;
    publish(&mut r);
    action(&mut r, saved, A11yAction::Click);
    assert!(
        r.engine.runtime_caches.menubars[&42].offset > 0.0,
        "closing the overlay restores the background scope"
    );
}

#[test]
fn review_background_scroll_control_rejects_accessibility_click_behind_modal() {
    assert_blocked_scroll(1);
}

#[test]
fn review_background_scroll_control_rejects_accessibility_click_behind_dialog() {
    assert_blocked_scroll(2);
}

#[test]
fn review_background_scroll_control_rejects_accessibility_click_behind_popover() {
    assert_blocked_scroll(3);
}
