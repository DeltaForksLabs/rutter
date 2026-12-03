//! Real publication, keyboard, accessibility and responsive menu reconciliation.
use super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::widgets::breadcrumb::{item_id, overflow_id};
use crate::{
    BreadcrumbItem as Item, BreadcrumbModel, BreadcrumbOptions, DropdownMenuEntry, Widget,
};
use accesskit::{Action as A11yAction, ActionHandler, ActionRequest, NodeId, TreeId};
use taffy::prelude::{Dimension, Size, Style};
use winit::dpi::PhysicalSize;
use winit::keyboard::{KeyCode, KeyLocation, ModifiersState, PhysicalKey};

mod virtual_items;

struct BreadcrumbApp<const RTL: bool>;
struct Model {
    width: f32,
    enabled: bool,
    removed: bool,
    extra: bool,
    value: u64,
    messages: Vec<u64>,
    scroll: bool,
    height: Option<f32>,
    automatic: bool,
    before: bool,
    reorder: bool,
}

impl<const RTL: bool> AppLogic for BreadcrumbApp<RTL> {
    type State = Model;
    type Message = u64;
    fn new(_: &mut FontSystem) -> Model {
        Model {
            width: 800.0,
            enabled: true,
            removed: false,
            extra: true,
            value: 20,
            messages: Vec::new(),
            scroll: false,
            height: None,
            automatic: false,
            before: false,
            reorder: false,
        }
    }
    fn view(state: &mut Model) -> Widget<'_, u64> {
        let mut children = Vec::new();
        if state.before {
            children.push(Widget::Button {
                text: "Before",
                on_press: 98,
                style: Style {
                    size: Size::from_lengths(64.0, 32.0),
                    flex_shrink: 0.0,
                    ..Default::default()
                },
                color: None,
                variant: Default::default(),
            });
        }
        if state.scroll {
            children.push(Widget::Spacer {
                style: Style {
                    size: Size::from_lengths(320.0, 180.0),
                    flex_shrink: 0.0,
                    ..Default::default()
                },
            });
        }
        if !state.removed {
            let mut items = vec![
                Item::link(1, "Home", 1),
                Item::group(
                    2,
                    "Workspace archives",
                    vec![
                        DropdownMenuEntry::disabled_item("Unavailable"),
                        DropdownMenuEntry::submenu(
                            "More",
                            vec![DropdownMenuEntry::item("Open workspace", state.value)],
                        ),
                    ],
                ),
                Item::link(3, "Shared projects", 3),
            ];
            if state.extra {
                items.push(Item::link(4, "Components", 4));
            }
            items.extend([
                Item::link(5, "Navigation", 5),
                Item::current(6, "Current document"),
            ]);
            if state.reorder {
                items.swap(1, 2);
            }
            let breadcrumb = Widget::breadcrumb(
                BreadcrumbModel::new(items).unwrap(),
                BreadcrumbOptions::default(),
                Style {
                    size: Size {
                        width: Dimension::length(state.width),
                        height: state.height.map_or(Dimension::auto(), Dimension::length),
                    },
                    flex_shrink: 0.0,
                    ..Default::default()
                },
            );
            children.push(
                if state.automatic {
                    breadcrumb
                } else {
                    breadcrumb.with_id(42)
                }
                .enabled(state.enabled),
            );
        }
        children.push(Widget::Button {
            text: "After",
            on_press: 99,
            style: Style {
                size: Size::from_lengths(64.0, 32.0),
                flex_shrink: 0.0,
                ..Default::default()
            },
            color: None,
            variant: Default::default(),
        });
        let document = Widget::Column {
            children,
            style: Style {
                flex_direction: taffy::FlexDirection::Column,
                flex_shrink: 0.0,
                ..Default::default()
            },
        };
        if state.scroll {
            Widget::scroll_view(
                document,
                Style {
                    size: Size::from_lengths(320.0, 100.0),
                    ..Default::default()
                },
            )
            .with_id(9)
        } else {
            document
        }
    }
    fn update(state: &mut Model, message: u64, _: &mut arboard::Clipboard) {
        state.messages.push(message);
    }
    fn locale() -> crate::i18n::Locale {
        crate::i18n::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }
}

