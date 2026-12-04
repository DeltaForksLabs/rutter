//! Avatar trigger publication, typed messages, accessibility and keyed scopes.
use super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::{
    Avatar, AvatarGroup, AvatarMember, AvatarSize, DropdownMenuEntry as Entry, KeyedVirtualItems,
    VirtualItemKey, Widget,
};
use accesskit::{Action as A11yAction, ActionHandler, ActionRequest, NodeId, Role, TreeId};
use taffy::prelude::{Size, Style};
use winit::dpi::{PhysicalPosition, PhysicalSize};

pub(super) struct AvatarApp<const RTL: bool>;
pub(super) struct Model {
    enabled: bool,
    removed: bool,
    fresh: bool,
    topology: bool,
    menu_size: AvatarSize,
    scroll: bool,
    composed: bool,
    family: u8,
    keys: Vec<VirtualItemKey>,
    messages: Vec<u64>,
}
fn style(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Default::default()
    }
}
fn face() -> Avatar<'static> {
    Avatar::new("Ana · القاهرة 東京")
        .unwrap()
        .with_initials("A\u{301}S")
        .unwrap()
        .with_status(skia_safe::Color::GREEN, "Available")
        .unwrap()
        .with_notifications(u64::MAX, "unread notifications")
        .unwrap()
}
fn menu<'a>(message: u64, topology: bool, size: AvatarSize) -> Widget<'a, u64> {
    let mut entries = vec![
        Entry::item("Profile", message).with_shortcut("P"),
        Entry::submenu(
            "Account",
            vec![Entry::submenu(
                "Export",
                vec![
                    Entry::checkbox("Notify", true, message + 1),
                    Entry::radio("Public", true, message + 2),
                ],
            )],
        ),
        Entry::disabled_item("Unavailable"),
    ];
    if topology {
        entries.reverse();
    }
    Widget::avatar_menu(face().with_size(size), entries, style(64.0, 64.0)).with_id(42)
}
fn item<'a, const FRESH: bool, const COMPOSED: bool>(index: usize) -> Option<Widget<'a, u64>> {
    assert!(index < 4, "only visible items may be materialized");
    let face = menu(
        100 + index as u64 + if FRESH { 1000 } else { 0 },
        false,
        AvatarSize::Large,
    );
    Some(if COMPOSED {
        Widget::button_content(
            "Outer",
            face,
            99,
            style(80.0, 80.0),
            None,
            Default::default(),
        )
        .with_id(43)
    } else {
        face
    })
}
fn builder<'a>(fresh: bool, composed: bool) -> &'a dyn Fn(usize) -> Option<Widget<'a, u64>> {
    match (fresh, composed) {
        (false, false) => &item::<false, false>,
        (true, false) => &item::<true, false>,
        (false, true) => &item::<false, true>,
        (true, true) => &item::<true, true>,
    }
}
impl<const RTL: bool> AppLogic for AvatarApp<RTL> {
    type State = Model;
    type Message = u64;
    fn new(_: &mut FontSystem) -> Model {
        Model {
            enabled: true,
            removed: false,
            fresh: false,
            topology: false,
            menu_size: AvatarSize::Large,
            scroll: false,
            composed: false,
            family: 0,
            keys: (1..=3)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            messages: vec![],
        }
    }
    fn view(state: &mut Model) -> Widget<'_, u64> {
        if state.family > 0 {
            let items =
                KeyedVirtualItems::try_new(&state.keys, builder(state.fresh, state.composed))
                    .unwrap();
            return match state.family {
                1 => Widget::interactive_virtual_list_content(
                    80.0,
                    items,
                    |_| 900,
                    style(320.0, 180.0),
                ),
                2 => Widget::interactive_virtual_grid_content(
                    2,
                    80.0,
                    items,
                    |_| 900,
                    style(320.0, 180.0),
                ),
                3 => Widget::interactive_carousel_view(
                    items,
                    |_| 900,
                    crate::CarouselConfig::uncontained(100.0).unwrap(),
                    style(320.0, 100.0),
                ),
                _ => unreachable!(),
            }
            .with_id(90)
            .enabled(state.enabled);
        }
        let mut children = Vec::new();
        if state.scroll {
            children.push(Widget::Spacer {
                style: style(320.0, 240.0),
            });
        }
        if !state.removed {
            children.extend([
                Widget::avatar(face(), style(64.0, 64.0)).with_id(1),
                menu(
                    if state.fresh { 77 } else { 20 },
                    state.topology,
                    state.menu_size,
                )
                .enabled(state.enabled),
                Widget::avatar_menu(face(), vec![Entry::item("Never", 999)], style(64.0, 64.0))
                    .with_id(4)
                    .enabled(false),
                Widget::avatar_group(
                    AvatarGroup::new(
                        "Team",
                        (1..=4)
                            .map(|key| AvatarMember::new(key, face()).unwrap())
                            .collect(),
                    )
                    .unwrap()
                    .with_visible_limit(2)
                    .unwrap(),
                    style(160.0, 48.0),
                )
                .with_id(5),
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
            Widget::scroll_view(document, style(320.0, 100.0)).with_id(9)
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
fn publish<const RTL: bool>(r: &mut RutterRunner<AvatarApp<RTL>>) {
    r.refresh_layout_before_keyboard_input().unwrap();
    assert!(r.fatal_error.is_none());
}
pub(super) fn runner<const RTL: bool>(
    scale: f64,
    family: u8,
    enabled: bool,
    composed: bool,
) -> RutterRunner<AvatarApp<RTL>> {
    let mut engine = RutterEngine::<AvatarApp<RTL>>::new().unwrap();
    engine.app_state.family = family;
    engine.app_state.enabled = enabled;
    engine.app_state.composed = composed;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new((320.0 * scale) as u32, (400.0 * scale) as u32),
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
fn key<const RTL: bool>(r: &mut RutterRunner<AvatarApp<RTL>>, key: NamedKey) {
    r.handle_key(&Key::Named(key), false);
    publish(r);
}
fn action<const RTL: bool>(r: &mut RutterRunner<AvatarApp<RTL>>, id: u64, action: A11yAction) {
    r.engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(id),
            data: None,
        });
    r.process_accessibility_actions();
    publish(r);
}
fn click<const RTL: bool>(r: &mut RutterRunner<AvatarApp<RTL>>, point: Point) {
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
fn nodes<const RTL: bool>(r: &mut RutterRunner<AvatarApp<RTL>>) -> accesskit::TreeUpdate {
    let widget = AvatarApp::<RTL>::view(&mut r.engine.app_state);
    crate::accessibility::build_accessibility_update_with_native(
        &r.engine.taffy,
        &widget,
        r.engine.last_root_node,
        crate::accessibility::AccessibilityInputs {
            input_states: &r.engine.input_states,
            widget_states: &r.engine.widget_states,
            focused_widget_id: r.engine.focused_widget_id,
            viewport: (320.0, 400.0),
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
fn open<const RTL: bool>(r: &RutterRunner<AvatarApp<RTL>>, id: u64) -> bool {
    r.engine
        .widget_states
        .get(&id)
        .and_then(WidgetState::as_dropdown_menu)
        .is_some_and(|menu| menu.is_open())
}

fn input_contract<const RTL: bool>() {
    for scale in [1.0, 1.5, 2.0] {
        let mut r = runner::<RTL>(scale, 0, true, false);
        assert_eq!(r.engine.runtime_caches.focus_order, [42]);
        assert_eq!(r.engine.runtime_caches.dropdown_menus.len(), 1);
        let update = nodes(&mut r);
        for (id, role, focus, disabled) in [
            (1, Role::Image, false, false),
            (42, Role::Button, true, false),
            (4, Role::Button, false, true),
            (5, Role::Group, false, false),
        ] {
            let node = &update.nodes.iter().find(|(key, _)| key.0 == id).unwrap().1;
            assert_eq!(node.role(), role);
            assert_eq!(node.supports_action(A11yAction::Focus), focus);
            assert_eq!(node.is_disabled(), disabled);
            if id != 5 {
                assert_eq!(node.label(), Some(face().accessible_label().as_str()));
                assert!(node.children().is_empty());
            }
        }
        key(&mut r, NamedKey::Tab);
        assert_eq!(r.engine.focused_widget_id, Some(42));
        key(&mut r, NamedKey::Enter);
        assert!(open(&r, 42));
        key(&mut r, NamedKey::Enter);
        assert_eq!(r.engine.app_state.messages, [20]);
        assert!(!open(&r, 42));
        action(&mut r, 42, A11yAction::Click);
        assert!(open(&r, 42));
        key(&mut r, NamedKey::ArrowDown);
        key(
            &mut r,
            if RTL {
                NamedKey::ArrowLeft
            } else {
                NamedKey::ArrowRight
            },
        );
        key(
            &mut r,
            if RTL {
                NamedKey::ArrowLeft
            } else {
                NamedKey::ArrowRight
            },
        );
        let update = nodes(&mut r);
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::MenuItemCheckBox)
        );
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::MenuItemRadio)
        );
        key(&mut r, NamedKey::Enter);
        assert_eq!(r.engine.app_state.messages, [20, 21]);
        click(&mut r, Point::new(if RTL { 288.0 } else { 32.0 }, 96.0));
        assert!(open(&r, 42));
        key(&mut r, NamedKey::Escape);
        action(&mut r, 4, A11yAction::Click);
        assert!(!open(&r, 4));
    }
}
#[test]
fn avatar_input_a11y_nested_menu_ltr() {
    input_contract::<false>();
}
#[test]
fn avatar_input_a11y_nested_menu_rtl() {
    input_contract::<true>();
}

#[test]
fn avatar_size_changes_hit_bounds_and_live_menu_anchor_without_changing_id() {
    resize_contract::<false>();
    resize_contract::<true>();
}

fn resize_contract<const RTL: bool>() {
    use crate::render::select_overlay::collector::collect_open_dropdown_overlays_with_resources;
    let mut r = runner::<RTL>(1.5, 0, true, false);
    let edge = Point::new(if RTL { 268.0 } else { 52.0 }, 96.0);
    for (size, diameter) in [(AvatarSize::Small, 24.0), (AvatarSize::ExtraLarge, 64.0)] {
        r.engine.app_state.menu_size = size;
        r.engine.layout_dirty = true;
        publish(&mut r);
        let update = nodes(&mut r);
        let trigger = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == NodeId(42))
            .unwrap()
            .1;
        let bounds = trigger.bounds().unwrap();
        assert_eq!(
            (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0),
            (diameter, diameter)
        );
        assert_eq!(r.engine.runtime_caches.focus_order, [42]);
        click(&mut r, edge);
        assert_eq!(open(&r, 42), size == AvatarSize::ExtraLarge);
        if size == AvatarSize::Small {
            action(&mut r, 42, A11yAction::Click);
        }
        assert!(open(&r, 42));
        let widget = AvatarApp::<RTL>::view(&mut r.engine.app_state);
        let resources =
            crate::render::RichTextResources::new(Some(r.engine.image_cache.rich_text_renderer()));
        let overlays = collect_open_dropdown_overlays_with_resources(
            &widget,
            &r.engine.taffy,
            r.engine.last_root_node,
            &r.engine.widget_states,
            (320.0, 400.0),
            &resources,
        );
        assert_eq!(overlays.len(), 1);
        let anchor = overlays[0].anchor;
        assert_eq!(
            (anchor.left, anchor.top, anchor.right, anchor.bottom),
            (
                bounds.x0 as f32,
                bounds.y0 as f32,
                bounds.x1 as f32,
                bounds.y1 as f32
            )
        );
        drop(overlays);
        drop(widget);
        key(&mut r, NamedKey::Escape);
    }
}

#[test]
fn avatar_open_menu_selects_painted_row_and_refreshes_messages() {
    use crate::render::RichTextResources;
    use crate::render::select_overlay::collector::collect_open_dropdown_overlays_with_resources;
    let mut r = runner::<false>(1.0, 0, true, false);
    action(&mut r, 42, A11yAction::Click);
    r.engine.app_state.fresh = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(open(&r, 42));
    let widget = AvatarApp::<false>::view(&mut r.engine.app_state);
    let resources = RichTextResources::new(Some(r.engine.image_cache.rich_text_renderer()));
    let overlays = collect_open_dropdown_overlays_with_resources(
        &widget,
        &r.engine.taffy,
        r.engine.last_root_node,
        &r.engine.widget_states,
        (320.0, 400.0),
        &resources,
    );
    assert_eq!(overlays.len(), 1);
    let surfaces = crate::widgets::dropdown_menu::build_open_menu_surfaces(
        overlays[0].anchor,
        &overlays[0].entries,
        &overlays[0].state,
        SkiaRect::from_xywh(0.0, 0.0, 320.0, 400.0),
        LayoutDirection::Ltr,
    );
    let row =
        crate::widgets::dropdown_menu::row_rect(&surfaces[0], &overlays[0].entries, 0).unwrap();
    drop(overlays);
    drop(widget);
    click(&mut r, row.center());
    assert_eq!(r.engine.app_state.messages, [77]);
}

#[test]
fn avatar_topology_disablement_and_retirement_close_stale_actions() {
    let mut r = runner::<false>(1.0, 0, true, false);
    action(&mut r, 42, A11yAction::Click);
    r.engine.app_state.topology = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(!open(&r, 42));
    action(&mut r, 42, A11yAction::Click);
    assert!(open(&r, 42));
    r.engine.app_state.enabled = false;
    r.engine.layout_dirty = true;
    action(&mut r, 42, A11yAction::Click);
    assert!(!open(&r, 42));
    assert!(r.engine.runtime_caches.focus_order.is_empty());
    r.engine.app_state.removed = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(r.engine.runtime_caches.dropdown_menus.is_empty());
    assert!(!r.engine.widget_states.contains_key(&42));
    assert!(r.engine.app_state.messages.is_empty());
}

#[test]
fn avatar_keyed_list_grid_carousel_first_publication_reorder_and_retirement() {
    for family in 1..=3 {
        let mut r = runner::<false>(1.0, family, true, false);
        let id = *r
            .engine
            .runtime_caches
            .dropdown_menus
            .iter()
            .find(|(_, runtime)| runtime.action_message(&[0]) == Some(100))
            .unwrap()
            .0;
        assert_ne!(id, 42);
        assert!(r.engine.widget_states[&id].as_dropdown_menu().is_some());
        assert!(r.engine.runtime_caches.focus_order.contains(&id));
        action(&mut r, id, A11yAction::Click);
        assert!(open(&r, id));
        key(&mut r, NamedKey::Enter);
        assert_eq!(r.engine.app_state.messages, [100]);
        r.engine.app_state.keys.swap(0, 1);
        r.engine.app_state.fresh = true;
        r.engine.layout_dirty = true;
        publish(&mut r);
        assert_eq!(
            r.engine.runtime_caches.dropdown_menus[&id].action_message(&[0]),
            Some(1101)
        );
        action(&mut r, id, A11yAction::Click);
        key(&mut r, NamedKey::Enter);
        assert_eq!(r.engine.app_state.messages, [100, 1101]);
        assert!(
            nodes(&mut r)
                .nodes
                .iter()
                .any(|(key, node)| key.0 == id && node.role() == Role::Button)
        );
        r.engine.app_state.keys.clear();
        r.engine.layout_dirty = true;
        action(&mut r, id, A11yAction::Click);
        assert!(!r.engine.widget_states.contains_key(&id));
        assert!(r.engine.runtime_caches.dropdown_menus.is_empty());
    }
}

#[test]
fn avatar_keyed_disabled_and_button_content_do_not_publish_menu_actions() {
    for family in 1..=3 {
        for (enabled, composed) in [(false, false), (true, true)] {
            let mut r = runner::<false>(1.0, family, enabled, composed);
            assert!(r.engine.runtime_caches.dropdown_menus.is_empty());
            if !enabled {
                assert!(r.engine.runtime_caches.focus_order.is_empty());
            } else {
                let outer = *r.engine.runtime_caches.buttons.keys().next().unwrap();
                action(&mut r, outer, A11yAction::Click);
                assert_eq!(r.engine.app_state.messages, [99]);
            }
        }
    }
}

#[test]
fn avatar_scroll_clipping_and_keyboard_reveal_use_live_anchor() {
    for rtl in [false, true] {
        if rtl {
            scroll_contract::<true>();
        } else {
            scroll_contract::<false>();
        }
    }
}
fn scroll_contract<const RTL: bool>() {
    let mut r = runner::<RTL>(1.0, 0, true, false);
    r.engine.app_state.scroll = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(!r.engine.runtime_caches.visible_dropdown_menus.contains(&42));
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(42));
    assert!(r.engine.widget_states[&9].as_scroll().unwrap().offset_y > 0.0);
    action(&mut r, 42, A11yAction::Click);
    assert!(open(&r, 42));
    assert!(r.engine.runtime_caches.visible_dropdown_menus.contains(&42));
    r.engine
        .widget_states
        .get_mut(&9)
        .unwrap()
        .as_scroll_mut()
        .unwrap()
        .offset_y = 0.0;
    publish(&mut r);
    assert!(!r.engine.runtime_caches.visible_dropdown_menus.contains(&42));
    assert!(!open(&r, 42));
}
