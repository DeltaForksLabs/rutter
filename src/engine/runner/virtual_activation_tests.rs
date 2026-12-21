// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::VirtualSelectionWith;
use winit::{event::Modifiers, keyboard::ModifiersState};

const COLLECTION: u64 = 75;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Message {
    Select(Vec<usize>),
    Open { epoch: usize, index: usize },
}

#[derive(Default)]
struct State {
    selected: Vec<usize>,
    messages: Vec<Message>,
    disabled: bool,
    epoch: usize,
}

struct App<const GRID: bool>;

fn item<'a>(index: usize) -> Option<Widget<'a, Message>> {
    (index != 4).then(|| {
        Widget::Text {
            content: format!("File {index}"),
            size: 14.0,
            color: None,
            style: Style::default(),
        }
        .enabled(index != 3)
    })
}

impl<const GRID: bool> AppLogic for App<GRID> {
    type State = State;
    type Message = Message;

    fn new(_: &mut FontSystem) -> State {
        State::default()
    }

    fn view(model: &mut State) -> Widget<'_, Message> {
        let epoch = model.epoch;
        let policy = VirtualSelectionWith::multiple_with_activation(
            &model.selected,
            Message::Select,
            move |index| Message::Open { epoch, index },
        );
        let style = fixed(260.0, 200.0);
        let widget = if GRID {
            Widget::virtual_grid_content_with_selection_with(2, 32.0, 5, &item, policy, style)
        } else {
            Widget::virtual_list_content_with_selection_with(32.0, 5, &item, policy, style)
        };
        widget.with_id(COLLECTION).enabled(!model.disabled)
    }

    fn update(model: &mut State, message: Message, _: &mut arboard::Clipboard) {
        if let Message::Select(selected) = &message {
            model.selected.clone_from(selected);
        }
        model.messages.push(message);
    }
}

fn mouse<const GRID: bool>(
    runner: &mut RutterRunner<App<GRID>>,
    state: ElementState,
    x: f64,
    y: f64,
) {
    let scale = f64::from(runner.engine.scale_factor);
    event(
        runner,
        WindowEvent::PointerButton {
            device_id: None,
            state,
            position: PhysicalPosition::new(x * scale, y * scale),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
}

fn click<const GRID: bool>(runner: &mut RutterRunner<App<GRID>>, x: f64, y: f64) {
    mouse(runner, ElementState::Pressed, x, y);
    mouse(runner, ElementState::Released, x, y);
}

fn activate_by_click<const GRID: bool>(viewport: (u32, u32), scale: f64) {
    let mut runner = memory_runner::<App<GRID>>(State::default(), viewport, scale);
    click(&mut runner, 24.0, 20.0);
    assert_eq!(runner.engine.app_state.messages, [Message::Select(vec![0])]);
    runner.engine.app_state.epoch = 7;
    runner.engine.layout_dirty = true;
    mouse(&mut runner, ElementState::Pressed, 27.0, 20.0);
    assert_eq!(runner.engine.app_state.messages.len(), 1);
    mouse(&mut runner, ElementState::Released, 27.0, 20.0);
    assert_eq!(
        runner.engine.app_state.messages,
        [
            Message::Select(vec![0]),
            Message::Open { epoch: 7, index: 0 }
        ]
    );
    click(&mut runner, 27.0, 20.0);
    assert_eq!(
        runner.engine.app_state.messages.len(),
        2,
        "triple click must not open twice"
    );
}

#[test]
fn virtual_activation_dispatches_on_second_release_for_lists_and_grids() {
    activate_by_click::<false>((320, 240), 1.0);
    activate_by_click::<true>((800, 240), 2.0);
}

#[test]
fn virtual_activation_ignores_different_rows_drags_modifiers_and_unavailable_items() {
    let mut runner = memory_runner::<App<false>>(State::default(), PAGE, 1.0);
    click(&mut runner, 24.0, 31.0);
    click(&mut runner, 24.0, 33.0);
    assert_eq!(runner.engine.app_state.selected, [1]);
    mouse(&mut runner, ElementState::Pressed, 24.0, 33.0);
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            position: PhysicalPosition::new(24.0, 68.0),
            primary: true,
            source: PointerSource::Mouse,
        },
    );
    mouse(&mut runner, ElementState::Released, 24.0, 33.0);
    assert_eq!(runner.engine.app_state.selected, [1, 2]);
    event(
        &mut runner,
        WindowEvent::ModifiersChanged(Modifiers::from(ModifiersState::SHIFT)),
    );
    click(&mut runner, 24.0, 20.0);
    click(&mut runner, 24.0, 20.0);
    event(
        &mut runner,
        WindowEvent::ModifiersChanged(Modifiers::default()),
    );
    for y in [105.0, 140.0] {
        click(&mut runner, 24.0, y);
        click(&mut runner, 24.0, y);
        key(&mut runner, NamedKey::Enter, KeyCode::Enter);
    }
    assert!(
        !runner
            .engine
            .app_state
            .messages
            .iter()
            .any(|m| matches!(m, Message::Open { .. }))
    );
}

#[test]
fn virtual_activation_exposes_a_keyboard_and_accesskit_action_without_changing_selection() {
    let state = State {
        selected: vec![1, 2],
        ..State::default()
    };
    let mut runner = memory_runner::<App<true>>(state, PAGE, 1.0);
    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    key(&mut runner, NamedKey::Enter, KeyCode::Enter);
    assert_eq!(
        runner.engine.app_state.messages,
        [Message::Open { epoch: 0, index: 1 }]
    );
    let tree = accessibility_tree(&mut runner, PAGE);
    let target = NodeId(COLLECTION);
    let node = &tree.nodes.iter().find(|(id, _)| *id == target).unwrap().1;
    assert!(node.is_multiselectable());
    let [action] = node.custom_actions() else {
        panic!("expected activation action");
    };
    let request = ActionRequest {
        target_tree: accesskit::TreeId::ROOT,
        target_node: target,
        action: A11yAction::CustomAction,
        data: Some(accesskit::ActionData::CustomAction(action.id)),
    };
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(request.clone());
    runner.process_accessibility_actions();
    assert_eq!(runner.engine.app_state.messages.len(), 2);
    assert_eq!(runner.engine.app_state.selected, [1, 2]);

    runner.engine.app_state.disabled = true;
    runner.engine.layout_dirty = true;
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(request);
    runner.process_accessibility_actions();
    assert_eq!(runner.engine.app_state.messages.len(), 2);
    let tree = accessibility_tree(&mut runner, PAGE);
    let node = &tree.nodes.iter().find(|(id, _)| *id == target).unwrap().1;
    assert!(node.is_disabled());
    assert!(node.custom_actions().is_empty());
}
