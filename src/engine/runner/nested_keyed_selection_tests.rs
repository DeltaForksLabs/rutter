//! Eligibility must follow live keyed ancestors without building the outer source.
use super::super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::engine::widget_state::{VirtualGridState, VirtualListState};
use crate::widget::push_interactive_virtual_item_path;
use crate::{KeyedVirtualItems, VirtualItemKey, VirtualSelection, Widget};
use std::sync::LazyLock;
use taffy::prelude::{Size, Style};
use winit::dpi::PhysicalSize;
use winit::keyboard::{KeyCode, KeyLocation, ModifiersState, PhysicalKey};

const OUTER: u64 = 90;
const INNER: u64 = 71;
const LIVE_INDEX: usize = 417;
const ROW_HEIGHT: f32 = 160.0;
const VIEWPORT: PhysicalSize<u32> = PhysicalSize::new(320, 120);
static INNER_KEYS: LazyLock<[VirtualItemKey; 3]> =
    LazyLock::new(|| [1, 2, 3].map(|key| VirtualItemKey::new(key).unwrap()));

#[derive(Clone, Debug)]
enum Message {
    Multiple(Vec<usize>),
    Fallback,
}

#[derive(Clone, Copy)]
enum DisabledBoundary {
    None,
    OuterItem,
    InnerGrid,
}

struct Model {
    keys: Vec<VirtualItemKey>,
    selected: Vec<usize>,
    selection_calls: usize,
    fallback_calls: usize,
    boundary: DisabledBoundary,
}

struct NestedGridApp;

fn style(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Style::default()
    }
}

fn inner_item<'a>(index: usize) -> Option<Widget<'a, Message>> {
    Some(
        Widget::Text {
            content: format!("File {index}"),
            size: 14.0,
            color: None,
            style: Style::default(),
        }
        .enabled(index != 1),
    )
}

// Static controlled slices let function builders return widgets directly,
// without a temporary closure borrowed by AppLogic::view or leaked allocations.
fn selected_slice(mask: usize) -> &'static [usize] {
    match mask {
        0 => &[],
        1 => &[0],
        2 => &[1],
        3 => &[0, 1],
        4 => &[2],
        5 => &[0, 2],
        6 => &[1, 2],
        7 => &[0, 1, 2],
        _ => unreachable!("only three source items exist"),
    }
}

fn outer_item<'a, const MASK: usize, const BOUNDARY: usize>(
    index: usize,
) -> Option<Widget<'a, Message>> {
    assert!(
        (LIVE_INDEX..=LIVE_INDEX + 1).contains(&index),
        "only the live outer row and its buffer may be built, got {index}"
    );
    if index != LIVE_INDEX {
        return Some(Widget::Spacer {
            style: style(300.0, 120.0),
        });
    }
    let items = KeyedVirtualItems::try_new(&*INNER_KEYS, &inner_item)
        .unwrap()
        .with_selection(VirtualSelection::multiple(
            selected_slice(MASK),
            Message::Multiple,
        ));
    let grid = Widget::interactive_virtual_grid_content(
        1,
        40.0,
        items,
        |_| Message::Fallback,
        style(300.0, 120.0),
    )
    .with_id(INNER)
    .enabled(BOUNDARY != 2);
    Some(
        Widget::Container {
            child: Box::new(grid),
            style: style(300.0, 120.0),
            color: None,
            radius: 0.0,
        }
        .enabled(BOUNDARY != 1),
    )
}

fn builder<'a>(model: &Model) -> &'a dyn Fn(usize) -> Option<Widget<'a, Message>> {
    macro_rules! for_mask {
        ($mask:literal) => {
            match model.boundary {
                DisabledBoundary::None => &outer_item::<$mask, 0>,
                DisabledBoundary::OuterItem => &outer_item::<$mask, 1>,
                DisabledBoundary::InnerGrid => &outer_item::<$mask, 2>,
            }
        };
    }
    match model
        .selected
        .iter()
        .fold(0, |mask, index| mask | (1 << index))
    {
        0 => for_mask!(0),
        1 => for_mask!(1),
        2 => for_mask!(2),
        3 => for_mask!(3),
        4 => for_mask!(4),
        5 => for_mask!(5),
        6 => for_mask!(6),
        7 => for_mask!(7),
        _ => unreachable!("only three source items exist"),
    }
}

impl AppLogic for NestedGridApp {
    type State = Model;
    type Message = Message;

    fn new(_: &mut FontSystem) -> Model {
        Model {
            keys: (1..=10_000)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            selected: vec![],
            selection_calls: 0,
            fallback_calls: 0,
            boundary: DisabledBoundary::None,
        }
    }

