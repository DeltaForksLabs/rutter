// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::{
    ChangeCallback, FileTreeAvailability, FileTreeEvent, FileTreeItem, FileTreeKey, FileTreeKind,
    FileTreeModel, FileTreeOptions,
};
use winit::event::{MouseScrollDelta, TouchPhase};

const TREE: u64 = 75;
const VIEW: (u32, u32) = (320, 240);

#[derive(Clone)]
struct Model {
    items: Vec<FileTreeItem>,
    selected: Option<FileTreeKey>,
    events: Vec<FileTreeEvent>,
    disabled: bool,
}

struct App<const RTL: bool>;

fn item_key(id: u64) -> FileTreeKey {
    FileTreeKey::new(id).unwrap()
}

fn fixture() -> Model {
    use FileTreeAvailability::{DisabledItem, DisabledSubtree};
    use FileTreeKind::{File, Folder};
    Model {
        items: vec![
            FileTreeItem::new(item_key(1), "src", Folder),
            FileTreeItem::new(item_key(2), "main.rs", File).with_parent(item_key(1)),
            FileTreeItem::new(item_key(3), "disabled", Folder)
                .with_availability(DisabledItem)
                .with_expanded(true),
            FileTreeItem::new(item_key(4), "reachable", File).with_parent(item_key(3)),
            FileTreeItem::new(item_key(5), "protected", Folder)
                .with_availability(DisabledSubtree)
                .with_expanded(true),
            FileTreeItem::new(item_key(6), "blocked child", File).with_parent(item_key(5)),
            FileTreeItem::new(item_key(7), "README", File),
        ],
        events: Vec::new(),
        selected: None,
        disabled: false,
    }
}

impl<const RTL: bool> AppLogic for App<RTL> {
    type State = Model;
    type Message = FileTreeEvent;

    fn new(_: &mut FontSystem) -> Model {
        fixture()
    }

    fn view(model: &mut Model) -> Widget<'_, FileTreeEvent> {
        let tree = Widget::file_tree(
            FileTreeModel::try_new(model.items.clone()).unwrap(),
            FileTreeOptions::new("Files").with_selected(model.selected),
            ChangeCallback::from_function(|event| event),
            fixed(280.0, 160.0),
        )
        .with_id(TREE)
        .enabled(!model.disabled);
        Widget::scroll_view(
            column(vec![
                tree,
                Widget::Text {
                    content: "After the tree".into(),
                    color: None,
                    size: 14.0,
                    style: fixed(280.0, 300.0),
                },
            ]),
            fixed(320.0, 240.0),
        )
        .with_id(77)
        .with_direction(if RTL {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        })
    }

    fn update(model: &mut Model, event: FileTreeEvent, _: &mut arboard::Clipboard) {
        model.events.push(event);
        match event {
            FileTreeEvent::Select(key) => model.selected = Some(key),
            FileTreeEvent::SetExpanded { key, expanded } => {
                let item = model
                    .items
                    .iter_mut()
                    .find(|item| item.key() == key)
                    .unwrap();
                *item = item.clone().with_expanded(expanded);
            }
            _ => {}
        }
    }
}

fn action<const RTL: bool>(
    runner: &mut RutterRunner<App<RTL>>,
    target_node: NodeId,
    action: A11yAction,
    data: Option<accesskit::ActionData>,
) {
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            action,
            data,
        });
    runner.process_accessibility_actions();
    assert!(runner.fatal_error.is_none());
}

fn active<const RTL: bool>(runner: &mut RutterRunner<App<RTL>>) -> Option<NodeId> {
    named_node(&accessibility_tree(runner, VIEW), "Files")
        .1
        .active_descendant()
}

#[test]
fn file_tree_keyboard_keeps_selection_separate_and_recovers_from_collapse() {
    let mut runner = memory_runner::<App<true>>(fixture(), VIEW, 1.0);
    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    let tree = accessibility_tree(&mut runner, VIEW);
    let (folder, src) = named_node(&tree, "src");
    assert_eq!(src.is_expanded(), Some(false));
    assert_eq!(tree.focus, named_node(&tree, "Files").0);
    assert_eq!(active(&mut runner), Some(folder));
    key(&mut runner, NamedKey::ArrowLeft, KeyCode::ArrowLeft);
    publish(&mut runner);
    let expanded = accessibility_tree(&mut runner, VIEW);
    let (file, child) = named_node(&expanded, "main.rs");
    assert_eq!(child.level(), Some(2));
    assert_eq!(named_node(&expanded, "src").1.children(), [file]);
    key(&mut runner, NamedKey::ArrowLeft, KeyCode::ArrowLeft);
    assert_eq!(active(&mut runner), Some(file));
    key(&mut runner, NamedKey::Enter, KeyCode::Enter);
    assert_eq!(
        runner.engine.app_state.events,
        [
            FileTreeEvent::SetExpanded {
                key: item_key(1),
                expanded: true
            },
            FileTreeEvent::Open(item_key(2))
        ]
    );
    assert_eq!(runner.engine.app_state.selected, None);
    action(&mut runner, folder, A11yAction::Collapse, None);
    publish(&mut runner);
    assert_eq!(active(&mut runner), Some(folder));
    assert!(
        !accessibility_tree(&mut runner, VIEW)
            .nodes
            .iter()
            .any(|(id, _)| *id == file)
    );
}

