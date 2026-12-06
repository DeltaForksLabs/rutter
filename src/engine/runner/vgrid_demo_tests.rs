//! Exercise focus transitions in the actual two-grid, scrolling demo composition.
use super::*;
use crate::Widget;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow, RasterPopup};
use std::cell::Cell;
use winit::dpi::PhysicalSize;

use super::{layout, theme_selector};
#[path = "../../../examples/widgets/vgrid_demo.rs"]
#[expect(
    dead_code,
    reason = "Tests embed the demo without its native entry point"
)]
mod vgrid_demo;
use vgrid_demo::{Msg, VGridDemo, VGridDemoState};

struct Model {
    demo: VGridDemoState,
    messages: usize,
}
struct Showcase;

impl AppLogic for Showcase {
    type State = Model;
    type Message = Msg;
    fn new(fonts: &mut FontSystem) -> Model {
        Model {
            demo: VGridDemo::new(fonts),
            messages: 0,
        }
    }
    fn view<'a>(model: &'a mut Model) -> Widget<'a, Msg> {
        VGridDemo::view(&mut model.demo)
    }
    fn update(model: &mut Model, message: Msg, clipboard: &mut arboard::Clipboard) {
        model.messages += 1;
        VGridDemo::update(&mut model.demo, message, clipboard);
    }
    fn theme_for(model: &Model) -> crate::Theme {
        VGridDemo::theme_for(&model.demo)
    }
}

fn runner(width: u32, height: u32, scale: f64, light: bool) -> RutterRunner<Showcase> {
    let mut engine = RutterEngine::<Showcase>::new().expect("isolated Xvfb clipboard");
    if light {
        engine.app_state.demo.theme = theme_selector::ExampleTheme::Light;
    }
    let size = PhysicalSize::new(
        (width as f64 * scale) as u32,
        (height as f64 * scale) as u32,
    );
    let window: Rc<dyn winit::window::Window> = Rc::new(MemoryWindow {
        size,
        scale,
        popup: false,
        popup_state: None,
        input_state: None,
    });
    engine.window = Some(window.clone());
    engine.scale_factor = scale as f32;
    engine.graphics_backend = Some(Box::new(RasterPopup {
        window,
        surface: skia_safe::surfaces::raster_n32_premul((size.width as i32, size.height as i32))
            .unwrap(),
        frames: Rc::new(Cell::new(0)),
        drops: Rc::new(Cell::new(0)),
        configure_on_frame: None,
    }));
    let mut runner = RutterRunner::with_active_test_engine(engine);
    settle(&mut runner);
    runner
}

fn settle(runner: &mut RutterRunner<Showcase>) {
    let size = runner.engine.window.as_ref().unwrap().surface_size();
    runner.engine.try_ensure_layout_for_input(size).unwrap();
    assert!(!runner.engine.pending_focus_reveal);
}

fn event(runner: &mut RutterRunner<Showcase>, event: WindowEvent) {
    runner.window_event(&MemoryEventLoop::default(), WindowId::from_raw(1), event);
    assert!(runner.fatal_error.is_none(), "{:?}", runner.fatal_error);
}

fn motion(runner: &mut RutterRunner<Showcase>, point: Point) {
    event(
        runner,
        WindowEvent::PointerMoved {
            device_id: None,
            primary: true,
            position: PhysicalPosition::new(
                point.x as f64 * runner.engine.scale_factor as f64,
                point.y as f64 * runner.engine.scale_factor as f64,
            ),
            source: PointerSource::Mouse,
        },
    );
}

fn click(runner: &mut RutterRunner<Showcase>, point: Point) {
    for state in [ElementState::Pressed, ElementState::Released] {
        event(
            runner,
            WindowEvent::PointerButton {
                device_id: None,
                primary: true,
                state,
                position: PhysicalPosition::new(
                    point.x as f64 * runner.engine.scale_factor as f64,
                    point.y as f64 * runner.engine.scale_factor as f64,
                ),
                button: ButtonSource::Mouse(MouseButton::Left),
                is_macos_activation_click: false,
            },
        );
    }
    settle(runner);
    assert!(!runner.mouse_down);
    assert!(runner.virtual_multi_pointer_capture.is_none());
    assert!(runner.engine.scroll_drag.is_none());
}

fn reach_grid(runner: &mut RutterRunner<Showcase>, id: u64) -> Point {
    let scroll = runner
        .engine
        .widget_states
        .get_mut(&layout::PAGE_SCROLL_ID)
        .unwrap()
        .as_scroll_mut()
        .unwrap();
    // Live ancestor offsets must work without a layout publication.
    scroll.scroll_by(if id == 71 { 10_000.0 } else { -10_000.0 });
    settle(runner);
    let size = runner.engine.window.as_ref().unwrap().surface_size();
    let width = size.width as f32 / runner.engine.scale_factor;
    let height = size.height as f32 / runner.engine.scale_factor;
    // At a short/narrow viewport, the trailing wrapped instructions can fill
    // the whole viewport at the page's end. Find a genuinely visible card.
    for _ in 0..64 {
        for y in (80..height as usize - 24).step_by(12) {
            let point = Point::new(width * 0.2, y as f32);
            runner.engine.last_mouse_pos = point;
            if runner
                .virtual_multi_pointer_index_at_cursor(id)
                .unwrap()
                .is_some()
            {
                return point;
            }
        }
        runner
            .engine
            .widget_states
            .get_mut(&layout::PAGE_SCROLL_ID)
            .unwrap()
            .as_scroll_mut()
            .unwrap()
            .scroll_by(if id == 71 { -48.0 } else { 48.0 });
        settle(runner);
    }
    panic!("grid {id} has no reachable card at {width}x{height}");
}

