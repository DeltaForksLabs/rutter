//! Native Badge publication, input, accessibility, scrolling and keyed scope.
use super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::{Badge, BadgeAdornment, KeyedVirtualItems, VirtualItemKey, Widget};
use accesskit::{
    Action as A11yAction, ActionHandler, ActionRequest, NodeId as AccessId, Role, TreeId,
};
use taffy::prelude::{Size, Style};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ButtonSource, MouseButton};
use winit::keyboard::{KeyCode, KeyLocation, PhysicalKey};

struct BadgeApp<const RTL: bool>;
struct Model {
    enabled: bool,
    removed: bool,
    spinner: bool,
    value: u64,
    messages: Vec<u64>,
    scroll: bool,
    family: u8,
    keys: Vec<VirtualItemKey>,
    fresh: bool,
    composed: bool,
}

fn sized(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Default::default()
    }
}
fn item<'a, const FRESH: bool, const COMPOSED: bool>(index: usize) -> Option<Widget<'a, u64>> {
    let message = 100 + index as u64 + if FRESH { 1000 } else { 0 };
    let badge = Badge::new("Keyed action")
        .unwrap()
        .with_end(BadgeAdornment::Spinner);
    if COMPOSED {
        return Some(
            Widget::button_content(
                "Outer action",
                Widget::badge(badge, sized(100.0, 24.0)).with_id(42),
                message,
                sized(120.0, 32.0),
                None,
                Default::default(),
            )
            .with_id(43),
        );
    }
    Some(Widget::badge(badge.on_press(message), sized(120.0, 32.0)).with_id(42))
}
fn item_builder<'a>(fresh: bool, composed: bool) -> &'a dyn Fn(usize) -> Option<Widget<'a, u64>> {
    match (fresh, composed) {
        (false, false) => &item::<false, false>,
        (true, false) => &item::<true, false>,
        (false, true) => &item::<false, true>,
        (true, true) => &item::<true, true>,
    }
}
impl<const RTL: bool> AppLogic for BadgeApp<RTL> {
    type State = Model;
    type Message = u64;
    fn new(_: &mut FontSystem) -> Model {
        Model {
            enabled: true,
            removed: false,
            spinner: true,
            value: 20,
            messages: vec![],
            scroll: false,
            family: 0,
            keys: (1..=3)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            fresh: false,
            composed: false,
        }
    }
    fn view(state: &mut Model) -> Widget<'_, u64> {
        if state.family > 0 {
            let builder = item_builder(state.fresh, state.composed);
            let items = KeyedVirtualItems::try_new(&state.keys, builder).unwrap();
            return match state.family {
                1 => Widget::interactive_virtual_list_content(
                    48.0,
                    items,
                    |_| 900,
                    sized(320.0, 160.0),
                ),
                2 => Widget::interactive_virtual_grid_content(
                    2,
                    48.0,
                    items,
                    |_| 900,
                    sized(320.0, 160.0),
                ),
                3 => Widget::interactive_carousel_view(
                    items,
                    |_| 900,
                    crate::CarouselConfig::uncontained(140.0).unwrap(),
                    sized(320.0, 80.0),
                ),
                _ => unreachable!(),
            }
            .with_id(90)
            .enabled(state.enabled);
        }
        let mut children = vec![];
        if state.scroll {
            children.push(Widget::Spacer {
                style: sized(120.0, 180.0),
            });
        }
        if !state.removed {
            let art = if state.spinner {
                BadgeAdornment::Spinner
            } else {
                BadgeAdornment::None
            };
            children.extend([
                Widget::badge(Badge::new("Passive label").unwrap(), sized(120.0, 24.0)).with_id(1),
                Widget::badge(
                    Badge::new("Action")
                        .unwrap()
                        .with_start(art)
                        .with_end(art)
                        .on_press(state.value),
                    sized(120.0, 32.0),
                )
                .with_id(2)
                .enabled(state.enabled),
                Widget::badge(
                    Badge::new("Link with long mixed label · القاهرة 東京")
                        .unwrap()
                        .with_accessible_label("Full navigation destination")
                        .unwrap()
                        .on_follow(30),
                    sized(120.0, 32.0),
                )
                .with_id(3)
                .enabled(state.enabled),
                Widget::badge(
                    Badge::new("Disabled").unwrap().on_press(40),
                    sized(120.0, 32.0),
                )
                .with_id(4)
                .enabled(false),
            ]);
        }
        let document = Widget::Column {
            children,
            style: Style {
                flex_shrink: 0.0,
                align_items: Some(taffy::AlignItems::FlexStart),
                ..Default::default()
            },
        };
        if state.scroll {
            Widget::scroll_view(document, sized(320.0, 100.0)).with_id(9)
        } else {
            document
        }
    }
    fn update(state: &mut Model, message: u64, _: &mut arboard::Clipboard) {
        state.messages.push(message);
    }
    fn locale() -> crate::Locale {
        crate::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }
}

