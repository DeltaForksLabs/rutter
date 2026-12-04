//! End-to-end publication, roving focus, menu navigation and stale-action rejection.
use super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::widgets::menubar::menu_id;
use crate::{
    DropdownMenuEntry as Entry, MenubarMenu, MenubarModel, MenubarOptions, MenubarRadioGroup,
    MenubarRadioItem, Widget,
};
use accesskit::{Action as A11yAction, ActionHandler, ActionRequest, NodeId, TreeId};
use taffy::prelude::{Dimension, Size, Style};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ButtonSource, Modifiers, PointerSource};
use winit::keyboard::ModifiersState;

mod overflow;
mod review;
mod virtual_items;

struct MenubarApp<const RTL: bool>;
struct Model {
    width: f32,
    height: Option<f32>,
    enabled: bool,
    removed: bool,
    disabled_key: Option<u64>,
    reorder: bool,
    epoch: u64,
    checked: bool,
    selected: u64,
    scroll: bool,
    overlay: u8,
    messages: Vec<u64>,
}

fn style(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Default::default()
    }
}
fn button<'a>(id: u64, label: &'a str) -> Widget<'a, u64> {
    Widget::Button {
        text: label,
        on_press: id,
        style: style(90.0, 32.0),
        color: None,
        variant: Default::default(),
    }
    .with_id(id)
}
impl<const RTL: bool> AppLogic for MenubarApp<RTL> {
    type State = Model;
    type Message = u64;
    fn new(_: &mut FontSystem) -> Model {
        Model {
            width: 800.0,
            height: None,
            enabled: true,
            removed: false,
            disabled_key: None,
            reorder: false,
            epoch: 0,
            checked: false,
            selected: 1,
            scroll: false,
            overlay: 0,
            messages: Vec::new(),
        }
    }
    fn view(state: &mut Model) -> Widget<'_, u64> {
        let mut choices = vec![Entry::checkbox("Grid", state.checked, 11).with_key(10)];
        choices.extend(
            MenubarRadioGroup::new(
                20,
                "Density",
                state.selected,
                vec![
                    MenubarRadioItem::new(1, "Normal", 21),
                    MenubarRadioItem::new(2, "Compact", 22),
                ],
            )
            .unwrap()
            .into_entries(),
        );
        let mut menus = vec![
            MenubarMenu::new(
                1,
                "File / ملف",
                vec![
                    Entry::item("Open", 100 + state.epoch),
                    Entry::submenu(
                        "Export",
                        vec![Entry::submenu(
                            "Image",
                            vec![Entry::item("PNG", 200 + state.epoch)],
                        )],
                    ),
                    Entry::disabled_item("Unavailable"),
                ],
            ),
            MenubarMenu::new(2, "Disabled", vec![Entry::item("No", 9)]).enabled(false),
            MenubarMenu::new(3, "View / عرض", choices),
            MenubarMenu::new(4, "Empty", vec![]),
            MenubarMenu::new(
                5,
                "A long localized advanced menu title",
                vec![Entry::item("Inspect", 300 + state.epoch)],
            ),
        ];
        if state.removed {
            menus.remove(0);
        }
        if state.reorder {
            menus.reverse();
        }
        if let Some(key) = state.disabled_key {
            menus = menus
                .into_iter()
                .map(|menu| {
                    let enabled = menu.is_enabled() && menu.key() != key;
                    menu.enabled(enabled)
                })
                .collect();
        }
        let document = Widget::Column {
            children: vec![
                button(90, "Before"),
                Widget::menubar(
                    MenubarModel::new(menus).unwrap(),
                    MenubarOptions::default().with_label("Editor"),
                    Style {
                        size: Size {
                            width: Dimension::length(state.width),
                            height: state.height.map_or(Dimension::auto(), Dimension::length),
                        },
                        flex_shrink: 0.0,
                        ..Default::default()
                    },
                )
                .with_id(42)
                .enabled(state.enabled),
                button(91, "After"),
            ],
            style: Style::default(),
        };
        let document = if state.scroll {
            Widget::scroll_view(
                Widget::Column {
                    children: vec![
                        Widget::Spacer {
                            style: style(320.0, 180.0),
                        },
                        document,
                    ],
                    style: Style {
                        flex_shrink: 0.0,
                        ..Default::default()
                    },
                },
                style(320.0, 100.0),
            )
            .with_id(9)
        } else {
            document
        };
        review::with_overlay(document, state.overlay)
    }
    fn update(state: &mut Model, message: u64, _: &mut arboard::Clipboard) {
        state.messages.push(message);
        match message {
            11 => state.checked = !state.checked,
            21 => state.selected = 1,
            22 => state.selected = 2,
            _ => {}
        }
    }
    fn locale() -> crate::i18n::Locale {
        crate::i18n::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }
}
fn runner<const RTL: bool>(width: f32, scale: f64) -> RutterRunner<MenubarApp<RTL>> {
    let mut engine = RutterEngine::<MenubarApp<RTL>>::new().unwrap();
    engine.app_state.width = width;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new((800.0 * scale) as u32, (220.0 * scale) as u32),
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
fn publish<A: AppLogic + 'static>(runner: &mut RutterRunner<A>) {
    runner.refresh_layout_before_keyboard_input().unwrap();
    assert!(runner.fatal_error.is_none());
}
fn key<A: AppLogic + 'static>(runner: &mut RutterRunner<A>, key: NamedKey) {
    runner.handle_key(&Key::Named(key), false);
    publish(runner);
}
fn action<A: AppLogic + 'static>(runner: &mut RutterRunner<A>, target: u64, action: A11yAction) {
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
fn button_id<const RTL: bool>(r: &RutterRunner<MenubarApp<RTL>>, message: u64) -> u64 {
    *r.engine
        .runtime_caches
        .buttons
        .iter()
        .find(|(_, value)| **value == message)
        .unwrap()
        .0
}
fn triggers<A: AppLogic + 'static>(
    runner: &mut RutterRunner<A>,
) -> Vec<crate::render::select_overlay::collector::DropdownTrigger> {
    let widget = A::view(&mut runner.engine.app_state);
    crate::render::select_overlay::collector::collect_dropdown_triggers_with_resources(
        &widget,
        &runner.engine.taffy,
        runner.engine.last_root_node,
        &runner.engine.widget_states,
        (800.0, 220.0),
        &crate::render::RichTextResources::new(Some(
            runner.engine.image_cache.rich_text_renderer(),
        )),
    )
}
fn move_pointer<const RTL: bool>(runner: &mut RutterRunner<MenubarApp<RTL>>, point: Point) {
    let scale = f64::from(runner.engine.scale_factor);
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::PointerMoved {
            device_id: None,
            primary: true,
            position: PhysicalPosition::new(f64::from(point.x) * scale, f64::from(point.y) * scale),
            source: PointerSource::Mouse,
        },
    );
    publish(runner);
}
fn click<const RTL: bool>(runner: &mut RutterRunner<MenubarApp<RTL>>, point: Point) {
    let scale = f64::from(runner.engine.scale_factor);
    for state in [ElementState::Pressed, ElementState::Released] {
        runner.window_event(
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
    publish(runner);
}

#[test]
fn menubar_roving_tab_entry_exit_and_shift_tab_skip_secondary_and_disabled_triggers() {
    let mut r = runner::<false>(320.0, 1.0);
    let before = button_id(&r, 90);
    let after = button_id(&r, 91);
    assert_eq!(
        r.engine.runtime_caches.focus_order,
        [before, menu_id(42, 1), after]
    );
    key(&mut r, NamedKey::Tab);
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 1)));
    key(&mut r, NamedKey::ArrowRight);
    assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 3)));
    key(&mut r, NamedKey::ArrowDown);
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(after));
    assert!(!r.dropdown_is_open(menu_id(42, 3)));
    r.engine.modifiers = Modifiers::from(ModifiersState::SHIFT);
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 3)));
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(before));
}