fn focus_cycle(runner: &mut RutterRunner<Showcase>, select_original: bool) -> Point {
    for id in if select_original {
        &[71, 70][..]
    } else {
        &[71][..]
    } {
        let id = *id;
        let point = reach_grid(runner, id);
        click(runner, point);
        assert_eq!(runner.engine.focused_widget_id, Some(id));
    }
    assert!(!runner.engine.app_state.demo.selected_files.is_empty());
    if select_original {
        assert!(!runner.engine.app_state.demo.selected.is_empty());
    }
    reach_grid(runner, 70)
}

fn key(runner: &mut RutterRunner<Showcase>, key: Key) {
    use winit::keyboard::{KeyCode, KeyLocation, PhysicalKey};
    event(
        runner,
        WindowEvent::KeyboardInput {
            device_id: None,
            is_synthetic: false,
            event: KeyEvent {
                physical_key: PhysicalKey::Code(KeyCode::KeyA),
                logical_key: key.clone(),
                key_without_modifiers: key,
                text: None,
                location: KeyLocation::Standard,
                state: ElementState::Pressed,
                repeat: false,
                text_with_all_modifiers: None,
            },
        },
    );
    settle(runner);
}

#[test]
fn actual_vgrid_explorer_mouse_and_keyboard_selection_remain_independent() {
    let mut runner = runner(800, 720, 1.0, false);
    let point = reach_grid(&mut runner, 71);
    click(&mut runner, point);
    assert_eq!(runner.engine.app_state.demo.selected_files.len(), 1);
    key(&mut runner, Key::Named(NamedKey::Home));
    runner.engine.modifiers = winit::keyboard::ModifiersState::SHIFT.into();
    key(&mut runner, Key::Named(NamedKey::ArrowDown));
    assert_eq!(runner.engine.app_state.demo.selected_files, [0, 1, 2, 3]);
    runner.engine.modifiers = if cfg!(target_os = "macos") {
        winit::keyboard::ModifiersState::META
    } else {
        winit::keyboard::ModifiersState::CONTROL
    }
    .into();
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(
        runner.engine.app_state.demo.selected_files,
        (0..120).collect::<Vec<_>>()
    );
    assert!(runner.engine.app_state.demo.selected.is_empty());
    runner.engine.modifiers = winit::keyboard::ModifiersState::empty().into();
    let point = reach_grid(&mut runner, 70);
    click(&mut runner, point);
    assert_eq!(runner.engine.app_state.demo.selected.len(), 1);
    assert_eq!(runner.engine.app_state.demo.selected_files.len(), 120);
}

fn focus_preceding_toggle(runner: &mut RutterRunner<Showcase>) -> u64 {
    runner.engine.modifiers = winit::keyboard::ModifiersState::SHIFT.into();
    key(runner, Key::Named(NamedKey::Tab));
    runner.engine.modifiers = winit::keyboard::ModifiersState::empty().into();
    runner.engine.focused_widget_id.expect("toggle has focus")
}

#[test]
fn actual_vgrid_toggle_blocks_selection_and_keeps_the_grid_reenableable() {
    let mut runner = runner(320, 420, 1.5, true);
    let point = reach_grid(&mut runner, 70);
    click(&mut runner, point);
    let selected = runner.engine.app_state.demo.selected.clone();
    assert!(!selected.is_empty());

    let toggle = focus_preceding_toggle(&mut runner);
    key(&mut runner, Key::Character(" ".into()));
    assert!(!runner.engine.runtime_caches.focus_order.contains(&70));
    assert!(runner.engine.runtime_caches.focus_order.contains(&71));
    assert_eq!(runner.engine.focused_widget_id, Some(toggle));
    let messages = runner.engine.app_state.messages;
    click(&mut runner, point);
    assert_eq!(runner.engine.app_state.messages, messages);
    assert_eq!(runner.engine.app_state.demo.selected, selected);

    runner.focus_widget(Some(toggle));
    key(&mut runner, Key::Character(" ".into()));
    let point = reach_grid(&mut runner, 70);
    click(&mut runner, point);
    assert_eq!(runner.engine.focused_widget_id, Some(70));
}