fn publish<const RTL: bool>(r: &mut RutterRunner<BadgeApp<RTL>>) {
    r.refresh_layout_before_keyboard_input().unwrap();
    assert!(r.fatal_error.is_none());
}
fn runner<const RTL: bool>(scale: f64, family: u8) -> RutterRunner<BadgeApp<RTL>> {
    configured_runner::<RTL>(scale, family, true, false)
}
fn configured_runner<const RTL: bool>(
    scale: f64,
    family: u8,
    enabled: bool,
    composed: bool,
) -> RutterRunner<BadgeApp<RTL>> {
    let mut engine = RutterEngine::<BadgeApp<RTL>>::new().unwrap();
    engine.app_state.family = family;
    engine.app_state.enabled = enabled;
    engine.app_state.composed = composed;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new((320.0 * scale) as u32, (200.0 * scale) as u32),
        scale,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    engine.scale_factor = scale as f32;
    let mut r = RutterRunner::with_engine(engine);
    r.active_window_id = Some(WindowId::from_raw(1));
    publish(&mut r);
    r
}
fn key<const RTL: bool>(r: &mut RutterRunner<BadgeApp<RTL>>, key: Key) {
    r.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::KeyboardInput {
            device_id: None,
            is_synthetic: false,
            event: KeyEvent {
                physical_key: PhysicalKey::Code(KeyCode::Tab),
                logical_key: key.clone(),
                text: None,
                location: KeyLocation::Standard,
                state: ElementState::Pressed,
                repeat: false,
                text_with_all_modifiers: None,
                key_without_modifiers: key,
            },
        },
    );
    publish(r);
}
fn action<const RTL: bool>(r: &mut RutterRunner<BadgeApp<RTL>>, id: u64, action: A11yAction) {
    r.engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: AccessId(id),
            data: None,
        });
    r.process_accessibility_actions();
    publish(r);
}
fn click<const RTL: bool>(r: &mut RutterRunner<BadgeApp<RTL>>, point: Point) {
    let scale = f64::from(r.engine.scale_factor);
    for state in [ElementState::Pressed, ElementState::Released] {
        r.window_event(
            &MemoryEventLoop::default(),
            WindowId::from_raw(1),
            WindowEvent::PointerButton {
                device_id: None,
                primary: true,
                position: PhysicalPosition::new(
                    f64::from(point.x) * scale,
                    f64::from(point.y) * scale,
                ),
                button: ButtonSource::Mouse(MouseButton::Left),
                state,
                is_macos_activation_click: false,
            },
        );
    }
    publish(r);
}
fn nodes<const RTL: bool>(r: &mut RutterRunner<BadgeApp<RTL>>) -> accesskit::TreeUpdate {
    let widget = BadgeApp::<RTL>::view(&mut r.engine.app_state);
    crate::accessibility::build_accessibility_update_with_native(
        &r.engine.taffy,
        &widget,
        r.engine.last_root_node,
        crate::accessibility::AccessibilityInputs {
            input_states: &r.engine.input_states,
            widget_states: &r.engine.widget_states,
            focused_widget_id: r.engine.focused_widget_id,
            viewport: (320.0, 200.0),
            direction: if RTL {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            },
        },
        None,
        Some(r.engine.image_cache.rich_text_renderer()),
    )
}

