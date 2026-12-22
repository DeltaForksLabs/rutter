//! Keyed selection through real hit routing, runtime publication and runner keys.
use super::super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::{
    GridSection, GridSections, KeyedVirtualItems, VirtualItemKey, VirtualSelection, Widget,
};
use taffy::prelude::{Size, Style};
use winit::dpi::PhysicalSize;
use winit::keyboard::{KeyCode, KeyLocation, ModifiersState, PhysicalKey};

#[path = "keyed_popup_capture_tests.rs"]
mod popup_capture;

const GRID: u64 = 71;
const VIEWPORT: PhysicalSize<u32> = PhysicalSize::new(320, 400);

#[derive(Debug, Clone)]
enum Message {
    Single(usize),
    Multiple(Vec<usize>),
    Captured(String, Vec<usize>),
    Button,
}

struct Model {
    keys: Vec<VirtualItemKey>,
    sections: Vec<GridSection<'static>>,
    selected: Vec<usize>,
    multiple: bool,
    metadata: bool,
    enabled: bool,
    height: f32,
    single_calls: usize,
    multi_calls: usize,
    disabled_items: bool,
    sparse_items: bool,
    captured: bool,
    on_change: crate::ChangeCallback<Vec<usize>, Message>,
    captured_contexts: Vec<String>,
    embedded_buttons: bool,
    button_calls: usize,
    popup: u8,
}

struct GridApp;

fn item<'a>(index: usize) -> Option<Widget<'a, Message>> {
    Some(Widget::Text {
        content: format!("File {index}"),
        color: None,
        size: 14.0,
        style: Style::default(),
    })
}

fn disabled_item<'a>(index: usize) -> Option<Widget<'a, Message>> {
    item(index).map(|item| item.enabled(!matches!(index, 0 | 4 | 6 | 8)))
}

fn sparse_item<'a>(index: usize) -> Option<Widget<'a, Message>> {
    assert!(
        index < 3,
        "ordinary input must not materialize distant item {index}"
    );
    item(index).map(|item| item.enabled(index != 0))
}

fn button_item<'a>(_: usize) -> Option<Widget<'a, Message>> {
    Some(Widget::Column {
        children: vec![Widget::Button {
            text: "Open",
            on_press: Message::Button,
            style: Style {
                size: Size::from_lengths(80.0, 16.0),
                ..Style::default()
            },
            color: None,
            variant: Default::default(),
        }],
        style: Style {
            size: Size::from_percent(1.0, 1.0),
            ..Style::default()
        },
    })
}

impl AppLogic for GridApp {
    type State = Model;
    type Message = Message;

    fn new(_: &mut FontSystem) -> Model {
        let context = String::from("owned explorer callback");
        Model {
            keys: (1..=12)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            sections: vec![
                GridSection {
                    key: VirtualItemKey::new(1).unwrap(),
                    first_index: 0,
                    label: "Folders",
                },
                GridSection {
                    key: VirtualItemKey::new(2).unwrap(),
                    first_index: 5,
                    label: "Files",
                },
            ],
            selected: vec![],
            multiple: true,
            metadata: true,
            enabled: true,
            height: 400.0,
            single_calls: 0,
            multi_calls: 0,
            disabled_items: false,
            sparse_items: false,
            captured: false,
            on_change: crate::ChangeCallback::new(move |indices| {
                Message::Captured(context.clone(), indices)
            }),
            captured_contexts: vec![],
            embedded_buttons: false,
            button_calls: 0,
            popup: 0,
        }
    }