#[test]
fn file_tree_disabled_rows_do_not_activate_and_reordering_preserves_node_identity() {
    let mut runner = memory_runner::<App<false>>(fixture(), VIEW, 1.0);
    let tree = accessibility_tree(&mut runner, VIEW);
    for label in ["disabled", "protected", "blocked child"] {
        let (id, node) = named_node(&tree, label);
        assert!(node.is_disabled());
        assert!(!node.supports_action(A11yAction::Click));
        action(&mut runner, id, A11yAction::Click, None);
    }
    let disabled = named_node(&tree, "disabled").1.bounds().unwrap();
    event(
        &mut runner,
        WindowEvent::PointerButton {
            device_id: None,
            state: ElementState::Pressed,
            position: PhysicalPosition::new(disabled.x0 + 100.0, disabled.y0 + 12.0),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
    assert!(runner.engine.app_state.events.is_empty());
    let reachable = named_node(&tree, "reachable").0;
    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    key(&mut runner, NamedKey::ArrowDown, KeyCode::ArrowDown);
    assert_eq!(active(&mut runner), Some(reachable));
    action(&mut runner, reachable, A11yAction::Click, None);
    action(
        &mut runner,
        reachable,
        A11yAction::CustomAction,
        Some(accesskit::ActionData::CustomAction(
            crate::file_tree::OPEN_ACTION_ID,
        )),
    );
    assert_eq!(
        runner.engine.app_state.events,
        [
            FileTreeEvent::Select(item_key(4)),
            FileTreeEvent::Open(item_key(4))
        ]
    );
    runner.engine.app_state.items.reverse();
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    let updated = accessibility_tree(&mut runner, VIEW);
    let (key, row) = named_node(&updated, "reachable");
    assert_eq!(key, reachable);
    assert_eq!(row.is_selected(), Some(true));
    assert_eq!(active(&mut runner), Some(reachable));
    runner.engine.app_state.disabled = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    let disabled_tree = accessibility_tree(&mut runner, VIEW);
    assert!(
        named_node(&disabled_tree, "Files")
            .1
            .active_descendant()
            .is_none()
    );
    let disabled_file = named_node(&disabled_tree, "reachable").1;
    assert!(disabled_file.is_disabled());
    assert!(disabled_file.custom_actions().is_empty());
    action(&mut runner, reachable, A11yAction::Click, None);
    assert_eq!(runner.engine.app_state.events.len(), 2);
}

#[test]
fn file_tree_wheel_bubbles_to_outer_scroll_after_reaching_its_boundary() {
    let mut runner = memory_runner::<App<false>>(fixture(), VIEW, 1.0);
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            position: PhysicalPosition::new(50.0, 48.0),
            primary: true,
            source: PointerSource::Mouse,
        },
    );
    for expected in [0.0, 72.0] {
        event(
            &mut runner,
            WindowEvent::MouseWheel {
                device_id: None,
                delta: MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -72.0)),
                phase: TouchPhase::Moved,
            },
        );
        assert_eq!(
            runner.engine.widget_states[&TREE]
                .as_file_tree()
                .unwrap()
                .scroll
                .offset_y,
            32.0
        );
        assert_eq!(
            runner.engine.widget_states[&77]
                .as_scroll()
                .unwrap()
                .offset_y,
            expected
        );
    }
    assert!(runner.engine.app_state.events.is_empty());
}

#[test]
fn file_tree_dragging_the_thumb_does_not_select_and_clips_accessible_rows() {
    let mut runner = memory_runner::<App<false>>(fixture(), VIEW, 1.5);
    let before = accessibility_tree(&mut runner, VIEW);
    let tree = named_node(&before, "Files").1.bounds().unwrap();
    let x = (tree.x1 - 6.0) * 1.5;
    event(
        &mut runner,
        WindowEvent::PointerButton {
            device_id: None,
            state: ElementState::Pressed,
            position: PhysicalPosition::new(x, 20.0 * 1.5),
            primary: true,
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            position: PhysicalPosition::new(x, 100.0 * 1.5),
            primary: true,
            source: PointerSource::Mouse,
        },
    );
    let scrolled = accessibility_tree(&mut runner, VIEW);
    assert_eq!(
        named_node(&scrolled, "src").1.bounds().unwrap().height(),
        0.0
    );
    assert_eq!(
        named_node(&scrolled, "README").1.bounds().unwrap().y1,
        tree.y1
    );
    assert!(runner.engine.app_state.events.is_empty());

    let outer = runner
        .engine
        .widget_states
        .get_mut(&77)
        .unwrap()
        .as_scroll_mut()
        .unwrap();
    outer.set_offset(64.0);
    let clipped = accessibility_tree(&mut runner, VIEW);
    let tree = named_node(&clipped, "Files").1.bounds().unwrap();
    let row = named_node(&clipped, "README").1.bounds().unwrap();
    assert_eq!(tree.y0, 0.0);
    assert_eq!(tree.y1, 96.0);
    assert_eq!(row.y1, tree.y1);
}