fn input_contract<const RTL: bool>() {
    for scale in [1.0, 1.5, 2.0] {
        let mut r = runner::<RTL>(scale, 0);
        assert_eq!(r.engine.runtime_caches.focus_order, [2, 3]);
        assert_eq!(r.engine.runtime_caches.buttons.len(), 2);
        key(&mut r, Key::Named(NamedKey::Tab));
        assert_eq!(r.engine.focused_widget_id, Some(2));
        key(&mut r, Key::Character(" ".into()));
        key(&mut r, Key::Named(NamedKey::Enter));
        key(&mut r, Key::Named(NamedKey::Tab));
        assert_eq!(r.engine.focused_widget_id, Some(3));
        key(&mut r, Key::Character(" ".into()));
        assert_eq!(r.engine.app_state.messages, [20, 20]);
        key(&mut r, Key::Named(NamedKey::Enter));
        assert_eq!(r.engine.app_state.messages, [20, 20, 30]);
        let children = r.engine.taffy.children(r.engine.last_root_node).unwrap();
        let root_origin = r
            .engine
            .taffy
            .layout(r.engine.last_root_node)
            .unwrap()
            .location;
        let centers = children
            .iter()
            .map(|node| {
                let l = r.engine.taffy.layout(*node).unwrap();
                Point::new(
                    root_origin.x + l.location.x + l.size.width / 2.0,
                    root_origin.y + l.location.y + l.size.height / 2.0,
                )
            })
            .collect::<Vec<_>>();
        for point in centers {
            click(&mut r, point);
        }
        assert_eq!(r.engine.app_state.messages, [20, 20, 30, 20, 30]);
        for id in 1..=4 {
            action(&mut r, id, A11yAction::Click);
        }
        assert_eq!(r.engine.app_state.messages, [20, 20, 30, 20, 30, 20, 30]);
        let update = nodes(&mut r);
        for (id, role, label, interactive, disabled) in [
            (1, Role::Label, "Passive label", false, false),
            (2, Role::Button, "Action", true, false),
            (3, Role::Link, "Full navigation destination", true, false),
            (4, Role::Button, "Disabled", false, true),
        ] {
            let node = &update
                .nodes
                .iter()
                .find(|(key, _)| *key == AccessId(id))
                .unwrap()
                .1;
            assert_eq!(node.role(), role);
            assert_eq!(node.label(), Some(label));
            assert_eq!(node.supports_action(A11yAction::Click), interactive);
            assert_eq!(node.supports_action(A11yAction::Focus), interactive);
            assert_eq!(node.is_disabled(), disabled);
            assert!(node.children().is_empty());
        }
        assert_eq!(
            update
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::ProgressIndicator)
                .count(),
            0
        );
        assert!(
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == AccessId(2))
                .unwrap()
                .1
                .is_busy()
        );
    }
}
#[test]
fn badge_native_passive_action_link_disabled_pointer_keyboard_and_accessibility() {
    input_contract::<false>();
    input_contract::<true>();
}

#[test]
fn badge_rebuild_uses_latest_message_and_retires_spinners_and_stale_actions() {
    let mut r = runner::<false>(1.0, 0);
    assert!(r.engine.widget_states[&2].as_anim().is_some());
    assert!(r.engine.has_animated);
    r.engine.app_state.value = 77;
    r.engine.app_state.spinner = false;
    r.engine.layout_dirty = true;
    action(&mut r, 2, A11yAction::Click);
    assert_eq!(r.engine.app_state.messages, [77]);
    assert!(!r.engine.widget_states.contains_key(&2));
    assert!(!r.engine.has_animated);
    r.engine.app_state.enabled = false;
    r.engine.layout_dirty = true;
    action(&mut r, 2, A11yAction::Click);
    action(&mut r, 3, A11yAction::Focus);
    assert!(r.engine.runtime_caches.buttons.is_empty());
    assert!(r.engine.runtime_caches.breadcrumb_links.is_empty());
    assert!(r.engine.runtime_caches.focus_order.is_empty());
    assert_eq!(r.engine.app_state.messages, [77]);
    r.engine.app_state.enabled = true;
    r.engine.app_state.spinner = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(r.engine.widget_states.contains_key(&2));
    r.engine.app_state.removed = true;
    r.engine.layout_dirty = true;
    action(&mut r, 2, A11yAction::Click);
    assert!(r.engine.widget_states.is_empty());
    assert!(r.engine.runtime_caches.buttons.is_empty());
    assert!(!r.engine.has_animated);
    assert_eq!(r.engine.app_state.messages, [77]);
}

#[test]
fn badge_keyboard_and_pointer_refresh_the_published_message_before_activation() {
    let mut r = runner::<false>(1.0, 0);
    key(&mut r, Key::Named(NamedKey::Tab));
    r.engine.app_state.value = 55;
    r.engine.layout_dirty = true;
    key(&mut r, Key::Named(NamedKey::Enter));
    assert_eq!(r.engine.app_state.messages, [55]);
    r.engine.app_state.value = 56;
    r.engine.layout_dirty = true;
    click(&mut r, Point::new(60.0, 40.0));
    assert_eq!(r.engine.app_state.messages, [55, 56]);
    r.engine.app_state.removed = true;
    r.engine.layout_dirty = true;
    key(&mut r, Key::Named(NamedKey::Enter));
    click(&mut r, Point::new(60.0, 40.0));
    assert_eq!(r.engine.app_state.messages, [55, 56]);
}

#[test]
fn badge_keyboard_reveals_ancestor_scroll_view_in_both_directions() {
    fn check<const RTL: bool>() {
        let mut r = runner::<RTL>(1.0, 0);
        r.engine.app_state.scroll = true;
        r.engine.layout_dirty = true;
        publish(&mut r);
        key(&mut r, Key::Named(NamedKey::Tab));
        assert_eq!(r.engine.focused_widget_id, Some(2));
        assert!(r.engine.widget_states[&9].as_scroll().unwrap().offset_y > 0.0);
        key(&mut r, Key::Named(NamedKey::Enter));
        assert_eq!(r.engine.app_state.messages, [20]);
    }
    check::<false>();
    check::<true>();
}

