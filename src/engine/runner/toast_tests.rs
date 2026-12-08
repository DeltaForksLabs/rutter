// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::widget::ToastKind;
use crate::{
    ToastActionProps, ToastContent, ToastOptions, ToastPromise, ToastPromiseContent, toast,
};
use std::future::{Future, ready};
use std::task::{Context, Poll, Waker};

const SIZE: (u32, u32) = (320, 240);
const ID: u64 = 45;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    Undo,
    Dismiss,
    Underlying,
}

#[derive(Default)]
struct Model {
    task: Option<ToastPromise>,
    disabled: bool,
    modal: bool,
    events: Vec<Msg>,
    compact: Option<Compact>,
}

struct Compact {
    visible: bool,
    duration_ms: u32,
    callback: Option<Msg>,
}

struct ToastApp;

impl AppLogic for ToastApp {
    type State = Model;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Model {
        Model::default()
    }

    fn view(model: &mut Model) -> Widget<'_, Msg> {
        let undo = || ToastContent {
            title: "Event created",
            description: Some("Sunday, December 3 at 9:00 AM"),
            icon: None,
            action_props: Some(ToastActionProps {
                label: "Undo",
                on_press: Msg::Undo,
                disabled: model.disabled,
            }),
        };
        let options = ToastOptions::default();
        let toast = if let Some(compact) = &model.compact {
            Widget::Toast {
                id: ID,
                visible: compact.visible,
                message: "The event could not be created.",
                kind: ToastKind::Error,
                position: crate::widget::ToastPosition::BottomRight,
                duration_ms: compact.duration_ms,
                on_dismiss: compact.callback,
            }
        } else if let Some(task) = &model.task {
            Widget::toast_promise(
                task,
                ToastPromiseContent {
                    loading: ToastContent::new("Saving event"),
                    success: undo(),
                    error: ToastContent::new("Save failed"),
                },
                options,
                Some(Msg::Dismiss),
            )
        } else {
            Widget::toast_with(
                true,
                undo(),
                ToastKind::Success,
                options,
                Some(Msg::Dismiss),
            )
        }
        .with_id(ID);
        column(vec![
            Widget::Button {
                text: "Underlying",
                on_press: Msg::Underlying,
                style: fixed(320.0, 240.0),
                color: None,
                variant: Default::default(),
            },
            toast,
            Widget::Modal {
                id: 50,
                visible: model.modal,
                on_dismiss: None,
                style: fixed(320.0, 240.0),
                child: Box::new(Widget::Button {
                    text: "Modal button",
                    on_press: Msg::Underlying,
                    style: fixed(100.0, 40.0),
                    color: None,
                    variant: Default::default(),
                }),
            },
        ])
    }

    fn update(model: &mut Model, message: Msg, _: &mut arboard::Clipboard) {
        model.events.push(message);
    }
}

