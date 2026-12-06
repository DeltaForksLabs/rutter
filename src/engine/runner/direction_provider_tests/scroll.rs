//! Disabling a wrapped subtree must retire interactions without discarding its state.
use super::*;
use taffy::prelude::FlexDirection;
use winit::event::TouchPhase;

const VIEWPORT: (u32, u32) = (320, 120);
const SCROLL_ID: u64 = 10;
const POPOVER_ID: u64 = 11;
const DOCUMENT_WIDTH: f32 = 200.0;
const BUTTON_HEIGHT: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Message {
    Anchor,
    Popup,
    Document,
    Dismiss,
}

#[derive(Default)]
struct Model {
    open: bool,
    disable_popover: bool,
    disable_scroll: bool,
    messages: Vec<Message>,
}

struct ScrollApp;

fn button(label: &str, message: Message) -> Widget<'_, Message> {
    Widget::Button {
        text: label,
        on_press: message,
        style: fixed(DOCUMENT_WIDTH, BUTTON_HEIGHT),
        color: None,
        variant: Default::default(),
    }
}

fn spacer<'a>(height: f32) -> Widget<'a, Message> {
    Widget::Spacer {
        style: fixed(DOCUMENT_WIDTH, height),
    }
}

impl AppLogic for ScrollApp {
    type State = Model;
    type Message = Message;

    fn new(_: &mut FontSystem) -> Model {
        Model::default()
    }

    fn view(model: &mut Model) -> Widget<'_, Message> {
        let popover = Widget::popover(
            model.open,
            button("Anchor", Message::Anchor),
            button("Popup", Message::Popup),
            Some(Message::Dismiss),
            fixed(DOCUMENT_WIDTH, BUTTON_HEIGHT),
            fixed(DOCUMENT_WIDTH, BUTTON_HEIGHT),
        )
        .with_id(POPOVER_ID)
        .with_direction(LayoutDirection::Ltr)
        .enabled(!model.disable_popover)
        .with_direction(LayoutDirection::Rtl);
        Widget::scroll_view(
            column(vec![
                popover,
                spacer(VIEWPORT.1 as f32 - BUTTON_HEIGHT),
                button("Document", Message::Document),
                spacer(320.0),
            ]),
            Style {
                flex_direction: FlexDirection::Column,
                ..fixed(DOCUMENT_WIDTH, VIEWPORT.1 as f32)
            },
        )
        .with_id(SCROLL_ID)
        .with_direction(LayoutDirection::Ltr)
        .enabled(!model.disable_scroll)
        .with_direction(LayoutDirection::Rtl)
    }

    fn update(model: &mut Model, message: Message, _: &mut arboard::Clipboard) {
        model.messages.push(message);
        if message == Message::Dismiss {
            model.open = false;
        }
    }
}

fn wheel(runner: &mut RutterRunner<ScrollApp>, lines: f32) {
    runner.update_cursor_position(PhysicalPosition::new(40.0, 80.0));
    event(
        runner,
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::LineDelta(0.0, lines),
            phase: TouchPhase::Moved,
        },
    );
}

