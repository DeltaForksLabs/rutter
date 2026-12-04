//! Inline overflow controls exercise the actual paint/hit/action geometry.
use super::*;
use crate::accessibility::{AccessibilityInputs, build_accessibility_update_with_native};
use crate::widgets::menubar::scroll_id;

fn control<const RTL: bool>(r: &RutterRunner<MenubarApp<RTL>>, forward: bool) -> skia_safe::Rect {
    r.engine.runtime_caches.viewport_geometry.menubar_controls[&scroll_id(42, forward)]
}

pub(super) fn accessibility<const RTL: bool>(
    r: &mut RutterRunner<MenubarApp<RTL>>,
) -> accesskit::TreeUpdate {
    let view = MenubarApp::<RTL>::view(&mut r.engine.app_state);
    build_accessibility_update_with_native(
        &r.engine.taffy,
        &view,
        r.engine.last_root_node,
        AccessibilityInputs {
            input_states: &r.engine.input_states,
            widget_states: &r.engine.widget_states,
            focused_widget_id: r.engine.focused_widget_id,
            viewport: (800.0, 220.0),
            direction: MenubarApp::<RTL>::locale().direction(),
        },
        None,
        Some(r.engine.image_cache.rich_text_renderer()),
    )
}

fn assert_pointer_reachability<const RTL: bool>(width: f32) {
    let mut r = runner::<RTL>(width, 1.0);
    let mut visited = std::collections::HashSet::new();
    assert_eq!(control(&r, true).left > control(&r, false).left, !RTL);
    for _ in 0..128 {
        let visible = triggers(&mut r);
        let start = control(&r, false).left.min(control(&r, true).left) + 24.0;
        let end = control(&r, false).right.max(control(&r, true).right) - 24.0;
        for trigger in visible {
            // Window coordinates include the parent's RTL start alignment.
            assert!(trigger.visible_anchor.left >= start);
            assert!(trigger.visible_anchor.right <= end + 1.0);
            if visited.insert(trigger.id) {
                click(&mut r, trigger.visible_anchor.center());
                assert!(
                    r.dropdown_is_open(trigger.id),
                    "pointer must open each reachable menu"
                );
            }
        }
        let scroll = r.engine.runtime_caches.menubars[&42].scroll.unwrap();
        if !scroll.controls[1].enabled {
            break;
        }
        let active = r.engine.runtime_caches.menubars[&42].active;
        let point = control(&r, true).center();
        click(&mut r, point);
        assert_eq!(r.engine.runtime_caches.menubars[&42].active, active);
    }
    assert_eq!(
        visited,
        [1, 3, 4, 5]
            .map(|key| menu_id(42, key))
            .into_iter()
            .collect()
    );
    assert_eq!(
        r.engine.runtime_caches.menubars[&42].offset,
        r.engine.runtime_caches.menubars[&42]
            .scroll
            .unwrap()
            .max_offset
    );
    for _ in 0..128 {
        if !r.engine.runtime_caches.menubars[&42]
            .scroll
            .unwrap()
            .controls[0]
            .enabled
        {
            break;
        }
        let point = control(&r, false).center();
        click(&mut r, point);
    }
    assert_eq!(r.engine.runtime_caches.menubars[&42].offset, 0.0);
    assert!(
        r.engine.app_state.messages.is_empty(),
        "scroll/menu triggers never activate document commands"
    );
}

#[test]
fn menubar_pointer_alone_reaches_every_menu_and_scrolls_back_at_80_320_ltr_rtl() {
    for width in [80.0, 320.0] {
        assert_pointer_reachability::<false>(width);
        assert_pointer_reachability::<true>(width);
    }
}