    fn view<'a>(model: &'a mut Model) -> Widget<'a, Message> {
        let build: &'a dyn Fn(usize) -> Option<Widget<'a, Message>> = if model.embedded_buttons {
            &button_item
        } else if model.sparse_items {
            &sparse_item
        } else if model.disabled_items {
            &disabled_item
        } else {
            &item
        };
        let mut items = KeyedVirtualItems::try_new(&model.keys, build).unwrap();
        if model.metadata {
            items = items
                .with_grid_sections(
                    GridSections::try_new(&model.sections, model.keys.len(), Default::default())
                        .unwrap(),
                )
                .unwrap();
        }
        if model.multiple {
            items = if model.captured {
                items.with_selection_with(&model.selected, &model.on_change)
            } else {
                items.with_selection(VirtualSelection::multiple(
                    &model.selected,
                    Message::Multiple,
                ))
            };
        }
        let grid = Widget::interactive_virtual_grid_content(
            3,
            40.0,
            items,
            Message::Single,
            Style {
                size: Size::from_lengths(320.0, model.height),
                ..Style::default()
            },
        )
        .with_id(GRID)
        .enabled(model.enabled);
        if model.popup == 0 {
            return grid;
        }
        let field_style = Style {
            size: Size::from_lengths(320.0, 40.0),
            flex_shrink: 0.0,
            ..Style::default()
        };
        let field = if model.popup == 1 {
            Widget::select(
                &["One", "Two", "Three"],
                0,
                Message::Single,
                field_style,
                "",
                "Choose",
            )
            .with_id(100)
        } else {
            Widget::combo_box(
                100,
                if model.popup == 3 {
                    "no matching entry"
                } else {
                    ""
                },
                |_| Message::Button,
                crate::combo_box::ComboBox::new(&["One", "Two", "Three"], Message::Single),
                field_style,
            )
        };
        Widget::Column {
            children: vec![field, grid],
            style: Style {
                size: Size::from_lengths(320.0, 400.0),
                flex_direction: taffy::FlexDirection::Column,
                ..Style::default()
            },
        }
    }

    fn update(model: &mut Model, message: Message, _: &mut arboard::Clipboard) {
        match message {
            Message::Button => model.button_calls += 1,
            Message::Single(index) => {
                model.single_calls += 1;
                model.selected = vec![index];
            }
            Message::Multiple(indices) => {
                model.multi_calls += 1;
                model.selected = indices;
            }
            Message::Captured(context, indices) => {
                model.captured_contexts.push(context);
                model.multi_calls += 1;
                model.selected = indices;
            }
        }
    }
}

#[test]
fn keyed_captured_rectangle_crosses_embedded_buttons_without_activating_them() {
    let mut runner = runner();
    runner.engine.app_state.embedded_buttons = true;
    publish(&mut runner);
    pointer(&mut runner, 30.0, 70.0, ElementState::Pressed);
    assert_eq!(runner.virtual_multi_pointer_capture, Some(GRID));
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            primary: true,
            source: PointerSource::Mouse,
            position: PhysicalPosition::new(150.0, 48.0),
        },
    );
    pointer(&mut runner, 150.0, 48.0, ElementState::Released);
    assert_eq!(runner.engine.app_state.selected, [0, 1]);
    assert_eq!(runner.engine.app_state.button_calls, 0);
    click(&mut runner, 150.0, 48.0);
    assert_eq!(runner.engine.app_state.button_calls, 1);
    assert_eq!(runner.engine.app_state.selected, [0, 1]);
}

#[test]
fn keyed_multi_scrollbar_drag_uses_painted_thumb_in_short_viewports() {
    for metadata in [false, true] {
        for height in [12.0, 20.0, 80.0] {
            let mut runner = runner();
            runner.engine.app_state.metadata = metadata;
            runner.engine.app_state.height = height;
            publish(&mut runner);
            let geometry = runner.engine.runtime_caches.virtual_multi_selections[&GRID]
                .geometry
                .as_ref()
                .unwrap()
                .clone();
            let (_, y, thumb) = geometry.scrollbar(0.0, height).unwrap();
            pointer(
                &mut runner,
                316.0,
                (y + thumb * 0.5) as f64,
                ElementState::Pressed,
            );
            assert_eq!(
                runner
                    .engine
                    .scroll_drag
                    .as_ref()
                    .unwrap()
                    .painted_thumb_extent,
                Some(thumb)
            );
            event(
                &mut runner,
                WindowEvent::PointerMoved {
                    device_id: None,
                    primary: true,
                    source: PointerSource::Mouse,
                    position: PhysicalPosition::new(316.0, (y + thumb * 0.5 + 1.0) as f64),
                },
            );
            let offset = runner.engine.widget_states[&GRID]
                .as_vgrid()
                .unwrap()
                .scroll_y;
            if thumb == height {
                assert_eq!(offset, 0.0);
            } else {
                assert!(offset > 0.0);
            }
            pointer(&mut runner, 316.0, 1.0, ElementState::Released);
            assert!(runner.engine.scroll_drag.is_none());
        }
    }
}