#[test]
fn badge_scoped_keyed_list_grid_and_carousel_preserve_identity_and_refresh_messages() {
    for family in 1..=3 {
        let mut r = runner::<false>(1.0, family);
        let before_fonts = crate::render::RichTextRenderer::construction_count();
        let id = *r
            .engine
            .runtime_caches
            .buttons
            .iter()
            .find(|(_, msg)| **msg == 100)
            .unwrap()
            .0;
        assert_ne!(id, 42, "manual item-local IDs must be scoped by key");
        assert!(r.engine.runtime_caches.focus_order.contains(&id));
        assert!(r.engine.widget_states[&id].as_anim().is_some());
        action(&mut r, id, A11yAction::Click);
        assert_eq!(r.engine.app_state.messages, [100]);
        r.engine.app_state.keys.swap(0, 1);
        r.engine.app_state.fresh = true;
        r.engine.layout_dirty = true;
        publish(&mut r);
        assert_eq!(r.engine.runtime_caches.buttons.get(&id), Some(&1101));
        action(&mut r, id, A11yAction::Focus);
        key(&mut r, Key::Named(NamedKey::Enter));
        assert_eq!(r.engine.app_state.messages, [100, 1101]);
        let update = nodes(&mut r);
        assert!(
            update
                .nodes
                .iter()
                .any(|(key, node)| *key == AccessId(id) && node.role() == Role::Button)
        );
        r.engine.app_state.keys.clear();
        r.engine.layout_dirty = true;
        action(&mut r, id, A11yAction::Click);
        assert!(!r.engine.widget_states.contains_key(&id));
        assert!(!r.engine.runtime_caches.buttons.contains_key(&id));
        assert_eq!(r.engine.app_state.messages, [100, 1101]);
        assert_eq!(
            crate::render::RichTextRenderer::construction_count(),
            before_fonts
        );
    }
}

#[test]
fn badge_disabled_keyed_collections_retain_spinner_phase_on_clean_refresh() {
    for family in 1..=3 {
        let mut r = configured_runner::<false>(1.0, family, false, false);
        let ids = r
            .engine
            .widget_states
            .iter_mut()
            .filter_map(|(id, state)| {
                let anim = state.as_anim_mut()?;
                anim.angle = 37.0;
                Some(*id)
            })
            .collect::<Vec<_>>();
        assert!(
            !ids.is_empty(),
            "first publication must seed visible spinners"
        );
        assert!(!r.engine.layout_dirty);
        publish(&mut r);
        assert!(r.engine.has_animated, "family {family}: spinner state lost");
        for id in ids {
            let anim = r
                .engine
                .widget_states
                .get(&id)
                .and_then(WidgetState::as_anim);
            assert_eq!(anim.map(|anim| anim.angle), Some(37.0), "family {family}");
            action(&mut r, id, A11yAction::Click);
        }
        assert!(r.engine.runtime_caches.buttons.is_empty());
        assert!(r.engine.runtime_caches.focus_order.is_empty());
        assert!(r.engine.app_state.messages.is_empty());
        r.engine.app_state.keys.clear();
        r.engine.layout_dirty = true;
        publish(&mut r);
        assert!(!r.engine.has_animated);
    }
}

#[test]
fn badge_keyed_button_content_seeds_passive_spinners_on_first_publication() {
    for family in 1..=3 {
        let mut r = configured_runner::<false>(1.0, family, true, true);
        let ids = r
            .engine
            .widget_states
            .iter()
            .filter_map(|(id, state)| state.as_anim().map(|_| *id))
            .collect::<Vec<_>>();
        assert!(
            !ids.is_empty(),
            "family {family}: no animation on first publication"
        );
        assert!(r.engine.has_animated);
        for id in &ids {
            assert!(!r.engine.runtime_caches.buttons.contains_key(id));
            assert!(!r.engine.runtime_caches.focus_order.contains(id));
            action(&mut r, *id, A11yAction::Click);
        }
        assert!(r.engine.app_state.messages.is_empty());
        let outer = *r
            .engine
            .runtime_caches
            .buttons
            .iter()
            .find(|(_, message)| **message == 100)
            .unwrap()
            .0;
        action(&mut r, outer, A11yAction::Click);
        assert_eq!(r.engine.app_state.messages, [100]);
        r.engine.app_state.keys.clear();
        r.engine.layout_dirty = true;
        publish(&mut r);
        assert!(
            ids.iter()
                .all(|id| !r.engine.widget_states.contains_key(id))
        );
        assert!(!r.engine.has_animated);
    }
}
