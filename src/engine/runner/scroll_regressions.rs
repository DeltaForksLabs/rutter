//! Exercises real publication, keyboard, wheel/drag state and pointer routing.
use super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::widget::{InputState, Widget};
use taffy::prelude::{Dimension, FlexDirection, Size, Style};
use winit::dpi::PhysicalSize;
use winit::keyboard::{KeyCode, KeyLocation, ModifiersState, PhysicalKey};

#[path = "scroll_requests.rs"]
mod requests;

struct ScrollApp;

#[derive(Default)]
struct Model {
    demo: bool,
    outer_button: bool,
    collection: u8,
    nested: bool,
    popover: bool,
    dialog: bool,
    modal: bool,
    shortcut_tooltip: bool,
    open: bool,
    overlay_scroll: bool,
    collapsed: bool,
    messages: Vec<u64>,
}

fn fixed(height: f32) -> Style {
    Style {
        size: Size {
            width: Dimension::length(200.0),
            height: Dimension::length(height),
        },
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Column,
        ..Style::default()
    }
}

fn column<'a>(children: Vec<Widget<'a, u64>>) -> Widget<'a, u64> {
    Widget::Column {
        children,
        style: Style {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            ..Style::default()
        },
    }
}

fn spacer<'a>(height: f32) -> Widget<'a, u64> {
    Widget::Spacer {
        style: fixed(height),
    }
}

fn button<'a>(id: u64) -> Widget<'a, u64> {
    Widget::Button {
        text: "Action",
        on_press: id,
        style: fixed(30.0),
        color: None,
        variant: Default::default(),
    }
    .with_id(id)
}

fn input<'a>() -> Widget<'a, u64> {
    Widget::text_input(
        |_| 20,
        None,
        fixed(30.0),
        "Label",
        "",
        InputState::Idle,
        Some("Error".into()),
        false,
    )
    .with_id(2)
}