fn runner<const RTL: bool>(width: f32, scale: f64) -> RutterRunner<BreadcrumbApp<RTL>> {
    configured_runner(width, scale, false, false)
}

fn configured_runner<const RTL: bool>(
    width: f32,
    scale: f64,
    automatic: bool,
    before: bool,
) -> RutterRunner<BreadcrumbApp<RTL>> {
    let mut engine = RutterEngine::<BreadcrumbApp<RTL>>::new().unwrap();
    engine.app_state.width = width;
    engine.app_state.automatic = automatic;
    engine.app_state.before = before;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new((1000.0 * scale) as u32, (240.0 * scale) as u32),
        scale,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    engine.scale_factor = scale as f32;
    let mut runner = RutterRunner::with_engine(engine);
    runner.active_window_id = Some(WindowId::from_raw(1));
    publish(&mut runner);
    runner
}

fn publish<const RTL: bool>(runner: &mut RutterRunner<BreadcrumbApp<RTL>>) {
    runner.refresh_layout_before_keyboard_input().unwrap();
    assert!(runner.fatal_error.is_none());
}

fn key<const RTL: bool>(runner: &mut RutterRunner<BreadcrumbApp<RTL>>, key: NamedKey) {
    logical_key(runner, Key::Named(key));
}

fn logical_key<const RTL: bool>(runner: &mut RutterRunner<BreadcrumbApp<RTL>>, key: Key) {
    runner.window_event(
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
    publish(runner);
}

fn action<const RTL: bool>(
    runner: &mut RutterRunner<BreadcrumbApp<RTL>>,
    target: u64,
    action: A11yAction,
) {
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(target),
            data: None,
        });
    runner.process_accessibility_actions();
    publish(runner);
}

#[test]
fn breadcrumb_tab_order_excludes_hidden_ancestors_and_current_at_all_scales() {
    for scale in [1.0, 1.5, 2.0] {
        let mut runner = runner::<false>(320.0, scale);
        let order = runner.engine.runtime_caches.breadcrumb_focus[&42].clone();
        assert_eq!(order[0], item_id(42, 1));
        assert_eq!(order[1], overflow_id(42));
        assert!(!order.contains(&item_id(42, 2)));
        assert!(!order.contains(&item_id(42, 6)));
        for id in &order {
            key(&mut runner, NamedKey::Tab);
            assert_eq!(runner.engine.focused_widget_id, Some(*id));
        }
        runner.engine.modifiers = winit::event::Modifiers::from(ModifiersState::SHIFT);
        key(&mut runner, NamedKey::Tab);
        assert_eq!(
            runner.engine.focused_widget_id,
            Some(order[order.len() - 2])
        );
    }
}

#[test]
fn breadcrumb_link_keyboard_and_accessibility_dispatch_real_navigation_once() {
    let mut runner = runner::<false>(320.0, 1.0);
    key(&mut runner, NamedKey::Tab);
    key(&mut runner, NamedKey::Enter);
    assert_eq!(runner.engine.app_state.messages, [1]);
    action(&mut runner, item_id(42, 1), A11yAction::Click);
    assert_eq!(runner.engine.app_state.messages, [1, 1]);
    action(&mut runner, item_id(42, 6), A11yAction::Click);
    assert_eq!(runner.engine.app_state.messages, [1, 1]);
}

#[test]
fn breadcrumb_group_keyboard_handles_nested_menu_and_escape_in_rtl() {
    let mut runner = runner::<true>(800.0, 1.0);
    action(&mut runner, item_id(42, 2), A11yAction::Focus);
    key(&mut runner, NamedKey::ArrowDown);
    assert!(runner.dropdown_is_open(item_id(42, 2)));
    key(&mut runner, NamedKey::ArrowDown);
    key(&mut runner, NamedKey::ArrowLeft);
    key(&mut runner, NamedKey::Enter);
    assert_eq!(runner.engine.app_state.messages, [20]);
    assert_eq!(runner.engine.focused_widget_id, Some(item_id(42, 2)));
    key(&mut runner, NamedKey::Enter);
    key(&mut runner, NamedKey::Escape);
    assert!(!runner.dropdown_is_open(item_id(42, 2)));
}

