//! Item 69: direction scopes are transparent to identity, not to presentation.
use super::*;
use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::spacing;
use crate::{Theme, Widget};
use accesskit::{Action as A11yAction, ActionHandler, ActionRequest, Node, NodeId, TextDirection};
use taffy::prelude::{NodeId as LayoutNodeId, Size, Style};
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::keyboard::{KeyCode, KeyLocation, PhysicalKey};

#[path = "file_tree_tests.rs"]
mod file_tree;
mod scroll;
#[path = "tab_bar_tests.rs"]
mod tabs;
#[path = "toast_tests.rs"]
mod toasts;
#[path = "virtual_activation_tests.rs"]
mod virtual_activation;

const WINDOW: WindowId = WindowId::from_raw(1);
const PAGE: (u32, u32) = (320, 240);
const MANUAL_ID: u64 = 42;
const LABELS: [[&str; 2]; 4] = [
    ["Outer A", "Outer B"],
    ["Override A", "Override B"],
    ["Following A", "Following B"],
    ["Page A", "Page B"],
];

fn fixed(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Style::default()
    }
}

fn column<'a, Msg>(children: Vec<Widget<'a, Msg>>) -> Widget<'a, Msg> {
    Widget::Column {
        children,
        style: Style {
            flex_shrink: 0.0,
            ..Style::default()
        },
    }
}

fn memory_runner<A: AppLogic + 'static>(
    state: A::State,
    viewport: (u32, u32),
    scale: f64,
) -> RutterRunner<A> {
    let mut engine = RutterEngine::<A>::new().expect("memory-window test clipboard service");
    engine.app_state = state;
    engine.scale_factor = scale as f32;
    engine.window = Some(Rc::new(MemoryWindow {
        size: LogicalSize::new(viewport.0, viewport.1).to_physical(scale),
        scale,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    let mut runner = RutterRunner::with_engine(engine);
    runner.active_window_id = Some(WINDOW);
    publish(&mut runner);
    runner
}

fn publish<A: AppLogic + 'static>(runner: &mut RutterRunner<A>) {
    runner.refresh_layout_before_keyboard_input().unwrap();
}

fn event<A: AppLogic + 'static>(runner: &mut RutterRunner<A>, event: WindowEvent) {
    runner.window_event(&MemoryEventLoop::default(), WINDOW, event);
    assert!(runner.fatal_error.is_none(), "{:?}", runner.fatal_error);
}

fn key<A: AppLogic + 'static>(runner: &mut RutterRunner<A>, key: NamedKey, code: KeyCode) {
    event(
        runner,
        WindowEvent::KeyboardInput {
            device_id: None,
            is_synthetic: false,
            event: KeyEvent {
                physical_key: PhysicalKey::Code(code),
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
}

fn accessibility_tree<A: AppLogic + 'static>(
    runner: &mut RutterRunner<A>,
    viewport: (u32, u32),
) -> accesskit::TreeUpdate {
    let engine = &mut runner.engine;
    let widget = A::view(&mut engine.app_state);
    build_accessibility_update(
        &engine.taffy,
        &widget,
        engine.last_root_node,
        AccessibilityInputs {
            input_states: &engine.input_states,
            widget_states: &engine.widget_states,
            focused_widget_id: engine.focused_widget_id,
            viewport: (viewport.0 as f32, viewport.1 as f32),
            direction: A::locale().direction(),
        },
    )
}

fn named_node<'a>(tree: &'a accesskit::TreeUpdate, label: &str) -> (NodeId, &'a Node) {
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .unwrap_or_else(|| panic!("missing AccessKit node for {label}"));
    (*id, node)
}

#[derive(Default)]
struct DirectionModel {
    scoped: bool,
    disable_override: bool,
    changes: Vec<f32>,
}

struct DirectionApp;

fn slider_row<'a>(index: usize, model: &DirectionModel) -> Widget<'a, f32> {
    let [first, second] = LABELS[index].map(|label| {
        Widget::slider(
            50.0,
            0.0,
            100.0,
            1.0,
            |value| value,
            fixed(100.0, 40.0),
            label,
        )
    });
    let second = if index == 1 {
        let second = if model.scoped {
            second.with_direction(LayoutDirection::Ltr)
        } else {
            second
        };
        second
            .try_with_id(MANUAL_ID)
            .expect("provider forwards manual ID assignment")
    } else {
        second
    };
    let row = Widget::Row {
        children: vec![first, second],
        style: Style {
            gap: Size::length(spacing::SM),
            ..fixed(200.0 + spacing::SM, 40.0)
        },
    };
    if model.scoped && index == 1 {
        // These wrappers share one layout node. Disabled must be orthogonal to direction.
        row.with_direction(LayoutDirection::Ltr)
            .enabled(!model.disable_override)
            .with_direction(LayoutDirection::Rtl)
    } else {
        row
    }
}

impl AppLogic for DirectionApp {
    type State = DirectionModel;
    type Message = f32;

    fn new(_: &mut FontSystem) -> DirectionModel {
        DirectionModel::default()
    }

    fn view(model: &mut DirectionModel) -> Widget<'_, f32> {
        let group = column((0..3).map(|index| slider_row(index, model)).collect());
        let group = if model.scoped {
            group.with_direction(LayoutDirection::Rtl)
        } else {
            group
        };
        column(vec![group, slider_row(3, model)])
    }

    fn update(model: &mut DirectionModel, value: f32, _: &mut arboard::Clipboard) {
        model.changes.push(value);
    }
}