impl AppLogic for ScrollApp {
    type State = Model;
    type Message = u64;
    fn new(_: &mut FontSystem) -> Model {
        Model::default()
    }
    fn view(model: &mut Model) -> Widget<'_, u64> {
        if model.demo {
            return Widget::scroll_view(
                Widget::Column {
                    style: Style {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 0.0,
                        size: Size {
                            width: Dimension::percent(1.0),
                            height: Dimension::auto(),
                        },
                        gap: Size::length(4.0_f32),
                        ..Style::default()
                    },
                    children: (0..60)
                        .map(|index| {
                            Widget::Button {
                                text: "Item da lista",
                                on_press: index,
                                style: Style {
                                    flex_shrink: 0.0,
                                    size: Size {
                                        width: Dimension::percent(1.0),
                                        height: Dimension::length(40.0),
                                    },
                                    ..Style::default()
                                },
                                color: None,
                                variant: Default::default(),
                            }
                            .with_id(100 + index)
                        })
                        .collect(),
                },
                Style {
                    size: Size {
                        width: Dimension::percent(1.0),
                        height: Dimension::length(300.0),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                },
            )
            .with_id(70);
        }
        let content = if model.popover {
            let popup = if model.overlay_scroll {
                Widget::scroll_view(column(vec![button(4), spacer(200.0), input()]), fixed(90.0))
                    .with_id(12)
            } else {
                button(4)
            };
            let popover = Widget::popover(
                model.open,
                button(1),
                popup,
                Some(99),
                fixed(30.0),
                fixed(if model.overlay_scroll { 100.0 } else { 40.0 }),
            )
            .with_id(5);
            let popover = if model.collapsed {
                Widget::Accordion {
                    id: 6,
                    title: "Hidden",
                    expanded: false,
                    on_toggle: 88,
                    child: Box::new(popover),
                    style: fixed(30.0),
                }
            } else {
                popover
            };
            column(vec![spacer(180.0), popover, spacer(300.0), button(3)])
        } else {
            let first = if model.shortcut_tooltip {
                Widget::tooltip_with_kbd(button(1), "Show help", crate::Kbd::Key("F1"), fixed(30.0))
            } else {
                button(1)
            };
            column(vec![
                first,
                spacer(180.0),
                input(),
                spacer(180.0),
                button(3),
            ])
        };
        let content = if model.collection > 0 {
            let style = Style {
                size: Size {
                    width: Dimension::length(160.0),
                    height: Dimension::length(80.0),
                },
                ..fixed(80.0)
            };
            let items = &|index| Some(format!("Item {index}"));
            let collection = if model.collection == 1 {
                Widget::VirtualList {
                    id: 13,
                    item_height: 40.0,
                    item_count: 60,
                    items,
                    on_select: |index| index as u64,
                    style,
                }
            } else {
                Widget::VirtualGrid {
                    id: 13,
                    columns: 2,
                    item_height: 40.0,
                    item_count: 60,
                    items,
                    on_select: |index| index as u64,
                    style,
                }
            };
            column(vec![spacer(80.0), collection, spacer(400.0)])
        } else {
            content
        };
        let content = if model.nested {
            column(vec![
                if model.outer_button {
                    button(8)
                } else {
                    spacer(160.0)
                },
                Widget::scroll_view(
                    content,
                    Style {
                        size: Size {
                            width: Dimension::length(180.0),
                            height: Dimension::length(100.0),
                        },
                        ..fixed(100.0)
                    },
                )
                .with_id(11),
                spacer(200.0),
            ])
        } else {
            content
        };
        let page = Widget::scroll_view(content, fixed(120.0)).with_id(10);
        if !model.dialog && !model.modal {
            return page;
        }
        let overlay = if model.modal {
            Widget::modal(
                model.open,
                column(vec![button(98), spacer(150.0), input().with_id(96)]),
                Some(99),
                Style::default(),
            )
        } else {
            Widget::dialog(
                "Salvar alterações",
                "Revise os itens selecionados antes de confirmar. \
                 Confira a lista de documentos e as alterações mais recentes. \
                 Se precisar verificar alguma informação, volte à página anterior.",
                "Salvar",
                "Voltar",
                model.open,
                100,
                99,
                Some(99),
                Style::default(),
                Widget::Spacer {
                    style: Style::default(),
                },
            )
        };
        Widget::Column {
            children: vec![page, overlay.with_id(13)],
            style: Style {
                size: Size::percent(1.0),
                ..Style::default()
            },
        }
    }
    fn update(model: &mut Model, message: u64, _: &mut arboard::Clipboard) {
        model.messages.push(message);
        if message == 99 {
            model.open = false;
        }
    }
}

fn runner(model: Model) -> RutterRunner<ScrollApp> {
    let mut engine = RutterEngine::<ScrollApp>::new().expect("isolated clipboard service");
    engine.app_state = model;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new(240, 120),
        scale: 1.0,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    let mut runner = RutterRunner::with_engine(engine);
    runner.active_window_id = Some(WindowId::from_raw(1));
    publish(&mut runner);
    runner
}

fn publish(runner: &mut RutterRunner<ScrollApp>) {
    runner.refresh_layout_before_keyboard_input().unwrap();
    assert!(runner.fatal_error.is_none());
}

fn key(runner: &mut RutterRunner<ScrollApp>, key: NamedKey, shift: bool) {
    runner.engine.modifiers = if shift {
        ModifiersState::SHIFT
    } else {
        ModifiersState::empty()
    }
    .into();
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::KeyboardInput {
            device_id: None,
            is_synthetic: false,
            event: KeyEvent {
                physical_key: PhysicalKey::Code(KeyCode::Tab),
                logical_key: Key::Named(key),
                text: None,
                location: KeyLocation::Standard,
                state: ElementState::Pressed,
                repeat: false,
                text_with_all_modifiers: None,
                key_without_modifiers: Key::Named(key),
            },
        },
    );
    publish(runner);
}