#[test]
fn actual_vgrid_first_folder_toggle_excludes_only_that_item_from_select_all() {
    let mut runner = runner(800, 720, 1.0, false);
    let point = reach_grid(&mut runner, 71);
    click(&mut runner, point);
    focus_preceding_toggle(&mut runner);
    key(&mut runner, Key::Character(" ".into()));
    key(&mut runner, Key::Named(NamedKey::Tab));
    assert_eq!(runner.engine.focused_widget_id, Some(71));
    runner.engine.modifiers = if cfg!(target_os = "macos") {
        winit::keyboard::ModifiersState::META
    } else {
        winit::keyboard::ModifiersState::CONTROL
    }
    .into();
    key(&mut runner, Key::Character("a".into()));
    assert_eq!(
        runner.engine.app_state.demo.selected_files,
        (1..120).collect::<Vec<_>>()
    );
}

#[test]
fn actual_vgrid_cancels_mouse_selection_when_release_cannot_arrive() {
    for id in [70, 71] {
        for lost_focus in [false, true] {
            let mut runner = runner(800, 720, 1.0, false);
            let point = reach_grid(&mut runner, id);
            event(
                &mut runner,
                WindowEvent::PointerButton {
                    device_id: None,
                    primary: true,
                    state: ElementState::Pressed,
                    position: PhysicalPosition::new(point.x as f64, point.y as f64),
                    button: ButtonSource::Mouse(MouseButton::Left),
                    is_macos_activation_click: false,
                },
            );
            assert_eq!(runner.virtual_multi_pointer_capture, Some(id));
            event(
                &mut runner,
                if lost_focus {
                    WindowEvent::Focused(false)
                } else {
                    WindowEvent::PointerLeft {
                        device_id: None,
                        kind: PointerKind::Mouse,
                        primary: true,
                        position: None,
                    }
                },
            );
            settle(&mut runner);
            assert!(runner.virtual_multi_pointer_capture.is_none());
            assert!(runner.engine.scroll_drag.is_none());
            assert!(!runner.mouse_down);
            let messages = runner.engine.app_state.messages;
            motion(&mut runner, Point::new(point.x, point.y + 72.0));
            assert_eq!(runner.engine.app_state.messages, messages);
        }
    }
}

#[test]
fn actual_vgrid_released_motion_after_section_focus_does_no_layout_work() {
    for (width, height) in [(320, 360), (800, 720)] {
        for scale in [1.0, 1.5, 2.0] {
            for light in [false, true] {
                let mut runner = runner(width, height, scale, light);
                for select_original in [false, true, false, true] {
                    let point = focus_cycle(&mut runner, select_original);
                    assert_eq!(
                        runner.engine.focused_widget_id,
                        Some(if select_original { 70 } else { 71 })
                    );
                    let revision = runner.engine.layout_revision;
                    let messages = runner.engine.app_state.messages;
                    let work = super::super::scroll_runtime::geometry_work();
                    let fonts = crate::render::RichTextRenderer::construction_count();
                    for delta in 0..24 {
                        motion(
                            &mut runner,
                            Point::new(point.x + delta as f32 * 0.5, point.y),
                        );
                        runner.about_to_wait(&MemoryEventLoop::default());
                    }
                    assert_eq!(
                        super::super::scroll_runtime::geometry_work(),
                        work,
                        "released mouse motion must not rebuild keyed geometry"
                    );
                    assert_eq!(crate::render::RichTextRenderer::construction_count(), fonts);
                    assert_eq!(runner.engine.app_state.messages, messages);
                    assert_eq!(runner.engine.layout_revision, revision);
                    assert!(!runner.engine.layout_dirty);
                    assert!(!runner.engine.pending_focus_reveal);
                    // Rendering is deliberately tested separately from event intake.
                    event(&mut runner, WindowEvent::RedrawRequested);
                }
            }
        }
    }
}

#[test]
#[ignore = "Opt-in wall-clock profile of the actual demo; no machine-dependent limits"]
fn actual_vgrid_focus_motion_profile() {
    for trial in 0..3 {
        let mut runner = runner(800, 720, 1.0, false);
        let section = reach_grid(&mut runner, 71);
        click(&mut runner, section);
        let point = reach_grid(&mut runner, 70);
        click(&mut runner, point);
        eprintln!(
            "actual-vgrid focus targets after page end/start: section={section:?} original={point:?}"
        );
        event(&mut runner, WindowEvent::RedrawRequested);
        let before = super::super::scroll_runtime::geometry_work();
        let start = Instant::now();
        for delta in 0..120 {
            motion(
                &mut runner,
                Point::new(point.x + (delta % 30) as f32, point.y),
            );
            runner.about_to_wait(&MemoryEventLoop::default());
        }
        let elapsed = start.elapsed();
        let after = super::super::scroll_runtime::geometry_work();
        let start = Instant::now();
        for _ in 0..8 {
            event(&mut runner, WindowEvent::RedrawRequested);
        }
        eprintln!(
            "actual-vgrid trial={trial} released_motions=120 motion_wait_ms={:.3} geometry_passes={} item_layouts={} redraws=8 redraw_ms={:.3}",
            elapsed.as_secs_f64() * 1000.0,
            after.0 - before.0,
            after.1 - before.1,
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
}