fn assert_direction<const RTL: bool>() {
    for scale in [1.0, 1.5, 2.0] {
        for width in [320.0, 800.0, 80.0] {
            let mut r = runner::<RTL>(width, scale);
            action(&mut r, menu_id(42, 1), A11yAction::Focus);
            key(
                &mut r,
                if RTL {
                    NamedKey::ArrowLeft
                } else {
                    NamedKey::ArrowRight
                },
            );
            assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 3)));
            key(&mut r, NamedKey::End);
            assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 5)));
            let rect = triggers(&mut r)
                .into_iter()
                .find(|trigger| trigger.id == menu_id(42, 5))
                .unwrap()
                .visible_anchor;
            assert!(rect.width() > 0.0 && rect.left >= 0.0 && rect.right <= 800.0);
            key(&mut r, NamedKey::Home);
            assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 1)));
            key(&mut r, NamedKey::ArrowUp);
            let item = crate::widget::resolve_dropdown_item_id(menu_id(42, 1), &[2]);
            assert_eq!(r.engine.focused_widget_id, Some(item));
        }
    }
}
#[test]
fn menubar_rtl_visual_arrows_home_end_and_horizontal_scroll_reveal_at_all_scales() {
    assert_direction::<false>();
    assert_direction::<true>();
}