fn offset(runner: &RutterRunner<ScrollApp>, id: u64) -> f32 {
    runner.engine.widget_states[&id]
        .as_scroll()
        .unwrap()
        .offset_y
}

fn button_focus(runner: &RutterRunner<ScrollApp>, message: u64) -> u64 {
    *runner
        .engine
        .runtime_caches
        .buttons
        .iter()
        .find(|(_, value)| **value == message)
        .unwrap()
        .0
}

fn scroll(runner: &mut RutterRunner<ScrollApp>, id: u64, delta: f32) {
    runner.engine.active_scroll_id = Some(id);
    assert!(runner.scroll_active_target(0.0, delta));
    publish(runner);
}

fn anchor(runner: &RutterRunner<ScrollApp>) -> super::super::PopoverState {
    runner.engine.widget_states[&5]
        .as_popover()
        .unwrap()
        .clone()
}

fn click(runner: &mut RutterRunner<ScrollApp>, x: f64, y: f64) {
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::PointerButton {
            device_id: None,
            state: ElementState::Pressed,
            position: PhysicalPosition::new(x, y),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
    assert!(runner.fatal_error.is_none());
}

#[test]
fn shortcut_tooltip_outside_click_dismisses_the_hint_without_blurring_the_button() {
    use crate::engine::test_surface::RasterPopup;

    let mut runner = runner(Model {
        shortcut_tooltip: true,
        ..Model::default()
    });
    runner.engine.graphics_backend = Some(Box::new(RasterPopup {
        window: runner.engine.window.as_ref().unwrap().clone(),
        surface: skia_safe::surfaces::raster_n32_premul((240, 120)).unwrap(),
        frames: Rc::default(),
        drops: Rc::default(),
        configure_on_frame: None,
    }));
    let popup_pixel = |runner: &mut RutterRunner<ScrollApp>, cursor| {
        runner.engine.redraw(cursor).unwrap();
        runner
            .engine
            .graphics_backend
            .as_mut()
            .unwrap()
            .begin_frame()
            .unwrap()
            .peek_pixels()
            .unwrap()
            .get_color((10, 40))
    };
    let away = Point::new(40.0, 70.0);
    let background = popup_pixel(&mut runner, away);
    let help = button_focus(&runner, 1);
    click(&mut runner, 40.0, 15.0);
    assert_eq!(runner.engine.app_state.messages, vec![1]);
    assert_eq!(runner.engine.focused_widget_id, Some(help));
    assert_ne!(popup_pixel(&mut runner, Point::new(40.0, 15.0)), background);
    assert_eq!(popup_pixel(&mut runner, away), background);

    key(&mut runner, NamedKey::Tab, false);
    key(&mut runner, NamedKey::Tab, true);
    assert_eq!(runner.engine.focused_widget_id, Some(help));
    assert_ne!(popup_pixel(&mut runner, away), background);

    click(&mut runner, 40.0, 70.0); // blank content inside the ScrollView
    assert_eq!(runner.engine.active_scroll_id, Some(10));
    assert_eq!(runner.engine.focused_widget_id, Some(help));
    assert_eq!(popup_pixel(&mut runner, away), background);
    key(&mut runner, NamedKey::Enter, false);
    assert_eq!(runner.engine.app_state.messages, vec![1, 1]);
}

#[test]
fn task61_short_page_tab_and_shift_tab_reveal_and_activate_controls() {
    let mut runner = runner(Model::default());
    key(&mut runner, NamedKey::Tab, false);
    assert_eq!(
        runner.engine.focused_widget_id,
        Some(button_focus(&runner, 1))
    );
    assert_eq!(offset(&runner, 10), 0.0);
    key(&mut runner, NamedKey::Tab, false);
    assert_eq!(runner.engine.focused_widget_id, Some(2));
    assert!(offset(&runner, 10) > 0.0);
    let body = runner.focused_input_rect.unwrap();
    assert!(body.top >= 20.0 && body.bottom <= 100.0);
    let widget = ScrollApp::view(&mut runner.engine.app_state);
    assert!(
        matches!(hit_test(&widget, &runner.engine.taffy, runner.engine.last_root_node,
        Point::new(body.left + 18.0, body.top + 9.0), Point::new(0.0, 0.0), &runner.engine.widget_states),
        Some(HitResult::InputFocus { id: 2, local_x, local_y, width, height })
        if local_x == 18.0 && local_y == 9.0 && width == body.width() && height == body.height())
    );
    drop(widget);
    key(&mut runner, NamedKey::Tab, false);
    assert_eq!(
        runner.engine.focused_widget_id,
        Some(button_focus(&runner, 3))
    );
    let bottom_offset = offset(&runner, 10);
    key(&mut runner, NamedKey::Enter, false);
    assert_eq!(runner.engine.app_state.messages, vec![3]);
    key(&mut runner, NamedKey::Tab, true);
    assert_eq!(runner.engine.focused_widget_id, Some(2));
    assert!(offset(&runner, 10) < bottom_offset);
    key(&mut runner, NamedKey::Tab, true);
    assert_eq!(
        runner.engine.focused_widget_id,
        Some(button_focus(&runner, 1))
    );
    assert_eq!(offset(&runner, 10), 0.0);
}

#[test]
fn task61_nested_scroll_focus_reveals_inside_out_and_reverse_wraps() {
    let mut runner = runner(Model {
        nested: true,
        ..Model::default()
    });
    key(&mut runner, NamedKey::Tab, true);
    assert_eq!(
        runner.engine.focused_widget_id,
        Some(button_focus(&runner, 3))
    );
    assert!(offset(&runner, 10) > 0.0 && offset(&runner, 11) > 0.0);
    key(&mut runner, NamedKey::Tab, true);
    assert_eq!(runner.engine.focused_widget_id, Some(2));
    let rect = runner.focused_input_rect.unwrap();
    assert!(rect.top >= 0.0 && rect.bottom <= 120.0);
    key(&mut runner, NamedKey::Tab, true);
    assert_eq!(offset(&runner, 11), 0.0);
    assert!(offset(&runner, 10) > 0.0);
}

#[test]
fn task61_popover_open_after_scroll_and_while_open_tracks_live_anchor() {
    let mut runner = runner(Model {
        popover: true,
        ..Model::default()
    });
    scroll(&mut runner, 10, 160.0);
    assert_eq!(anchor(&runner).anchor_y, 20.0);
    runner.engine.app_state.open = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(anchor(&runner).is_open);
    assert_eq!(anchor(&runner).anchor_y, 20.0);
    scroll(&mut runner, 10, 10.0);
    assert_eq!(anchor(&runner).anchor_y, 10.0);
    assert!(anchor(&runner).is_open);
    // Pointer routing uses the same anchor as painting, with no parent redraw.
    click(&mut runner, 40.0, 65.0);
    assert_eq!(runner.engine.app_state.messages, vec![4]);
}

#[test]
fn task61_hidden_popover_suppresses_paint_and_absorbs_underlying_click() {
    let mut runner = runner(Model {
        popover: true,
        open: true,
        ..Model::default()
    });
    assert!(!anchor(&runner).is_open);
    assert!(runner.engine.any_popover_open());
    // Scrolling it into view restores presentation without another publication.
    scroll(&mut runner, 10, 180.0);
    assert!(anchor(&runner).is_open);
    let revision = runner.engine.layout_revision;
    scroll(&mut runner, 10, 1000.0);
    assert_eq!(runner.engine.layout_revision, revision);
    assert!(!anchor(&runner).is_open);
    assert!(runner.engine.any_popover_open());
    // The bottom button is visible under the logically open, clipped popup.
    click(&mut runner, 40.0, 105.0);
    assert_eq!(runner.engine.app_state.messages, vec![99]);
    publish(&mut runner);
    assert!(!runner.engine.any_popover_open());
}

#[test]
fn task61_nested_clips_and_drag_offsets_reconcile_popovers_without_layout() {
    let mut runner = runner(Model {
        nested: true,
        popover: true,
        open: true,
        ..Model::default()
    });
    scroll(&mut runner, 11, 180.0);
    assert!(!anchor(&runner).is_open); // Inner trigger is still outside outer viewport.
    scroll(&mut runner, 10, 150.0);
    assert!(anchor(&runner).is_open);
    assert_eq!(anchor(&runner).anchor_y, 10.0);
    let revision = runner.engine.layout_revision;
    apply_scrollbar_drag_offset(
        runner.engine.widget_states.get_mut(&10).unwrap(),
        140.0,
        ScrollbarAxis::Vertical,
    );
    publish(&mut runner);
    assert_eq!(runner.engine.layout_revision, revision);
    assert_eq!(anchor(&runner).anchor_y, 20.0);
    scroll(&mut runner, 11, -100.0);
    assert!(!anchor(&runner).is_open); // Clipped by inner even though it overlaps the window.
    key(&mut runner, NamedKey::Escape, false);
    assert_eq!(runner.engine.app_state.messages, vec![99]);
}

#[test]
fn task61_overlay_focus_reveals_only_overlay_scroll_ancestors() {
    let mut runner = runner(Model {
        popover: true,
        open: true,
        overlay_scroll: true,
        ..Model::default()
    });
    scroll(&mut runner, 10, 180.0);
    key(&mut runner, NamedKey::Tab, false); // Anchor.
    key(&mut runner, NamedKey::Tab, false); // Popup button.
    let body_offset = offset(&runner, 10);
    key(&mut runner, NamedKey::Tab, false); // Popup input below its viewport.
    assert_eq!(runner.engine.focused_widget_id, Some(2));
    assert!(offset(&runner, 12) > 0.0);
    assert_eq!(offset(&runner, 10), body_offset);
    let body = runner.focused_input_rect.unwrap();
    assert!(body.top >= 0.0 && body.bottom <= 120.0);
    let widget = ScrollApp::view(&mut runner.engine.app_state);
    assert!(
        matches!(hit_test_popover_overlay(&widget, &runner.engine.taffy, runner.engine.last_root_node,
        Point::new(body.left + 18.0, body.top + 9.0), (240.0, 120.0), &runner.engine.widget_states),
        Some(PopoverOverlayHit::Content(HitResult::InputFocus { id: 2, local_x, local_y, .. }))
        if local_x == 18.0 && local_y == 9.0)
    );
    drop(widget);
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::Ime(Ime::Commit("x".into())),
    );
    assert_eq!(runner.engine.input_states[&2].text(), "x");
    assert_eq!(runner.engine.app_state.messages, vec![20]);
    assert_eq!(offset(&runner, 10), body_offset);
}