fn press(runner: &mut RutterRunner<ToastApp>, rect: accesskit::Rect) {
    event(
        runner,
        WindowEvent::PointerButton {
            device_id: None,
            state: ElementState::Pressed,
            position: PhysicalPosition::new((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
}

#[test]
fn toast_promise_settles_in_place_then_expires_once() {
    for result in [Ok(()), Err(())] {
        let (task, future) = toast::track(ready(result));
        let mut future = std::pin::pin!(future);
        let mut runner = memory_runner::<ToastApp>(
            Model {
                task: Some(task),
                ..Default::default()
            },
            SIZE,
            1.0,
        );
        let initial = accessibility_tree(&mut runner, SIZE);
        let (id, loading) = named_node(&initial, "Saving event");
        assert_eq!(loading.live(), Some(accesskit::Live::Polite));
        assert_eq!(
            runner.engine.widget_states[&ID]
                .as_toast()
                .unwrap()
                .duration_ms,
            0
        );
        assert_eq!(
            future
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(result)
        );
        runner.refresh_async_toasts();
        assert!(
            runner.engine.layout_dirty,
            "completing a future wakes the runner"
        );
        publish(&mut runner);
        let settled = accessibility_tree(&mut runner, SIZE);
        let (new_id, _) = named_node(
            &settled,
            if result.is_ok() {
                "Event created"
            } else {
                "Save failed"
            },
        );
        assert_eq!(id, new_id);
        let state = runner
            .engine
            .widget_states
            .get_mut(&ID)
            .unwrap()
            .as_toast_mut()
            .unwrap();
        assert_eq!(state.duration_ms, 5_000);
        state.created_at -= Duration::from_secs(6);
        runner.process_scheduled_work();
        publish(&mut runner);
        runner.process_scheduled_work();
        assert_eq!(runner.engine.app_state.events, [Msg::Dismiss]);
        assert!(
            accessibility_tree(&mut runner, SIZE)
                .nodes
                .iter()
                .all(|(node, _)| *node != id)
        );
    }
}

#[test]
fn toast_promise_close_does_not_resurrect_and_new_task_reuses_id() {
    let (task, future) = toast::track(ready(Ok::<_, ()>(())));
    let mut runner = memory_runner::<ToastApp>(
        Model {
            task: Some(task),
            ..Default::default()
        },
        SIZE,
        1.0,
    );
    let update = accessibility_tree(&mut runner, SIZE);
    let (id, _) = named_node(&update, "Saving event");
    press(
        &mut runner,
        named_node(&update, "Dismiss notification")
            .1
            .bounds()
            .unwrap(),
    );
    let mut future = std::pin::pin!(future);
    assert!(
        future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_ready()
    );
    publish(&mut runner);
    assert!(
        accessibility_tree(&mut runner, SIZE)
            .nodes
            .iter()
            .all(|(node, _)| *node != id)
    );
    assert_eq!(runner.engine.app_state.events, [Msg::Dismiss]);
    let (new, _pending) = toast::track(std::future::pending::<Result<(), ()>>());
    runner.engine.app_state.task = Some(new);
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(
        named_node(&accessibility_tree(&mut runner, SIZE), "Saving event").0,
        id
    );
}

#[test]
fn toast_action_is_keyboard_reachable_and_disabled_card_blocks_clickthrough() {
    let mut runner = memory_runner::<ToastApp>(
        Model {
            disabled: true,
            ..Default::default()
        },
        SIZE,
        1.0,
    );
    let update = accessibility_tree(&mut runner, SIZE);
    let (id, button) = named_node(&update, "Undo");
    assert!(button.is_disabled());
    assert!(!button.supports_action(A11yAction::Click));
    press(&mut runner, button.bounds().unwrap());
    assert!(
        runner.engine.app_state.events.is_empty(),
        "did not activate the underlying button"
    );
    runner.engine.app_state.disabled = false;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    let underlying = named_node(&accessibility_tree(&mut runner, SIZE), "Underlying").0;
    runner.focus_widget(Some(underlying.0));
    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    assert_eq!(runner.engine.focused_widget_id, Some(id.0));
    key(&mut runner, NamedKey::Enter, KeyCode::Enter);
    publish(&mut runner);
    assert_eq!(runner.engine.app_state.events, [Msg::Undo]);
    assert!(!runner.engine.widget_states[&ID].as_toast().unwrap().visible);
    assert_ne!(runner.engine.focused_widget_id, Some(id.0));
}

fn action(runner: &mut RutterRunner<ToastApp>, action: A11yAction, node: NodeId) {
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node,
            data: None,
        });
    runner.process_accessibility_actions();
    assert!(runner.fatal_error.is_none());
}

#[test]
fn toast_accessibility_actions_respect_modal_scope_and_reject_stale_targets() {
    let mut runner = memory_runner::<ToastApp>(Model::default(), SIZE, 1.0);
    let (undo, _) = named_node(&accessibility_tree(&mut runner, SIZE), "Undo");
    action(&mut runner, A11yAction::Focus, undo);
    assert_eq!(runner.engine.focused_widget_id, Some(undo.0));

    runner.engine.app_state.modal = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    let modal_button = named_node(&accessibility_tree(&mut runner, SIZE), "Modal button").0;
    assert_eq!(runner.engine.focused_widget_id, Some(modal_button.0));
    assert!(
        accessibility_tree(&mut runner, SIZE)
            .nodes
            .iter()
            .all(|(node, _)| *node != undo)
    );
    action(&mut runner, A11yAction::Focus, undo);
    action(&mut runner, A11yAction::Click, undo);
    assert_eq!(runner.engine.focused_widget_id, Some(modal_button.0));
    assert!(runner.engine.app_state.events.is_empty());

    runner.engine.app_state.modal = false;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    action(&mut runner, A11yAction::Click, undo);
    action(&mut runner, A11yAction::Click, undo);
    assert_eq!(runner.engine.app_state.events, [Msg::Undo]);
}

#[test]
fn compact_toast_close_preserves_legacy_fields_callback_and_visibility_reset() {
    for callback in [Some(Msg::Dismiss), None] {
        let mut runner = memory_runner::<ToastApp>(
            Model {
                compact: Some(Compact {
                    visible: true,
                    duration_ms: 5_000,
                    callback,
                }),
                ..Default::default()
            },
            SIZE,
            1.0,
        );
        let tree = accessibility_tree(&mut runner, SIZE);
        let (status, node) = named_node(&tree, "The event could not be created.");
        assert_eq!(node.role(), accesskit::Role::Status);
        let (close_id, close) = named_node(&tree, "Dismiss notification");
        assert!(close.supports_action(A11yAction::Focus));
        if callback.is_some() {
            press(&mut runner, close.bounds().unwrap());
        } else {
            action(&mut runner, A11yAction::Focus, close_id);
            assert_eq!(runner.engine.focused_widget_id, Some(close_id.0));
            key(&mut runner, NamedKey::Enter, KeyCode::Enter);
        }
        publish(&mut runner);
        action(&mut runner, A11yAction::Click, close_id);
        assert_eq!(
            runner.engine.app_state.events,
            callback.into_iter().collect::<Vec<_>>()
        );
        assert!(
            accessibility_tree(&mut runner, SIZE)
                .nodes
                .iter()
                .all(|(id, _)| *id != status)
        );
        assert_ne!(runner.engine.focused_widget_id, Some(close_id.0));

        for visible in [false, true] {
            runner.engine.app_state.compact.as_mut().unwrap().visible = visible;
            runner.engine.layout_dirty = true;
            publish(&mut runner);
        }
        assert_eq!(
            named_node(
                &accessibility_tree(&mut runner, SIZE),
                "Dismiss notification"
            )
            .0,
            close_id
        );
        runner
            .engine
            .widget_states
            .get_mut(&ID)
            .unwrap()
            .as_toast_mut()
            .unwrap()
            .created_at -= Duration::from_secs(6);
        runner.process_scheduled_work();
        assert_eq!(
            runner.engine.app_state.events,
            callback.into_iter().chain(callback).collect::<Vec<_>>()
        );
        publish(&mut runner);
        assert_eq!(
            named_node(
                &accessibility_tree(&mut runner, SIZE),
                "Dismiss notification"
            )
            .0,
            close_id,
            "legacy timeout still rearms if the model remains visible"
        );
    }
}
