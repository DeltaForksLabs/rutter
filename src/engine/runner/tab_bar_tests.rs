use super::*;
use crate::{TabBarOptions, TabItem, TabOrientation, TabVariant};
use accesskit::{Orientation, Role};
use winit::event::TouchPhase;

const VIEW: (u32, u32) = (240, 160);
const TABS_ID: u64 = 14;
const SCROLL_ID: u64 = 15;
const ITEMS: &[TabItem<'static>] = &[
    TabItem::new("First"),
    TabItem::new("Disabled").disabled(true),
    TabItem::new("Third"),
    TabItem::new("Fourth"),
    TabItem::new("Last"),
];

#[derive(Default)]
struct Model {
    direction: LayoutDirection,
    orientation: TabOrientation,
    active: usize,
    changes: Vec<usize>,
}

struct TabsApp;

impl AppLogic for TabsApp {
    type State = Model;
    type Message = usize;

    fn new(_: &mut FontSystem) -> Model {
        Model::default()
    }

    fn view(model: &mut Model) -> Widget<'_, usize> {
        let height = if model.orientation == TabOrientation::Horizontal {
            44.0
        } else {
            96.0
        };
        Widget::scroll_view(
            column(vec![
                Widget::tab_bar_configured(
                    ITEMS,
                    model.active,
                    |index| index,
                    TabBarOptions {
                        orientation: model.orientation,
                        variant: TabVariant::Pill,
                    },
                    fixed(200.0, height),
                )
                .with_id(TABS_ID)
                .with_direction(model.direction),
                Widget::Spacer {
                    style: fixed(200.0, 512.0),
                },
            ]),
            fixed(220.0, VIEW.1 as f32),
        )
        .with_id(SCROLL_ID)
    }

    fn update(model: &mut Model, index: usize, _: &mut arboard::Clipboard) {
        model.active = index;
        model.changes.push(index);
    }
}

fn wheel(runner: &mut RutterRunner<TabsApp>, delta: MouseScrollDelta) {
    runner.update_cursor_position(PhysicalPosition::new(100.0, 20.0));
    event(
        runner,
        WindowEvent::MouseWheel {
            device_id: None,
            delta,
            phase: TouchPhase::Moved,
        },
    );
}

fn click(runner: &mut RutterRunner<TabsApp>, x: f64, y: f64) {
    for state in [ElementState::Pressed, ElementState::Released] {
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
}

fn action(runner: &mut RutterRunner<TabsApp>, action: A11yAction, target_node: NodeId) {
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            data: None,
        });
    runner.process_accessibility_actions();
    assert!(runner.fatal_error.is_none());
}

#[test]
fn tab_bar_wheel_reveals_hidden_tabs_without_selecting_and_bubbles_at_the_edge() {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut runner = memory_runner::<TabsApp>(
            Model {
                direction,
                ..Default::default()
            },
            VIEW,
            1.0,
        );
        let initial = accessibility_tree(&mut runner, VIEW);
        let (first, selected) = named_node(&initial, "First");
        let (last, hidden) = named_node(&initial, "Last");
        assert_eq!(selected.is_selected(), Some(true));
        assert_eq!(hidden.bounds().unwrap().width(), 0.0);
        wheel(&mut runner, MouseScrollDelta::LineDelta(0.0, -20.0));
        let scrolled = accessibility_tree(&mut runner, VIEW);
        assert_eq!(named_node(&scrolled, "First").0, first);
        assert_eq!(
            named_node(&scrolled, "First").1.bounds().unwrap().width(),
            0.0
        );
        let last_bounds = named_node(&scrolled, "Last").1.bounds().unwrap();
        assert_eq!(named_node(&scrolled, "Last").0, last);
        assert_eq!(last_bounds.width(), 96.0);
        assert!(runner.engine.app_state.changes.is_empty());
        assert_eq!(
            runner.engine.widget_states[&SCROLL_ID]
                .as_scroll()
                .unwrap()
                .offset_y,
            0.0
        );

        click(&mut runner, (last_bounds.x0 + last_bounds.x1) / 2.0, 20.0);
        publish(&mut runner);
        assert_eq!(runner.engine.app_state.changes, [4]);
        wheel(&mut runner, MouseScrollDelta::LineDelta(0.0, -1.0));
        assert_eq!(
            runner.engine.widget_states[&SCROLL_ID]
                .as_scroll()
                .unwrap()
                .offset_y,
            40.0
        );
        let clipped = accessibility_tree(&mut runner, VIEW);
        assert_eq!(
            named_node(&clipped, "Last").1.bounds().unwrap().height(),
            4.0
        );
    }
}