#[test]
fn menubar_scroll_closes_hidden_popup_retains_roving_selection_and_consumes_disabled_end() {
    let mut r = runner::<false>(80.0, 1.0);
    let file = menu_id(42, 1);
    let point = triggers(&mut r)
        .into_iter()
        .find(|trigger| trigger.id == file)
        .unwrap()
        .visible_anchor
        .center();
    click(&mut r, point);
    assert!(r.dropdown_is_open(file));
    for _ in 0..20 {
        let point = control(&r, true).center();
        click(&mut r, point);
        if !r.dropdown_is_open(file) {
            break;
        }
    }
    assert!(!r.dropdown_is_open(file));
    assert_eq!(r.engine.focused_widget_id, Some(file));
    assert_eq!(r.engine.runtime_caches.menubars[&42].active, Some(file));
    let offset = r.engine.runtime_caches.menubars[&42].offset;
    publish(&mut r);
    assert_eq!(r.engine.runtime_caches.menubars[&42].offset, offset);
    assert!(r.engine.app_state.messages.is_empty());
    key(&mut r, NamedKey::ArrowDown);
    assert!(r.dropdown_is_open(file));
    assert!(
        r.engine
            .runtime_caches
            .visible_dropdown_triggers
            .contains(&file)
    );
    // The disabled leading button remains a distinct consumed hit, not a menu.
    let point = control(&r, false).center();
    click(&mut r, point);
    assert!(r.dropdown_is_open(file));
    assert!(r.engine.app_state.messages.is_empty());
}

fn assert_narrow_switch<const RTL: bool>() {
    let mut r = runner::<RTL>(80.0, 1.0);
    action(&mut r, menu_id(42, 1), A11yAction::Expand);
    assert!(
        !r.engine
            .runtime_caches
            .visible_dropdown_triggers
            .contains(&menu_id(42, 3))
    );
    // Exercise the real switch before any redraw/publication can repair it.
    r.handle_key(
        &Key::Named(if RTL {
            NamedKey::ArrowLeft
        } else {
            NamedKey::ArrowRight
        }),
        false,
    );
    assert!(r.dropdown_is_open(menu_id(42, 3)));
    publish(&mut r);
    assert!(r.dropdown_is_open(menu_id(42, 3)));
    assert!(
        r.engine
            .runtime_caches
            .visible_dropdown_menus
            .contains(&menu_id(42, 3))
    );
    assert!(
        r.engine
            .runtime_caches
            .visible_dropdown_triggers
            .contains(&menu_id(42, 3))
    );
}

#[test]
fn menubar_keyboard_switch_opens_previously_offscreen_sibling_before_and_after_publication() {
    assert_narrow_switch::<false>();
    assert_narrow_switch::<true>();
}

fn assert_rebuild<const RTL: bool>() {
    let mut r = runner::<RTL>(80.0, 1.0);
    action(&mut r, menu_id(42, 1), A11yAction::Focus);
    for change in 0..3 {
        match change {
            0 => r.engine.app_state.reorder = true,
            1 => r.engine.app_state.removed = true,
            2 => r.engine.app_state.disabled_key = Some(5),
            _ => unreachable!(),
        }
        r.engine.layout_dirty = true;
        publish(&mut r);
        let expected = menu_id(42, [1, 5, 4][change]);
        assert_eq!(r.engine.runtime_caches.menubars[&42].active, Some(expected));
        assert_eq!(r.engine.focused_widget_id, Some(expected));
        assert!(
            r.engine
                .runtime_caches
                .visible_dropdown_triggers
                .contains(&expected),
            "reconciled selection must already be visible in the same publication"
        );
    }
}

#[test]
fn menubar_reorder_remove_disable_reveals_reconciled_key_in_same_publication() {
    assert_rebuild::<false>();
    assert_rebuild::<true>();
}