fn runner() -> RutterRunner<GridApp> {
    let mut engine = RutterEngine::<GridApp>::new().expect("isolated Xvfb clipboard");
    engine.window = Some(Rc::new(MemoryWindow {
        size: VIEWPORT,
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

fn publish(runner: &mut RutterRunner<GridApp>) {
    runner.engine.layout_dirty = true;
    runner.engine.try_ensure_layout_for_input(VIEWPORT).unwrap();
}

fn event(runner: &mut RutterRunner<GridApp>, event: WindowEvent) {
    runner.window_event(&MemoryEventLoop::default(), WindowId::from_raw(1), event);
    assert!(runner.fatal_error.is_none(), "{:?}", runner.fatal_error);
}

fn pointer(runner: &mut RutterRunner<GridApp>, x: f64, y: f64, state: ElementState) {
    event(
        runner,
        WindowEvent::PointerButton {
            device_id: None,
            state,
            primary: true,
            position: PhysicalPosition::new(x, y),
            button: ButtonSource::Mouse(MouseButton::Left),
            is_macos_activation_click: false,
        },
    );
}

fn click(runner: &mut RutterRunner<GridApp>, x: f64, y: f64) {
    pointer(runner, x, y, ElementState::Pressed);
    pointer(runner, x, y, ElementState::Released);
}

fn key(runner: &mut RutterRunner<GridApp>, logical_key: Key) {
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

fn primary() -> ModifiersState {
    if cfg!(target_os = "macos") {
        ModifiersState::META
    } else {
        ModifiersState::CONTROL
    }
}

#[test]
fn keyed_multi_mouse_toggle_shift_and_ragged_rectangle_dispatch_only_multi() {
    let mut runner = runner();
    assert!(!runner.engine.runtime_caches.vgrids.contains_key(&GRID));
    click(&mut runner, 150.0, 16.0); // Header.
    assert_eq!(runner.engine.app_state.multi_calls, 0);
    click(&mut runner, 150.0, 96.0); // Last folder, source 4 / column 1.
    assert_eq!(runner.engine.app_state.selected, [4]);
    runner.engine.modifiers = primary().into();
    click(&mut runner, 150.0, 200.0); // Second file, source 6 / column 1.
    assert_eq!(runner.engine.app_state.selected, [4, 6]);
    runner.engine.modifiers = ModifiersState::SHIFT.into();
    click(&mut runner, 30.0, 240.0); // Source 8.
    assert_eq!(runner.engine.app_state.selected, [6, 7, 8]);
    runner.engine.modifiers = ModifiersState::empty().into();
    pointer(&mut runner, 150.0, 56.0, ElementState::Pressed); // Source 1.
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            primary: true,
            position: PhysicalPosition::new(150.0, 240.0),
            source: PointerSource::Mouse,
        },
    );
    pointer(&mut runner, 150.0, 240.0, ElementState::Released);
    assert_eq!(runner.engine.app_state.selected, [1, 4, 6, 9]);
    assert_eq!(runner.engine.app_state.single_calls, 0);
    assert!(runner.virtual_multi_pointer_capture.is_none());
}

#[test]
fn keyed_multi_keyboard_uses_section_rows_ranges_pages_and_reveal() {
    let mut runner = runner();
    click(&mut runner, 150.0, 96.0); // Source 4, column 1.
    key(&mut runner, Key::Named(NamedKey::ArrowDown));
    assert_eq!(runner.engine.app_state.selected, [6]);
    runner.engine.modifiers = ModifiersState::SHIFT.into();
    key(&mut runner, Key::Named(NamedKey::ArrowDown));
    assert_eq!(runner.engine.app_state.selected, [6, 7, 8, 9]);
    runner.engine.modifiers = primary().into();
    let calls = runner.engine.app_state.multi_calls;
    key(&mut runner, Key::Named(NamedKey::ArrowLeft));
    assert_eq!(runner.engine.app_state.multi_calls, calls);
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .selected_item,
        Some(8)
    );
    key(&mut runner, Key::Character(" ".into()));
    assert_eq!(runner.engine.app_state.selected, [6, 7, 9]);
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(
        runner.engine.app_state.selected,
        (0..12).collect::<Vec<_>>()
    );
    runner.engine.modifiers = ModifiersState::empty().into();
    runner.engine.app_state.height = 80.0;
    publish(&mut runner);
    key(&mut runner, Key::Named(NamedKey::Home));
    key(&mut runner, Key::Named(NamedKey::PageDown));
    assert_eq!(runner.engine.app_state.selected, [5]); // Header distance included.
    key(&mut runner, Key::Named(NamedKey::End));
    assert_eq!(runner.engine.app_state.selected, [11]);
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .scroll_y,
        224.0
    );
    assert!(runner.scroll_virtual_multi_target(GRID, 10_000.0));
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .scroll_y,
        224.0
    );
    key(&mut runner, Key::Named(NamedKey::PageUp));
    assert_eq!(runner.engine.app_state.selected, [5]);
    runner.engine.app_state.selected = vec![2, 2, 99];
    runner.engine.app_state.keys.truncate(3);
    runner.engine.app_state.sections.truncate(1);
    publish(&mut runner);
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .selected_item,
        Some(2)
    );
    runner.engine.modifiers = primary().into();
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(runner.engine.app_state.selected, [0, 1, 2]);
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .scroll_y,
        0.0
    );
}