fn layout_nodes(runner: &RutterRunner<DirectionApp>) -> Vec<LayoutNodeId> {
    let engine = &runner.engine;
    let children = |node| engine.taffy.children(node).unwrap();
    let root = engine.last_root_node;
    let [group, page_row] = children(root).try_into().expect("two page children");
    let mut rows = children(group);
    assert_eq!(rows.len(), 3);
    rows.push(page_row);
    let mut nodes = vec![root, group];
    for row in rows {
        let [first, second] = children(row).try_into().expect("two sliders per row");
        assert!(children(first).is_empty() && children(second).is_empty());
        nodes.extend([row, first, second]);
    }
    nodes
}

fn assert_rows(
    baseline: &accesskit::TreeUpdate,
    published: &accesskit::TreeUpdate,
    rtl_rows: [bool; 4],
) {
    for ([first, second], rtl) in LABELS.into_iter().zip(rtl_rows) {
        let direction = if rtl {
            TextDirection::RightToLeft
        } else {
            TextDirection::LeftToRight
        };
        let bounds = [first, second].map(|label| {
            let (id, node) = named_node(published, label);
            assert_eq!(id, named_node(baseline, label).0, "{label} changed ID");
            assert_eq!(node.text_direction(), Some(direction), "{label}");
            let bounds = node.bounds().expect("slider bounds");
            assert_eq!((bounds.width(), bounds.height()), (100.0, 40.0), "{label}");
            bounds
        });
        let [left, right] = if rtl { [bounds[1], bounds[0]] } else { bounds };
        assert_eq!(right.x0 - left.x1, f64::from(spacing::SM), "row {first}");
        assert_eq!(left.y0, right.y0, "row {first}");
    }
}

#[test]
fn nested_providers_preserve_layout_and_widget_identity_and_change_inline_keys() {
    let mut runner = memory_runner::<DirectionApp>(DirectionModel::default(), PAGE, 1.0);
    let nodes = layout_nodes(&runner);
    let baseline = accessibility_tree(&mut runner, PAGE);
    let automatic_id = named_node(&baseline, "Outer A").0;
    assert_eq!(named_node(&baseline, "Override B").0, NodeId(MANUAL_ID));
    key(&mut runner, NamedKey::Tab, KeyCode::Tab);
    assert_eq!(runner.engine.focused_widget_id, Some(automatic_id.0));
    key(&mut runner, NamedKey::ArrowRight, KeyCode::ArrowRight);

    for scoped in [true, false] {
        runner.engine.app_state.scoped = scoped;
        runner.engine.layout_dirty = true;
        publish(&mut runner);
        assert_eq!(layout_nodes(&runner), nodes);
        let tree = accessibility_tree(&mut runner, PAGE);
        assert_rows(&baseline, &tree, [scoped, false, scoped, false]);
        assert_eq!(tree.focus, automatic_id);
        key(&mut runner, NamedKey::ArrowRight, KeyCode::ArrowRight);
    }
    assert_eq!(runner.engine.app_state.changes, [51.0, 49.0, 51.0]);
}

fn increment(runner: &mut RutterRunner<DirectionApp>, target_node: NodeId) {
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action: A11yAction::Increment,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            data: None,
        });
    runner.process_accessibility_actions();
    assert!(runner.fatal_error.is_none());
}