#[test]
fn menubar_nested_arrows_take_precedence_escape_collapses_one_level_then_switches_root() {
    for rtl in [false, true] {
        if rtl {
            assert_nested::<true>();
        } else {
            assert_nested::<false>();
        }
    }
}
fn assert_nested<const RTL: bool>() {
    let mut r = runner::<RTL>(800.0, 1.0);
    let root = menu_id(42, 1);
    let forward = if RTL {
        NamedKey::ArrowLeft
    } else {
        NamedKey::ArrowRight
    };
    let backward = if RTL {
        NamedKey::ArrowRight
    } else {
        NamedKey::ArrowLeft
    };
    action(&mut r, root, A11yAction::Focus);
    key(&mut r, NamedKey::ArrowDown);
    key(&mut r, NamedKey::ArrowDown);
    key(&mut r, forward);
    assert_eq!(
        r.engine.focused_widget_id,
        Some(crate::widget::resolve_dropdown_item_id(root, &[1, 0]))
    );
    key(&mut r, forward);
    assert_eq!(
        r.engine.focused_widget_id,
        Some(crate::widget::resolve_dropdown_item_id(root, &[1, 0, 0]))
    );
    key(&mut r, NamedKey::Escape);
    assert_eq!(
        r.engine.focused_widget_id,
        Some(crate::widget::resolve_dropdown_item_id(root, &[1, 0]))
    );
    key(&mut r, backward);
    assert_eq!(
        r.engine.focused_widget_id,
        Some(crate::widget::resolve_dropdown_item_id(root, &[1]))
    );
    key(&mut r, NamedKey::Home);
    key(&mut r, forward);
    assert!(r.dropdown_is_open(menu_id(42, 3)));
    assert!(!r.dropdown_is_open(root));
    key(&mut r, NamedKey::Escape);
    assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 3)));
}

#[test]
fn menubar_pointer_toggle_sibling_hover_only_while_open_and_outside_consumes_click() {
    let mut r = runner::<false>(800.0, 1.0);
    let points: std::collections::HashMap<_, _> = triggers(&mut r)
        .into_iter()
        .map(|trigger| (trigger.id, trigger.visible_anchor.center()))
        .collect();
    let file = menu_id(42, 1);
    let view = menu_id(42, 3);
    move_pointer(&mut r, points[&view]);
    assert!(!r.any_dropdown_menu_open());
    click(&mut r, points[&file]);
    assert!(r.dropdown_is_open(file));
    move_pointer(&mut r, points[&view]);
    assert!(r.dropdown_is_open(view));
    assert!(!r.dropdown_is_open(file));
    click(&mut r, points[&view]);
    assert!(!r.any_dropdown_menu_open());
    click(&mut r, points[&file]);
    click(&mut r, points[&view]);
    assert!(r.dropdown_is_open(view));
    click(&mut r, Point::new(20.0, 80.0));
    assert!(!r.any_dropdown_menu_open());
    assert!(r.engine.app_state.messages.is_empty());
}

#[test]
fn menubar_controlled_values_latest_messages_reorder_removal_and_local_zero_clip() {
    let mut r = runner::<false>(320.0, 1.0);
    let file = menu_id(42, 1);
    action(&mut r, file, A11yAction::Expand);
    r.engine.app_state.epoch = 7;
    r.engine.app_state.reorder = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(r.dropdown_is_open(file));
    key(&mut r, NamedKey::Enter);
    assert_eq!(r.engine.app_state.messages, [107]);
    let view = menu_id(42, 3);
    action(&mut r, view, A11yAction::Expand);
    key(&mut r, NamedKey::Enter);
    assert!(r.engine.app_state.checked);
    action(&mut r, view, A11yAction::Expand);
    key(&mut r, NamedKey::End);
    key(&mut r, NamedKey::Enter);
    assert_eq!(r.engine.app_state.selected, 2);
    action(&mut r, file, A11yAction::Expand);
    r.engine.app_state.removed = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(!r.dropdown_is_open(file));
    assert!(
        r.engine.runtime_caches.menubars[&42]
            .triggers
            .iter()
            .any(|(id, _)| Some(*id) == r.engine.focused_widget_id)
    );
    action(
        &mut r,
        crate::widget::resolve_dropdown_item_id(file, &[0]),
        A11yAction::Click,
    );
    assert_eq!(r.engine.app_state.messages, [107, 11, 22]);
    r.engine.app_state.height = Some(0.0);
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(r.engine.runtime_caches.dropdown_menus.is_empty());
    assert_eq!(
        r.engine.runtime_caches.focus_order,
        [button_id(&r, 90), button_id(&r, 91)]
    );
    action(&mut r, view, A11yAction::Expand);
    assert!(!r.any_dropdown_menu_open());
}