#[test]
fn keyed_multi_same_cell_continuation_is_clean_but_active_only_change_is_dirty() {
    let mut runner = runner();
    assert!(runner.select_virtual_multi_item(GRID, 1));
    publish(&mut runner);
    assert!(!runner.engine.layout_dirty);
    let calls = runner.engine.app_state.multi_calls;
    assert!(runner.extend_virtual_multi_pointer_selection(GRID, 1));
    assert!(!runner.engine.layout_dirty);
    assert_eq!(runner.engine.app_state.multi_calls, calls);
    runner.engine.modifiers = primary().into();
    assert!(runner.handle_virtual_multi_selection_key(
        GRID,
        &Key::Named(NamedKey::ArrowRight),
        false
    ));
    assert!(runner.engine.layout_dirty);
    assert_eq!(runner.engine.app_state.multi_calls, calls);

    runner.end_virtual_multi_pointer_selection(GRID);
    runner.engine.app_state.selected = (0..12).collect();
    publish(&mut runner);
    assert!(runner.select_virtual_multi_item(GRID, 1)); // Toggle, then additive drag restores all.
    publish(&mut runner);
    assert!(runner.extend_virtual_multi_pointer_selection(GRID, 2));
    publish(&mut runner);
    let calls = runner.engine.app_state.multi_calls;
    assert!(runner.extend_virtual_multi_pointer_selection(GRID, 5));
    assert_eq!(
        runner.engine.app_state.selected,
        (0..12).collect::<Vec<_>>()
    );
    assert_eq!(runner.engine.app_state.multi_calls, calls);
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .selected_item,
        Some(5)
    );
    assert!(
        runner.engine.layout_dirty,
        "active-only pointer movement still updates focus paint"
    );
}

#[test]
fn keyed_flat_empty_metadata_and_plain_single_keep_their_selection_semantics() {
    for metadata in [false, true] {
        for multiple in [false, true] {
            let mut runner = runner();
            runner.engine.app_state.sections.clear();
            runner.engine.app_state.metadata = metadata;
            runner.engine.app_state.multiple = multiple;
            publish(&mut runner);
            click(&mut runner, 150.0, 20.0);
            key(&mut runner, Key::Named(NamedKey::ArrowDown));
            assert_eq!(runner.engine.app_state.selected, [4]);
            assert_eq!(
                runner.engine.app_state.multi_calls,
                if multiple { 2 } else { 0 }
            );
            assert_eq!(
                runner.engine.app_state.single_calls,
                if multiple { 0 } else { 2 }
            );
            click(&mut runner, 150.0, 60.0); // Same cell: legacy single still dispatches.
            assert_eq!(
                runner.engine.app_state.multi_calls,
                if multiple { 2 } else { 0 }
            );
            assert_eq!(
                runner.engine.app_state.single_calls,
                if multiple { 0 } else { 3 }
            );
            runner.engine.app_state.enabled = false;
            publish(&mut runner);
            click(&mut runner, 150.0, 20.0);
            key(&mut runner, Key::Named(NamedKey::End));
            assert_eq!(runner.engine.app_state.selected, [4]);
            assert!(
                !runner
                    .engine
                    .runtime_caches
                    .virtual_multi_selections
                    .contains_key(&GRID)
            );
        }
    }
}