#[test]
fn menubar_overflow_controls_have_stable_button_actions_without_tab_stops_or_stale_actions() {
    let mut r = runner::<false>(80.0, 1.0);
    let order = r.engine.runtime_caches.focus_order.clone();
    let update = accessibility(&mut r);
    for forward in [false, true] {
        let id = scroll_id(42, forward);
        let node = &update
            .nodes
            .iter()
            .find(|(node_id, _)| node_id.0 == id)
            .unwrap()
            .1;
        assert_eq!(node.role(), accesskit::Role::Button);
        assert!(!node.supports_action(A11yAction::Focus));
        assert_eq!(node.supports_action(A11yAction::Click), forward);
        assert_eq!(node.is_disabled(), !forward);
        let rect = control(&r, forward);
        let bounds = node.bounds().unwrap();
        assert_eq!(
            (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
            (
                f64::from(rect.left),
                f64::from(rect.top),
                f64::from(rect.right),
                f64::from(rect.bottom)
            )
        );
        r.engine
            .widget_id_snapshot
            .as_ref()
            .unwrap()
            .validate_owner_type(id, "MenubarScroll")
            .unwrap();
    }
    action(&mut r, scroll_id(42, true), A11yAction::Click);
    assert!(r.engine.runtime_caches.menubars[&42].offset > 0.0);
    assert_eq!(r.engine.runtime_caches.focus_order, order);
    assert!(!r.any_dropdown_menu_open());
    r.engine.app_state.width = 800.0;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(r.engine.runtime_caches.menubars[&42].scroll.is_none());
    assert!(
        !accessibility(&mut r)
            .nodes
            .iter()
            .any(|(id, _)| id.0 == scroll_id(42, true))
    );
    action(&mut r, scroll_id(42, true), A11yAction::Click);
    assert_eq!(r.engine.runtime_caches.menubars[&42].offset, 0.0);
    assert!(r.engine.app_state.messages.is_empty());
    // Local horizontal overflow may retain roving focus, but fully clipping the
    // whole bar through an ancestor must still suppress focus and stale actions.
    r.engine.app_state.width = 80.0;
    r.engine.app_state.scroll = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    r.focus_widget(Some(menu_id(42, 1)));
    publish(&mut r);
    assert!(r.engine.widget_states[&9].as_scroll().unwrap().offset_y > 0.0);
    r.engine
        .widget_states
        .get_mut(&9)
        .unwrap()
        .as_scroll_mut()
        .unwrap()
        .offset_y = 0.0;
    publish(&mut r);
    assert_eq!(r.engine.focused_widget_id, None);
    action(&mut r, scroll_id(42, true), A11yAction::Click);
    assert_eq!(r.engine.runtime_caches.menubars[&42].offset, 0.0);
}

#[test]
fn menubar_scroll_controls_respect_popup_surface_priority_and_closed_bar_does_not_hijack_page_wheel()
 {
    use crate::render::dropdown_menu_overlay::DropdownMenuOverlayHit;
    let mut r = runner::<false>(80.0, 1.0);
    let hit = Some(HitResult::MenubarScroll {
        owner: 42,
        forward: true,
    });
    let surface = DropdownMenuOverlayHit::Surface {
        id: menu_id(42, 1),
        level: 0,
        max_scroll: 0.0,
    };
    assert!(!r.menubar_scroll_click(&hit, Some(&surface), MouseButton::Left));
    assert_eq!(r.engine.runtime_caches.menubars[&42].offset, 0.0);
    let unrelated = DropdownMenuOverlayHit::Dismiss { id: 123456 };
    assert!(!r.menubar_scroll_click(&hit, Some(&unrelated), MouseButton::Left));
    r.engine.app_state.scroll = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    move_pointer(&mut r, Point::new(200.0, 50.0));
    r.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::MouseWheel {
            device_id: None,
            delta: winit::event::MouseScrollDelta::LineDelta(0.0, -2.0),
            phase: winit::event::TouchPhase::Moved,
        },
    );
    publish(&mut r);
    assert!(r.engine.widget_states[&9].as_scroll().unwrap().offset_y > 0.0);
    assert_eq!(r.engine.runtime_caches.menubars[&42].offset, 0.0);
    assert!(!r.any_dropdown_menu_open());
}