#[test]
fn overlay_card_dialog_wheel_and_keyboard_scroll_only_the_dialog_body() {
    use crate::layout::overlay_card::DialogCard;

    let mut runner = runner(Model {
        dialog: true,
        ..Model::default()
    });
    scroll(&mut runner, 10, 160.0);
    let page_offset = offset(&runner, 10);
    runner.engine.app_state.open = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    let node = runner
        .engine
        .taffy
        .child_at_index(runner.engine.last_root_node, 1)
        .unwrap();
    let card = DialogCard::get(&runner.engine.taffy, node, Point::default()).unwrap();
    let center = card.body.rect.center();
    runner.update_cursor_position(PhysicalPosition::new(
        f64::from(center.x),
        f64::from(center.y),
    ));
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::LineDelta(0.0, -1.0),
            phase: winit::event::TouchPhase::Moved,
        },
    );
    assert!(offset(&runner, 13) > 0.0);
    assert_eq!(offset(&runner, 10), page_offset);
    assert!(
        runner
            .engine
            .runtime_caches
            .viewport_geometry
            .card_thumb_extents[&13]
            < card.body.rect.height()
    );
    key(&mut runner, NamedKey::Home, false);
    assert_eq!(offset(&runner, 13), 0.0);
    key(&mut runner, NamedKey::End, false);
    assert_eq!(
        offset(&runner, 13),
        runner.engine.widget_states[&13]
            .as_scroll()
            .unwrap()
            .max_offset()
    );
    assert_eq!(offset(&runner, 10), page_offset);
    click(
        &mut runner,
        f64::from(card.cancel.center_x()),
        f64::from(card.cancel.center_y()),
    );
    assert_eq!(runner.engine.app_state.messages, vec![99]);
}