#[test]
fn breadcrumb_overflow_preserves_nested_group_keyboard_access_and_latest_messages() {
    let mut runner = runner::<false>(240.0, 1.0);
    let overflow = overflow_id(42);
    action(&mut runner, overflow, A11yAction::Expand);
    key(&mut runner, NamedKey::ArrowRight);
    key(&mut runner, NamedKey::ArrowDown);
    key(&mut runner, NamedKey::ArrowRight);
    runner.engine.app_state.value = 27;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(runner.dropdown_is_open(overflow));
    key(&mut runner, NamedKey::Enter);
    assert_eq!(runner.engine.app_state.messages, [27]);
    assert!(!runner.dropdown_is_open(overflow));
    assert_eq!(runner.engine.focused_widget_id, Some(overflow));
}

#[test]
fn breadcrumb_resize_closes_changed_membership_and_removes_hidden_runtime_targets() {
    let mut runner = runner::<false>(240.0, 1.0);
    let overflow = overflow_id(42);
    action(&mut runner, overflow, A11yAction::Expand);
    runner.engine.app_state.width = 800.0;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(!runner.dropdown_is_open(overflow));
    assert!(
        !runner
            .engine
            .runtime_caches
            .dropdown_menus
            .contains_key(&overflow)
    );
    assert!(
        runner
            .engine
            .runtime_caches
            .dropdown_menus
            .contains_key(&item_id(42, 2))
    );
    assert!(runner.engine.runtime_caches.breadcrumb_focus[&42].contains(&item_id(42, 2)));
    runner.engine.app_state.width = 240.0;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    action(&mut runner, overflow, A11yAction::Expand);
    runner.engine.app_state.extra = false;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(!runner.dropdown_is_open(overflow));
    assert!(runner.engine.app_state.messages.is_empty());
}

#[test]
fn breadcrumb_disable_and_removal_reject_stale_actions_and_clear_runtime_maps() {
    let mut runner = runner::<false>(240.0, 1.0);
    let overflow = overflow_id(42);
    action(&mut runner, overflow, A11yAction::Expand);
    runner.engine.app_state.enabled = false;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(!runner.dropdown_is_open(overflow));
    assert!(
        !runner
            .engine
            .runtime_caches
            .buttons
            .contains_key(&item_id(42, 1))
    );
    assert!(runner.engine.runtime_caches.dropdown_menus.is_empty());
    action(&mut runner, item_id(42, 1), A11yAction::Click);
    action(&mut runner, overflow, A11yAction::Expand);
    assert!(runner.engine.app_state.messages.is_empty());
    runner.engine.app_state.removed = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(!runner.engine.widget_states.contains_key(&overflow));
    assert!(runner.engine.runtime_caches.dropdown_menu_items.is_empty());
}

#[test]
fn breadcrumb_tab_reveals_target_through_scroll_ancestor() {
    let mut runner = runner::<false>(320.0, 1.0);
    runner.engine.app_state.scroll = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    key(&mut runner, NamedKey::Tab);
    assert_eq!(runner.engine.focused_widget_id, Some(item_id(42, 1)));
    let scroll = runner.engine.widget_states[&9].as_scroll().unwrap();
    assert!(scroll.offset_y > 0.0);
    assert!(
        runner
            .engine
            .runtime_caches
            .visible_dropdown_triggers
            .contains(&overflow_id(42))
    );
}

#[test]
fn breadcrumb_automatic_identity_survives_ancestor_insertion_removal_and_reorder() {
    let mut runner = configured_runner::<false>(800.0, 1.0, true, false);
    let owner = *runner
        .engine
        .runtime_caches
        .breadcrumb_focus
        .keys()
        .next()
        .unwrap();
    for (extra, reorder) in [(false, false), (true, false), (true, true), (false, true)] {
        runner.engine.app_state.extra = extra;
        runner.engine.app_state.reorder = reorder;
        runner.engine.layout_dirty = true;
        publish(&mut runner);
        assert!(
            runner
                .engine
                .runtime_caches
                .breadcrumb_focus
                .contains_key(&owner)
        );
        action(&mut runner, item_id(owner, 1), A11yAction::Click);
    }
    assert_eq!(runner.engine.app_state.messages, [1, 1, 1, 1]);
}