    fn view(model: &mut Model) -> Widget<'_, Message> {
        let items = KeyedVirtualItems::try_new(&model.keys, builder(model)).unwrap();
        Widget::interactive_virtual_list_content(
            ROW_HEIGHT,
            items,
            |_| Message::Fallback,
            style(320.0, 120.0),
        )
        .with_id(OUTER)
    }

    fn update(model: &mut Model, message: Message, _: &mut arboard::Clipboard) {
        match message {
            Message::Multiple(selected) => {
                model.selection_calls += 1;
                model.selected = selected;
            }
            Message::Fallback => model.fallback_calls += 1,
        }
    }
}

fn runner() -> (RutterRunner<NestedGridApp>, u64) {
    let mut engine = RutterEngine::<NestedGridApp>::new().expect("isolated Xvfb clipboard");
    engine.window = Some(Rc::new(MemoryWindow {
        size: VIEWPORT,
        scale: 1.0,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    engine.widget_states.insert(
        OUTER,
        WidgetState::VList(VirtualListState {
            scroll_y: LIVE_INDEX as f32 * ROW_HEIGHT,
            viewport_h: 120.0,
            ..Default::default()
        }),
    );
    let mut path = Vec::new();
    push_interactive_virtual_item_path(&mut path, engine.app_state.keys[LIVE_INDEX]);
    path.push(0); // Container owns the inner grid; Disabled is path-transparent.
    let Widget::Container { child, .. } = outer_item::<0, 0>(LIVE_INDEX).unwrap() else {
        panic!("enabled fixture has a container root");
    };
    let inner_id = child.resolved_id(&path).unwrap();
    engine.widget_states.insert(
        inner_id,
        WidgetState::VGrid(VirtualGridState {
            viewport_w: 300.0,
            viewport_h: 120.0,
            ..Default::default()
        }),
    );
    let mut runner = RutterRunner::with_engine(engine);
    runner.active_window_id = Some(WindowId::from_raw(1));
    publish(&mut runner);
    assert!(
        runner
            .engine
            .runtime_caches
            .virtual_multi_selections
            .contains_key(&inner_id)
    );
    (runner, inner_id)
}

fn publish(runner: &mut RutterRunner<NestedGridApp>) {
    runner.engine.layout_dirty = true;
    runner.engine.try_ensure_layout_for_input(VIEWPORT).unwrap();
}

fn event(runner: &mut RutterRunner<NestedGridApp>, event: WindowEvent) {
    runner.window_event(&MemoryEventLoop::default(), WindowId::from_raw(1), event);
    assert!(runner.fatal_error.is_none(), "{:?}", runner.fatal_error);
}

fn pointer(runner: &mut RutterRunner<NestedGridApp>, y: f64, state: ElementState) {
    event(
        runner,
        WindowEvent::PointerButton {
            device_id: None,
            state,
            primary: true,
            position: PhysicalPosition::new(100.0, y),
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
}

fn click(runner: &mut RutterRunner<NestedGridApp>, y: f64) {
    pointer(runner, y, ElementState::Pressed);
    pointer(runner, y, ElementState::Released);
}

fn key(runner: &mut RutterRunner<NestedGridApp>, logical_key: Key) {
    event(
        runner,
        WindowEvent::KeyboardInput {
            device_id: None,
            is_synthetic: false,
            event: KeyEvent {
                physical_key: PhysicalKey::Code(KeyCode::ArrowDown),
                logical_key: logical_key.clone(),
                key_without_modifiers: logical_key,
                text: None,
                location: KeyLocation::Standard,
                state: ElementState::Pressed,
                repeat: false,
                text_with_all_modifiers: None,
            },
        },
    );
}

fn assert_bounded_outer_builds(runner: &RutterRunner<NestedGridApp>) {
    // outer_item asserts this bound on every builder invocation, including input.
    let state = runner.engine.widget_states[&OUTER].as_vlist().unwrap();
    assert_eq!(
        state.visible_range(ROW_HEIGHT, 10_000),
        (LIVE_INDEX, LIVE_INDEX + 2)
    );
}

#[test]
fn nested_keyed_drag_range_navigation_and_all_exclude_disabled_inner_items() {
    let (mut runner, inner_id) = runner();
    pointer(&mut runner, 20.0, ElementState::Pressed);
    assert_eq!(runner.virtual_multi_pointer_capture, Some(inner_id));
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            primary: true,
            position: PhysicalPosition::new(100.0, 100.0),
            source: PointerSource::Mouse,
        },
    );
    pointer(&mut runner, 100.0, ElementState::Released);
    assert_eq!(runner.engine.app_state.selected, [0, 2]);
    assert_eq!(runner.engine.app_state.selection_calls, 2);
    assert!(runner.virtual_multi_pointer_capture.is_none());
    let calls = runner.engine.app_state.selection_calls;
    click(&mut runner, 60.0);
    assert_eq!(runner.engine.app_state.selected, [0, 2]);
    assert_eq!(runner.engine.app_state.selection_calls, calls);

    click(&mut runner, 20.0);
    key(&mut runner, Key::Named(NamedKey::ArrowDown));
    assert_eq!(runner.engine.app_state.selected, [2]);
    key(&mut runner, Key::Named(NamedKey::ArrowUp));
    assert_eq!(runner.engine.app_state.selected, [0]);
    runner.engine.modifiers = ModifiersState::SHIFT.into();
    key(&mut runner, Key::Named(NamedKey::End));
    assert_eq!(runner.engine.app_state.selected, [0, 2]);

    runner.engine.modifiers = ModifiersState::empty().into();
    click(&mut runner, 20.0);
    runner.engine.modifiers = if cfg!(target_os = "macos") {
        ModifiersState::META
    } else {
        ModifiersState::CONTROL
    }
    .into();
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(runner.engine.app_state.selected, [0, 2]);
    let calls = runner.engine.app_state.selection_calls;
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(runner.engine.app_state.selection_calls, calls);
    // A fresh click rejected by the disabled inner row may select its enabled
    // containing outer row; it must never select that disabled inner item.
    assert_eq!(runner.engine.app_state.fallback_calls, 1);
    assert_bounded_outer_builds(&runner);
}

#[test]
fn nested_keyed_eligibility_respects_disabled_item_and_collection_boundaries() {
    let (mut runner, inner_id) = runner();
    for boundary in [DisabledBoundary::OuterItem, DisabledBoundary::InnerGrid] {
        runner.engine.app_state.boundary = boundary;
        // Query current view before publication to cover stale enabled runtime data.
        let widget = NestedGridApp::view(&mut runner.engine.app_state);
        for index in [0, 1, 2] {
            assert!(widget.interactive_item_disabled(
                inner_id,
                index,
                &runner.engine.widget_states
            ));
        }
        drop(widget);
        publish(&mut runner);
        assert!(
            !runner
                .engine
                .runtime_caches
                .virtual_multi_selections
                .contains_key(&inner_id)
        );
        click(&mut runner, 20.0);
        assert_eq!(runner.engine.app_state.selection_calls, 0);
    }
    assert_bounded_outer_builds(&runner);
}

#[test]
fn nested_keyed_lookup_uses_live_grid_and_carousel_windows() {
    use crate::widgets::carousel::{CarouselPosition, CarouselState};

    let keys: Vec<_> = (1..=10_000)
        .map(|key| VirtualItemKey::new(key).unwrap())
        .collect();
    let items = KeyedVirtualItems::try_new(&keys, &outer_item::<0, 0>).unwrap();
    let grid = Widget::interactive_virtual_grid_content(
        1,
        ROW_HEIGHT,
        items,
        |_| Message::Fallback,
        style(320.0, 120.0),
    )
    .with_id(OUTER);
    let carousel = Widget::interactive_carousel_view(
        items,
        |_| Message::Fallback,
        crate::CarouselConfig::uncontained(320.0).unwrap(),
        style(320.0, 120.0),
    )
    .with_id(OUTER);
    let mut path = Vec::new();
    push_interactive_virtual_item_path(&mut path, keys[LIVE_INDEX]);
    path.push(0);
    let Widget::Container { child, .. } = outer_item::<0, 0>(LIVE_INDEX).unwrap() else {
        panic!("enabled fixture has a container root");
    };
    let inner_id = child.resolved_id(&path).unwrap();
    for (widget, state) in [
        (
            grid,
            WidgetState::VGrid(VirtualGridState {
                scroll_y: LIVE_INDEX as f32 * ROW_HEIGHT,
                viewport_w: 320.0,
                viewport_h: 120.0,
                ..Default::default()
            }),
        ),
        (
            carousel,
            WidgetState::Carousel(CarouselState {
                position: CarouselPosition::exact(LIVE_INDEX),
                viewport_width: 320.0,
                ..Default::default()
            }),
        ),
    ] {
        let states = HashMap::from([(OUTER, state)]);
        assert!(!widget.interactive_item_disabled(inner_id, 0, &states));
        assert!(widget.interactive_item_disabled(inner_id, 1, &states));
        assert!(!widget.interactive_item_disabled(inner_id, 2, &states));
    }
}