#[test]
fn overlay_card_modal_tab_reveals_validated_input_without_scrolling_the_page() {
    use crate::layout::overlay_card::{modal_scroll_id, modal_viewport};

    let mut runner = runner(Model {
        modal: true,
        ..Model::default()
    });
    scroll(&mut runner, 10, 160.0);
    let page_offset = offset(&runner, 10);
    runner.engine.app_state.open = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(
        runner.engine.focused_widget_id,
        Some(button_focus(&runner, 98))
    );
    key(&mut runner, NamedKey::Tab, false);
    assert_eq!(runner.engine.focused_widget_id, Some(96));
    assert!(offset(&runner, modal_scroll_id(13)) > 0.0);
    assert_eq!(offset(&runner, 10), page_offset);
    let node = runner
        .engine
        .taffy
        .child_at_index(runner.engine.last_root_node, 1)
        .unwrap();
    let panel = modal_viewport(&runner.engine.taffy, node, Point::default()).unwrap();
    let field = runner.focused_input_rect.unwrap();
    assert!(field.top >= panel.rect.top && field.bottom <= panel.rect.bottom);
    click(
        &mut runner,
        f64::from(field.center_x()),
        f64::from(field.center_y()),
    );
    assert_eq!(runner.engine.focused_widget_id, Some(96));
}