#[test]
fn disabled_subtree_keeps_ltr_accesskit_nodes_but_rejects_actions() {
    let mut runner = memory_runner::<DirectionApp>(
        DirectionModel {
            scoped: true,
            ..DirectionModel::default()
        },
        PAGE,
        1.0,
    );
    let nodes = layout_nodes(&runner);
    let baseline = accessibility_tree(&mut runner, PAGE);
    let id = named_node(&baseline, "Override A").0;
    increment(&mut runner, id);
    assert_eq!(runner.engine.app_state.changes, [51.0]);

    runner.engine.app_state.disable_override = true;
    runner.engine.layout_dirty = true;
    // Simulate a request queued against the previously enabled tree.
    increment(&mut runner, id);
    assert_eq!(layout_nodes(&runner), nodes);
    let disabled = accessibility_tree(&mut runner, PAGE);
    assert_rows(&baseline, &disabled, [true, false, true, false]);
    for (index, labels) in LABELS.into_iter().enumerate() {
        for label in labels {
            let (_, node) = named_node(&disabled, label);
            assert_eq!(node.role(), accesskit::Role::Slider);
            assert_eq!(node.is_disabled(), index == 1, "{label}");
            for action in [
                A11yAction::Focus,
                A11yAction::Increment,
                A11yAction::Decrement,
            ] {
                assert_eq!(
                    node.supports_action(action),
                    index != 1,
                    "{label}: {action:?}"
                );
            }
        }
    }
    assert_eq!(runner.engine.app_state.changes, [51.0]);

    runner.engine.app_state.disable_override = false;
    runner.engine.layout_dirty = true;
    increment(&mut runner, id);
    assert_eq!(runner.engine.app_state.changes, [51.0, 51.0]);
}

const CONTROL_WIDTH: f32 = 128.0;
const CONTROL_HEIGHT: f32 = 36.0;

struct IndicatorApp;

fn indicators<'a>() -> Widget<'a, ()> {
    let style = || fixed(CONTROL_WIDTH, CONTROL_HEIGHT);
    column(vec![
        Widget::progress_bar(0.25, false, style()),
        Widget::switch_with(true, |_| (), style()),
        Widget::tab_bar(&["First", "Second"], 0, |_| (), style()),
    ])
}

impl AppLogic for IndicatorApp {
    type State = ();
    type Message = ();

    fn new(_: &mut FontSystem) {}

    fn view(_: &mut ()) -> Widget<'_, ()> {
        Widget::Row {
            children: vec![
                indicators(),
                indicators().with_direction(LayoutDirection::Rtl),
            ],
            style: Style {
                gap: Size::length(spacing::LG),
                ..Style::default()
            },
        }
    }

    fn update(_: &mut (), _: (), _: &mut arboard::Clipboard) {}
}

#[test]
fn rtl_progress_fill_switch_thumb_and_tab_underline_mirror_in_raster() {
    for (width, scale, theme) in [
        (320, 1.0, Theme::light()),
        (320, 1.5, Theme::dark()),
        (800, 2.0, Theme::light()),
    ] {
        let runner = memory_runner::<IndicatorApp>((), (width, 120), scale);
        let size: PhysicalSize<i32> = LogicalSize::new(width, 120).to_physical(scale);
        let mut surface =
            skia_safe::surfaces::raster_n32_premul((size.width, size.height)).unwrap();
        let engine = &runner.engine;
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        canvas.scale((scale as f32, scale as f32));
        crate::render::draw_widgets(
            canvas,
            &engine.taffy,
            engine.last_root_node,
            &IndicatorApp::view(&mut ()),
            &mut engine.font_system.borrow_mut(),
            &mut cosmic_text::SwashCache::new(),
            Point::new(-1.0, -1.0),
            None,
            &engine.input_states,
            &engine.widget_states,
            &mut HashMap::new(),
            &mut crate::render::text::TextBufferCache::default(),
            false,
            &theme,
            scale as f32,
        );
        let pixels = surface.peek_pixels().unwrap();
        let sample = |x: f32, y: f32| {
            pixels.get_color(((f64::from(x) * scale) as i32, (f64::from(y) * scale) as i32))
        };
        let rtl_x = CONTROL_WIDTH + spacing::LG;
        // All samples are inside solid indicators or track regions, away from glyphs and edges.
        for (label, x, y, color) in [
            ("progress fill", 16.0, 18.0, theme.primary),
            ("switch thumb", 28.0, 54.0, theme.on_primary),
            ("tab underline", 32.0, 107.0, theme.primary),
        ] {
            let mirrored = CONTROL_WIDTH - x;
            assert_eq!(sample(x, y), color, "{label}, LTR at {scale}x");
            assert_eq!(
                sample(rtl_x + mirrored, y),
                color,
                "{label}, RTL at {scale}x"
            );
            assert_ne!(sample(mirrored, y), color, "{label}, opposite LTR edge");
            assert_ne!(sample(rtl_x + x, y), color, "{label}, opposite RTL edge");
        }
    }
}