#[test]
fn keyed_multi_empty_source_has_no_selectable_headers_or_items() {
    let mut runner = runner();
    runner.engine.app_state.keys.clear();
    runner.engine.app_state.sections.clear();
    publish(&mut runner);
    click(&mut runner, 20.0, 20.0);
    runner.engine.modifiers = primary().into();
    key(&mut runner, Key::Character("a".into()));
    key(&mut runner, Key::Character(" ".into()));
    assert!(runner.engine.app_state.selected.is_empty());
    assert_eq!(runner.engine.app_state.multi_calls, 0);
    assert_eq!(runner.engine.app_state.single_calls, 0);
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .selected_item,
        None
    );
}

#[test]
fn keyed_multi_captured_callback_borrows_model_fields_and_retains_owned_context() {
    let mut runner = runner();
    runner.engine.app_state.captured = true;
    publish(&mut runner);
    let retained = runner.engine.runtime_caches.virtual_multi_selections[&GRID]
        .on_change
        .clone();
    click(&mut runner, 150.0, 56.0);
    assert_eq!(runner.engine.app_state.selected, [1]);
    assert_eq!(
        runner.engine.app_state.captured_contexts,
        ["owned explorer callback"]
    );
    let context = String::from("replacement callback");
    runner.engine.app_state.on_change =
        crate::ChangeCallback::new(move |indices| Message::Captured(context.clone(), indices));
    publish(&mut runner);
    key(&mut runner, Key::Named(NamedKey::ArrowRight));
    assert_eq!(runner.engine.app_state.selected, [2]);
    assert_eq!(
        runner.engine.app_state.captured_contexts.last().unwrap(),
        "replacement callback"
    );
    assert!(
        matches!(retained.call(vec![3]), Message::Captured(context, indices)
        if context == "owned explorer callback" && indices == [3])
    );
}