#[test]
fn task61_collapsed_trigger_cannot_publish_popup_or_keyboard_content() {
    let mut runner = runner(Model {
        popover: true,
        open: true,
        collapsed: true,
        ..Model::default()
    });
    scroll(&mut runner, 10, 180.0);
    assert!(!anchor(&runner).is_open);
    key(&mut runner, NamedKey::Tab, false);
    assert_eq!(runner.engine.focused_widget_id, Some(6));
    key(&mut runner, NamedKey::Enter, false);
    assert_eq!(runner.engine.app_state.messages, vec![88]);
}

#[test]
fn task61_wheel_and_page_keys_reconcile_before_the_next_pointer_event() {
    let mut runner = runner(Model {
        popover: true,
        ..Model::default()
    });
    runner.update_cursor_position(PhysicalPosition::new(40.0, 8.0));
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::LineDelta(0.0, -4.0),
            phase: winit::event::TouchPhase::Moved,
        },
    );
    assert_eq!(offset(&runner, 10), 160.0);
    runner.engine.app_state.open = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(anchor(&runner).anchor_y, 20.0);
    let revision = runner.engine.layout_revision;
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -10.0)),
            phase: winit::event::TouchPhase::Moved,
        },
    );
    // No redraw/publication between the wheel and popup press.
    click(&mut runner, 40.0, 65.0);
    assert_eq!(runner.engine.layout_revision, revision);
    assert_eq!(runner.engine.app_state.messages, vec![4]);

    runner.engine.app_state.open = false;
    runner.engine.layout_dirty = true;
    runner.focus_widget(None);
    publish(&mut runner);
    runner.engine.active_scroll_id = Some(10);
    key(&mut runner, NamedKey::PageUp, false);
    assert_eq!(anchor(&runner).anchor_y, 180.0 - offset(&runner, 10));
}