#[test]
fn tab_bar_rtl_trackpad_keys_and_accessibility_keep_logical_indices() {
    let mut runner = memory_runner::<TabsApp>(
        Model {
            direction: LayoutDirection::Rtl,
            ..Default::default()
        },
        VIEW,
        1.0,
    );
    let start = accessibility_tree(&mut runner, VIEW);
    let (first, _) = named_node(&start, "First");
    let (disabled_id, disabled) = named_node(&start, "Disabled");
    let (third, _) = named_node(&start, "Third");
    assert!(disabled.is_disabled());
    assert!(!disabled.supports_action(A11yAction::Click));
    assert!(!disabled.supports_action(A11yAction::Focus));
    action(&mut runner, A11yAction::Click, disabled_id);
    click(&mut runner, 50.0, 20.0);
    assert!(runner.engine.app_state.changes.is_empty());

    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    assert_eq!(runner.engine.focused_widget_id, Some(first.0));
    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    publish(&mut runner);
    assert_eq!(runner.engine.focused_widget_id, Some(third.0));
    assert_eq!(
        named_node(&accessibility_tree(&mut runner, VIEW), "Third")
            .1
            .bounds()
            .unwrap()
            .width(),
        96.0
    );
    assert!(
        runner.engine.app_state.changes.is_empty(),
        "Tab changes focus but not selection"
    );
    action(&mut runner, A11yAction::Focus, first);
    key(&mut runner, NamedKey::ArrowLeft, KeyCode::ArrowLeft);
    publish(&mut runner);
    assert_eq!(runner.engine.app_state.changes, [2]);
    assert_eq!(runner.engine.focused_widget_id, Some(third.0));

    wheel(
        &mut runner,
        MouseScrollDelta::PixelDelta(PhysicalPosition::new(400.0, 0.0)),
    );
    let scrolled = accessibility_tree(&mut runner, VIEW);
    assert_eq!(
        named_node(&scrolled, "Last").1.bounds().unwrap().width(),
        96.0
    );
    action(&mut runner, A11yAction::Focus, first);
    publish(&mut runner);
    assert_eq!(
        named_node(&accessibility_tree(&mut runner, VIEW), "First")
            .1
            .bounds()
            .unwrap()
            .width(),
        96.0
    );
    assert_eq!(runner.engine.app_state.changes, [2]);
}

#[test]
fn tab_bar_vertical_uses_y_hit_positions_and_up_down_navigation() {
    let mut runner = memory_runner::<TabsApp>(
        Model {
            orientation: TabOrientation::Vertical,
            direction: LayoutDirection::Rtl,
            ..Default::default()
        },
        VIEW,
        1.0,
    );
    let initial = accessibility_tree(&mut runner, VIEW);
    let list = initial
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::TabList)
        .unwrap();
    assert_eq!(list.1.orientation(), Some(Orientation::Vertical));
    let first = named_node(&initial, "First").1.bounds().unwrap();
    let disabled = named_node(&initial, "Disabled").1.bounds().unwrap();
    assert_eq!(first.x0, disabled.x0);
    assert_eq!(first.y1, disabled.y0);
    wheel(&mut runner, MouseScrollDelta::LineDelta(0.0, -1.0));
    let scrolled = accessibility_tree(&mut runner, VIEW);
    assert_eq!(
        named_node(&scrolled, "First").1.bounds().unwrap().height(),
        0.0
    );
    assert_eq!(
        named_node(&scrolled, "Third").1.bounds().unwrap().height(),
        40.0
    );
    assert!(runner.engine.app_state.changes.is_empty());
    wheel(&mut runner, MouseScrollDelta::LineDelta(0.0, 1.0));
    click(&mut runner, 100.0, 55.0);
    assert!(runner.engine.app_state.changes.is_empty());
    click(&mut runner, 100.0, 20.0);
    key(&mut runner, NamedKey::ArrowDown, KeyCode::ArrowDown);
    publish(&mut runner);
    assert_eq!(runner.engine.app_state.changes, [0, 2]);
    assert_eq!(
        named_node(&accessibility_tree(&mut runner, VIEW), "Third")
            .1
            .bounds()
            .unwrap()
            .height(),
        40.0
    );
    key(&mut runner, NamedKey::ArrowLeft, KeyCode::ArrowLeft);
    assert_eq!(runner.engine.app_state.changes, [0, 2]);
    key(&mut runner, NamedKey::End, KeyCode::End);
    publish(&mut runner);
    assert_eq!(runner.engine.app_state.changes, [0, 2, 4]);
    assert_eq!(
        named_node(&accessibility_tree(&mut runner, VIEW), "Last")
            .1
            .bounds()
            .unwrap()
            .height(),
        40.0
    );
}