fn pointer_button(runner: &mut RutterRunner<ScrollApp>, x: f64, y: f64, state: ElementState) {
    event(
        runner,
        WindowEvent::PointerButton {
            device_id: None,
            state,
            position: PhysicalPosition::new(x, y),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
}

fn move_pointer(runner: &mut RutterRunner<ScrollApp>, x: f64, y: f64) {
    event(
        runner,
        WindowEvent::PointerMoved {
            device_id: None,
            position: PhysicalPosition::new(x, y),
            primary: true,
            source: PointerSource::Mouse,
        },
    );
}

fn offset(runner: &RutterRunner<ScrollApp>) -> f32 {
    runner.engine.widget_states[&SCROLL_ID]
        .as_scroll()
        .unwrap()
        .offset_y
}

#[test]
fn disabling_a_clipped_open_popover_releases_the_underlying_pointer_target() {
    let mut runner = memory_runner::<ScrollApp>(
        Model {
            open: true,
            ..Model::default()
        },
        VIEWPORT,
        1.0,
    );
    let shown = |runner: &RutterRunner<ScrollApp>| {
        runner.engine.widget_states[&POPOVER_ID]
            .as_popover()
            .unwrap()
            .is_open
    };
    assert!(shown(&runner));
    let visible = accessibility_tree(&mut runner, VIEWPORT);
    let popup_id = named_node(&visible, "Popup").0;
    wheel(&mut runner, -3.0);
    publish(&mut runner);
    assert_eq!(offset(&runner), VIEWPORT.1 as f32);
    assert!(!shown(&runner));
    assert!(
        runner.engine.any_popover_open(),
        "clipping should not dismiss the Popover"
    );

    runner.engine.app_state.disable_popover = true;
    runner.engine.layout_dirty = true;
    // The first event after the rebuild must reach the document, not dismiss a stale modal.
    pointer_button(&mut runner, 40.0, 10.0, ElementState::Pressed);
    pointer_button(&mut runner, 40.0, 10.0, ElementState::Released);
    publish(&mut runner);
    assert_eq!(runner.engine.app_state.messages, [Message::Document]);
    assert!(
        runner.engine.app_state.open,
        "the controlled open request is unchanged"
    );
    assert!(!runner.engine.any_popover_open());
    assert!(!shown(&runner));
    let disabled = accessibility_tree(&mut runner, VIEWPORT);
    assert!(disabled.nodes.iter().all(|(id, _)| *id != popup_id));
    assert!(named_node(&disabled, "Anchor").1.is_disabled());
}

#[test]
fn disabling_a_live_scroll_view_clears_keyboard_target_and_cancels_smooth_motion() {
    let mut runner = memory_runner::<ScrollApp>(Model::default(), VIEWPORT, 1.0);
    wheel(&mut runner, -1.0);
    assert_eq!(offset(&runner), 40.0);
    assert_eq!(runner.engine.active_scroll_id, Some(SCROLL_ID));
    assert!(runner.engine.focused_widget_id.is_none());
    let now = Instant::now();
    runner.engine.start_smooth_scroll(SCROLL_ID, 240.0, now);
    assert!(
        runner
            .engine
            .tick_smooth_scrolls(now + Duration::from_millis(125))
    );
    let frozen = offset(&runner);
    assert!(frozen > 40.0 && frozen < 240.0);
    assert!(runner.engine.has_pending_smooth_scroll());

    runner.engine.app_state.disable_scroll = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(runner.engine.active_scroll_id, None);
    assert!(!runner.engine.has_pending_smooth_scroll());
    let later = now + Duration::from_millis(300);
    assert!(!runner.engine.tick_smooth_scrolls(later));
    runner.engine.start_smooth_scroll(SCROLL_ID, 300.0, later);
    assert!(
        !runner
            .engine
            .tick_smooth_scrolls(later + Duration::from_millis(125))
    );
    key(&mut runner, NamedKey::PageDown, KeyCode::PageDown);
    wheel(&mut runner, -1.0);
    assert_eq!(offset(&runner), frozen);

    runner.engine.app_state.disable_scroll = false;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(offset(&runner), frozen);
    wheel(&mut runner, -1.0);
    assert_eq!(offset(&runner), frozen + 40.0);
}

#[test]
fn disabling_a_scroll_view_mid_drag_ignores_the_next_move_before_redraw() {
    let mut runner = memory_runner::<ScrollApp>(Model::default(), VIEWPORT, 1.0);
    let track_x = f64::from(DOCUMENT_WIDTH - 2.0 - crate::layout::SCROLLBAR_W / 2.0);
    pointer_button(&mut runner, track_x, 10.0, ElementState::Pressed);
    assert_eq!(
        runner.engine.scroll_drag.as_ref().map(|drag| drag.id),
        Some(SCROLL_ID)
    );
    move_pointer(&mut runner, track_x, 20.0);
    let frozen = offset(&runner);
    assert!(frozen > 0.0);

    runner.engine.app_state.disable_scroll = true;
    runner.engine.layout_dirty = true;
    move_pointer(&mut runner, track_x, 60.0);
    assert_eq!(offset(&runner), frozen);
    assert!(runner.engine.scroll_drag.is_none());

    runner.engine.app_state.disable_scroll = false;
    runner.engine.layout_dirty = true;
    move_pointer(&mut runner, track_x, 70.0);
    assert_eq!(
        offset(&runner),
        frozen,
        "re-enabling cannot resume the old capture"
    );
    pointer_button(&mut runner, track_x, 70.0, ElementState::Released);
    pointer_button(&mut runner, track_x, 70.0, ElementState::Pressed);
    assert_eq!(
        runner.engine.scroll_drag.as_ref().map(|drag| drag.id),
        Some(SCROLL_ID)
    );
    let start = offset(&runner);
    move_pointer(&mut runner, track_x, 90.0);
    assert!(offset(&runner) > start);
}