#[test]
fn task61_smooth_scroll_updates_anchor_and_keyboard_reveal_cancels_animation() {
    let mut runner = runner(Model {
        popover: true,
        open: true,
        ..Model::default()
    });
    let now = Instant::now();
    runner.engine.start_smooth_scroll(10, 180.0, now);
    assert!(
        runner
            .engine
            .tick_smooth_scrolls(now + Duration::from_millis(125))
    );
    publish(&mut runner);
    assert_eq!(anchor(&runner).anchor_y, 90.0);
    assert!(anchor(&runner).is_open);
    key(&mut runner, NamedKey::Tab, true); // Last control is below the trigger.
    assert_eq!(
        runner.engine.focused_widget_id,
        Some(button_focus(&runner, 3))
    );
    assert!(!runner.engine.has_pending_smooth_scroll());
    assert!(!anchor(&runner).is_open);
}

#[test]
fn task63_demo_intrinsic_extent_wheel_and_visible_button_identity() {
    let mut runner = runner(Model {
        demo: true,
        ..Model::default()
    });
    let state = runner.engine.widget_states[&70].as_scroll().unwrap();
    assert_eq!(state.content_height, 2636.0);
    assert_eq!(state.viewport_h, 300.0);
    runner.update_cursor_position(PhysicalPosition::new(40.0, 10.0));
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::LineDelta(0.0, -1.1),
            phase: winit::event::TouchPhase::Moved,
        },
    );
    assert_eq!(offset(&runner, 70), 44.0);
    click(&mut runner, 40.0, 10.0);
    assert_eq!(runner.engine.app_state.messages, vec![1]);
    publish(&mut runner);
    scroll(&mut runner, 70, 10000.0);
    assert_eq!(offset(&runner, 70), 2336.0);
}

#[test]
fn task63_clicked_button_navigation_uses_focused_scroll_ancestor() {
    let mut runner = runner(Model::default());
    click(&mut runner, 40.0, 10.0);
    assert!(runner.engine.focused_widget_id.is_some());
    runner.engine.active_scroll_id = None;
    key(&mut runner, NamedKey::ArrowDown, false);
    assert_eq!(offset(&runner, 10), 40.0);
    key(&mut runner, NamedKey::PageDown, false);
    assert_eq!(offset(&runner, 10), 148.0);
    key(&mut runner, NamedKey::End, false);
    let state = runner.engine.widget_states[&10].as_scroll().unwrap();
    assert_eq!(state.offset_y, state.content_height - state.viewport_h);
    key(&mut runner, NamedKey::Home, false);
    assert_eq!(offset(&runner, 10), 0.0);
}

#[test]
fn task63_nested_track_jump_uses_live_parent_offset() {
    let mut runner = runner(Model {
        nested: true,
        ..Model::default()
    });
    scroll(&mut runner, 10, 150.0);
    // Inner viewport is painted at y=10, not its document y=160.
    click(&mut runner, 170.0, 85.0);
    assert_eq!(
        runner.engine.scroll_drag.as_ref().map(|drag| drag.id),
        Some(11)
    );
    let state = runner.engine.widget_states[&11].as_scroll().unwrap();
    let thumb = (state.viewport_h * state.thumb_ratio()).max(20.0);
    let expected = (75.0 - thumb * 0.5) / (state.viewport_h - thumb)
        * (state.content_height - state.viewport_h);
    assert!((state.offset_y - expected).abs() < 0.001);
    assert_eq!(offset(&runner, 10), 150.0);
}

#[test]
fn task63_pixel_wheel_uses_logical_units_at_all_scales() {
    for scale in [1.0, 1.5, 2.0] {
        let mut runner = runner(Model::default());
        runner.engine.update_scale(scale);
        publish(&mut runner);
        runner.update_cursor_position(PhysicalPosition::new(40.0 * scale, 8.0 * scale));
        runner.window_event(
            &MemoryEventLoop::default(),
            WindowId::from_raw(1),
            WindowEvent::MouseWheel {
                device_id: None,
                delta: MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -40.0 * scale)),
                phase: winit::event::TouchPhase::Moved,
            },
        );
        assert_eq!(offset(&runner, 10), 40.0, "scale {scale}");
    }
}