#[test]
fn menubar_disabled_and_empty_menus_and_explicit_in_surface_policy() {
    let mut r = runner::<false>(800.0, 1.0);
    action(&mut r, menu_id(42, 2), A11yAction::Expand);
    assert!(!r.any_dropdown_menu_open());
    action(&mut r, menu_id(42, 4), A11yAction::Expand);
    assert!(r.dropdown_is_open(menu_id(42, 4)));
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(button_id(&r, 91)));
    action(&mut r, menu_id(42, 1), A11yAction::Expand);
    r.sync_native_menu(&MemoryEventLoop::default()).unwrap();
    assert!(r.native_menu.is_none());
    assert!(!r.native_menus_unavailable);
    assert!(r.dropdown_is_open(menu_id(42, 1)));
    r.engine.app_state.enabled = false;
    r.engine.layout_dirty = true;
    publish(&mut r);
    assert!(!r.any_dropdown_menu_open());
    assert!(r.engine.runtime_caches.menubar_triggers.is_empty());
}

#[test]
fn menubar_accessibility_exposes_horizontal_owner_menuitems_groups_states_and_full_labels() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update_with_native};
    let mut r = runner::<false>(320.0, 1.0);
    let trigger = menu_id(42, 3);
    action(&mut r, trigger, A11yAction::Expand);
    let view = MenubarApp::<false>::view(&mut r.engine.app_state);
    let update = build_accessibility_update_with_native(
        &r.engine.taffy,
        &view,
        r.engine.last_root_node,
        AccessibilityInputs {
            input_states: &r.engine.input_states,
            widget_states: &r.engine.widget_states,
            focused_widget_id: r.engine.focused_widget_id,
            viewport: (800.0, 220.0),
            direction: LayoutDirection::Ltr,
        },
        None,
        Some(r.engine.image_cache.rich_text_renderer()),
    );
    let node = |raw| &update.nodes.iter().find(|(id, _)| id.0 == raw).unwrap().1;
    assert_eq!(node(42).role(), accesskit::Role::MenuBar);
    assert_eq!(
        node(42).orientation(),
        Some(accesskit::Orientation::Horizontal)
    );
    assert_eq!(node(trigger).role(), accesskit::Role::MenuItem);
    assert_eq!(node(trigger).is_expanded(), Some(true));
    assert!(!node(trigger).controls().is_empty());
    assert!(node(menu_id(42, 2)).is_disabled());
    assert!(!node(menu_id(42, 2)).supports_action(A11yAction::Click));
    assert_eq!(
        node(menu_id(42, 5)).label(),
        Some("A long localized advanced menu title")
    );
    let group = node(crate::widgets::menubar::radio_group_id(trigger, &[], 20));
    assert_eq!(group.role(), accesskit::Role::Group);
    assert_eq!(group.label(), Some("Density"));
    assert_eq!(group.children().len(), 2);
    let selected = group
        .children()
        .iter()
        .filter(|id| node(id.0).toggled() == Some(accesskit::Toggled::True))
        .count();
    assert_eq!(selected, 1);
    assert_eq!(
        node(crate::widget::resolve_dropdown_item_id(trigger, &[0])).role(),
        accesskit::Role::MenuItemCheckBox
    );
    for child in group.children() {
        assert_eq!(node(child.0).role(), accesskit::Role::MenuItemRadio);
    }
    assert_eq!(update.focus.0, r.engine.focused_widget_id.unwrap());
}

#[test]
fn menubar_tab_reveals_scroll_ancestor_but_popup_focus_does_not_scroll_the_document() {
    let mut r = runner::<false>(320.0, 1.0);
    r.engine.app_state.scroll = true;
    r.engine.layout_dirty = true;
    publish(&mut r);
    key(&mut r, NamedKey::Tab);
    key(&mut r, NamedKey::Tab);
    assert_eq!(r.engine.focused_widget_id, Some(menu_id(42, 1)));
    let offset = r.engine.widget_states[&9].as_scroll().unwrap().offset_y;
    assert!(offset > 0.0);
    key(&mut r, NamedKey::ArrowDown);
    key(&mut r, NamedKey::ArrowDown);
    assert_eq!(
        r.engine.widget_states[&9].as_scroll().unwrap().offset_y,
        offset
    );
    assert!(r.dropdown_is_open(menu_id(42, 1)));
    key(&mut r, NamedKey::Tab);
    assert!(!r.any_dropdown_menu_open());
    assert_eq!(r.engine.focused_widget_id, Some(button_id(&r, 91)));
}