#[test]
fn breadcrumb_local_clip_closes_invisible_menu_rejects_stale_actions_and_skips_tab() {
    let mut runner = configured_runner::<false>(80.0, 1.0, false, true);
    let overflow = overflow_id(42);
    action(&mut runner, overflow, A11yAction::Expand);
    assert!(runner.dropdown_is_open(overflow));
    runner.engine.app_state.height = Some(32.0);
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(!runner.dropdown_is_open(overflow));
    assert_eq!(runner.engine.focused_widget_id, Some(item_id(42, 1)));
    assert_eq!(
        runner.engine.runtime_caches.breadcrumb_focus[&42],
        [item_id(42, 1)]
    );
    action(&mut runner, overflow, A11yAction::Expand);
    action(
        &mut runner,
        crate::widget::resolve_dropdown_item_id(overflow, &[1]),
        A11yAction::Click,
    );
    assert!(!runner.dropdown_is_open(overflow));
    assert!(runner.engine.app_state.messages.is_empty());
    key(&mut runner, NamedKey::Tab);
    assert!(
        !runner.engine.runtime_caches.breadcrumb_focus[&42]
            .contains(&runner.engine.focused_widget_id.unwrap())
    );
    for (width, height) in [(0.0, 32.0), (80.0, 0.0)] {
        runner.engine.app_state.width = width;
        runner.engine.app_state.height = Some(height);
        runner.engine.layout_dirty = true;
        publish(&mut runner);
        assert!(runner.engine.runtime_caches.breadcrumb_focus[&42].is_empty());
        assert!(
            !runner
                .engine
                .runtime_caches
                .buttons
                .contains_key(&item_id(42, 1))
        );
        assert!(
            !runner
                .engine
                .runtime_caches
                .visible_dropdown_triggers
                .contains(&overflow)
        );
    }
}

#[test]
fn breadcrumb_resize_keeps_link_and_group_menu_focus_in_same_owner_between_other_controls() {
    for group in [false, true] {
        let mut runner = configured_runner::<false>(800.0, 1.0, false, true);
        action(
            &mut runner,
            item_id(42, if group { 2 } else { 3 }),
            A11yAction::Focus,
        );
        if group {
            key(&mut runner, NamedKey::Enter);
        }
        runner.engine.app_state.width = 240.0;
        runner.engine.layout_dirty = true;
        publish(&mut runner);
        assert_eq!(runner.engine.focused_widget_id, Some(overflow_id(42)));
        assert!(!runner.dropdown_is_open(item_id(42, 2)));
    }
}

#[test]
fn breadcrumb_expanding_overflow_keeps_focus_on_its_keyed_ancestor_instead_of_page_start() {
    let mut runner = configured_runner::<false>(240.0, 1.0, false, true);
    action(&mut runner, overflow_id(42), A11yAction::Expand);
    runner.engine.app_state.width = 800.0;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(runner.engine.focused_widget_id, Some(item_id(42, 2)));
    assert!(!runner.dropdown_is_open(overflow_id(42)));
}

#[test]
fn breadcrumb_links_accept_enter_but_space_remains_available_to_buttons_and_menu_triggers() {
    let mut runner = configured_runner::<false>(800.0, 1.0, false, true);
    action(&mut runner, item_id(42, 1), A11yAction::Focus);
    logical_key(&mut runner, Key::Character(" ".into()));
    assert!(runner.engine.app_state.messages.is_empty());
    key(&mut runner, NamedKey::Enter);
    assert_eq!(runner.engine.app_state.messages, [1]);
    let before = *runner
        .engine
        .runtime_caches
        .buttons
        .iter()
        .find(|(_, message)| **message == 98)
        .unwrap()
        .0;
    action(&mut runner, before, A11yAction::Focus);
    assert_eq!(runner.engine.focused_widget_id, Some(before));
    logical_key(&mut runner, Key::Character(" ".into()));
    assert_eq!(runner.engine.app_state.messages, [1, 98]);
    action(&mut runner, item_id(42, 2), A11yAction::Focus);
    logical_key(&mut runner, Key::Character(" ".into()));
    assert!(runner.dropdown_is_open(item_id(42, 2)));
}