#[test]
fn keyed_multi_disabled_items_are_skipped_by_navigation_ranges_rectangles_and_all() {
    let mut runner = runner();
    runner.engine.app_state.disabled_items = true;
    publish(&mut runner);
    click(&mut runner, 150.0, 96.0); // Disabled folder 4.
    assert_eq!(runner.engine.app_state.multi_calls, 0);
    runner.focus_widget(Some(GRID));
    key(&mut runner, Key::Character(" ".into()));
    assert_eq!(
        runner.engine.app_state.selected,
        [1],
        "initial activation skips disabled item 0"
    );
    click(&mut runner, 150.0, 56.0); // Enabled folder 1.
    key(&mut runner, Key::Named(NamedKey::ArrowDown));
    assert_eq!(runner.engine.app_state.selected, [9]); // Skip disabled 4 and 6.
    runner.engine.app_state.height = 80.0;
    publish(&mut runner);
    key(&mut runner, Key::Named(NamedKey::PageUp));
    assert_eq!(runner.engine.app_state.selected, [1]); // Page lands on disabled 4, then skips up.
    key(&mut runner, Key::Named(NamedKey::PageDown));
    assert_eq!(runner.engine.app_state.selected, [9]); // Page lands on disabled 6, then skips down.
    runner.engine.app_state.height = 400.0;
    publish(&mut runner);
    key(&mut runner, Key::Named(NamedKey::Home));
    assert_eq!(runner.engine.app_state.selected, [1]); // Skip disabled first item.
    runner.engine.modifiers = ModifiersState::SHIFT.into();
    key(&mut runner, Key::Named(NamedKey::End));
    assert_eq!(runner.engine.app_state.selected, [1, 2, 3, 5, 7, 9, 10, 11]);
    runner.engine.modifiers = ModifiersState::empty().into();
    pointer(&mut runner, 150.0, 56.0, ElementState::Pressed);
    event(
        &mut runner,
        WindowEvent::PointerMoved {
            device_id: None,
            primary: true,
            position: PhysicalPosition::new(260.0, 240.0),
            source: PointerSource::Mouse,
        },
    );
    pointer(&mut runner, 260.0, 240.0, ElementState::Released);
    assert_eq!(runner.engine.app_state.selected, [1, 2, 7, 9, 10]);

    // Reconciliation preserves controlled disabled selections without a callback.
    runner.engine.app_state.selected = (0..12).collect();
    let calls = runner.engine.app_state.multi_calls;
    publish(&mut runner);
    assert_eq!(runner.engine.app_state.multi_calls, calls);
    runner.engine.modifiers = primary().into();
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(runner.engine.app_state.selected, [1, 2, 3, 5, 7, 9, 10, 11]);
    assert_eq!(runner.engine.app_state.multi_calls, calls + 1);
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(
        runner.engine.app_state.multi_calls,
        calls + 1,
        "filtering an unchanged set does not emit again"
    );

    runner.engine.app_state.selected = vec![0];
    runner
        .engine
        .virtual_multi_selection_states
        .get_mut(&GRID)
        .unwrap()
        .move_active(0, 12);
    publish(&mut runner);
    let calls = runner.engine.app_state.multi_calls;
    runner.engine.modifiers = ModifiersState::empty().into();
    key(&mut runner, Key::Character(" ".into()));
    assert_eq!(runner.engine.app_state.selected, [0]);
    assert_eq!(
        runner.engine.app_state.multi_calls, calls,
        "Space cannot activate a disabled item"
    );
    runner.engine.modifiers = primary().into();
    key(&mut runner, Key::Named(NamedKey::ArrowRight));
    assert_eq!(
        runner.engine.app_state.selected,
        [0],
        "active-only navigation preserves controlled selection"
    );
    assert_eq!(
        runner.engine.widget_states[&GRID]
            .as_vgrid()
            .unwrap()
            .selected_item,
        Some(1)
    );
    key(&mut runner, Key::Character(" ".into()));
    assert_eq!(runner.engine.app_state.selected, [1]);
}

#[test]
fn keyed_multi_unchanged_shift_range_still_excludes_configured_disabled_items() {
    let mut runner = runner();
    runner.engine.app_state.disabled_items = true;
    runner.engine.app_state.selected = vec![0, 1];
    publish(&mut runner);
    runner.focus_widget(Some(GRID));
    runner.engine.modifiers = ModifiersState::SHIFT.into();
    key(&mut runner, Key::Named(NamedKey::ArrowRight));
    assert_eq!(runner.engine.app_state.selected, [1]);
    assert_eq!(runner.engine.app_state.multi_calls, 1);
    key(&mut runner, Key::Character(" ".into()));
    assert_eq!(runner.engine.app_state.selected, [1]);
    assert_eq!(runner.engine.app_state.multi_calls, 1);
}

#[test]
fn keyed_multi_eligibility_is_lazy_for_navigation_and_same_cell_continuation() {
    let mut runner = runner();
    runner.engine.app_state.keys = (1..=10_000)
        .map(|key| VirtualItemKey::new(key).unwrap())
        .collect();
    runner.engine.app_state.sparse_items = true;
    runner.engine.app_state.height = 80.0;
    // Liveness first walks the previously published viewport, before layout
    // installs the new height. Keep that setup viewport local to the same row.
    runner
        .engine
        .widget_states
        .get_mut(&GRID)
        .unwrap()
        .as_vgrid_mut()
        .unwrap()
        .viewport_h = 80.0;
    publish(&mut runner);
    runner.focus_widget(Some(GRID));
    key(&mut runner, Key::Named(NamedKey::Home));
    assert_eq!(runner.engine.app_state.selected, [1]);
    key(&mut runner, Key::Named(NamedKey::ArrowRight));
    assert_eq!(runner.engine.app_state.selected, [2]);
    assert!(runner.select_virtual_multi_item(GRID, 1));
    publish(&mut runner);
    assert!(runner.extend_virtual_multi_pointer_selection(GRID, 1));
    assert!(!runner.engine.layout_dirty);
}
