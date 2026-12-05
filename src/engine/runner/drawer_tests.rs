use super::*;
use crate::engine::test_surface::{MemoryEventLoop, MemoryWindow};
use crate::{
    DrawerDismissReason, DrawerEvent, DrawerOptions, DrawerSide, DrawerSnapPoints, Widget,
};
use taffy::prelude::{Dimension, FlexDirection, Size, Style};
use winit::dpi::PhysicalSize;
use winit::event::TouchPhase;

const SNAPS: &[f32] = &[0.25, 0.55, 0.85];

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Msg {
    Button(u64),
    Drawer(u64, DrawerEvent),
}

struct Model {
    side: DrawerSide,
    extent: f32,
    floating: bool,
    modal: bool,
    trap: bool,
    dismiss: bool,
    open: bool,
    nested: bool,
    snap: Option<usize>,
    select: bool,
    accepted: bool,
    messages: Vec<Msg>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            side: DrawerSide::Bottom,
            extent: 0.5,
            floating: false,
            modal: false,
            trap: false,
            dismiss: true,
            open: true,
            nested: false,
            snap: None,
            select: false,
            accepted: true,
            messages: Vec::new(),
        }
    }
}

struct DrawerApp<const RTL: bool>;

fn column<'a>(children: Vec<Widget<'a, Msg>>, style: Style) -> Widget<'a, Msg> {
    Widget::Column { children, style }
}

fn height(height: f32) -> Style {
    Style {
        size: Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(height),
        },
        flex_shrink: 0.0,
        ..Style::default()
    }
}

fn fill() -> Style {
    Style {
        size: Size {
            width: Dimension::percent(1.0),
            height: Dimension::percent(1.0),
        },
        flex_direction: FlexDirection::Column,
        ..Style::default()
    }
}

fn button<'a>(id: u64) -> Widget<'a, Msg> {
    Widget::Button {
        text: "Open settings · القاهرة",
        on_press: Msg::Button(id),
        style: height(36.0),
        color: None,
        variant: Default::default(),
    }
}

impl<const RTL: bool> AppLogic for DrawerApp<RTL> {
    type State = Model;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Model {
        Model::default()
    }

    fn locale() -> crate::Locale {
        crate::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }

    fn view(model: &mut Model) -> Widget<'_, Msg> {
        let mut children = vec![button(21), button(22)];
        if model.select {
            children.push(
                Widget::select(
                    &["First", "Second"],
                    0,
                    |_| Msg::Button(24),
                    height(40.0),
                    "",
                    "",
                )
                .with_id(24),
            );
        }
        children.push(
            Widget::drawer(
                "Nested settings",
                model.nested,
                DrawerOptions {
                    side: DrawerSide::Right,
                    extent: 0.5,
                    modal: true,
                    ..Default::default()
                },
                button(31),
                |event| Msg::Drawer(30, event),
            )
            .with_id(30),
        );
        column(
            vec![
                Widget::scroll_view(
                    column(
                        vec![
                            button(11),
                            Widget::Spacer {
                                style: height(900.0),
                            },
                        ],
                        Style::default(),
                    ),
                    fill(),
                )
                .with_id(10),
                Widget::drawer(
                    "Settings",
                    model.open,
                    DrawerOptions {
                        side: model.side,
                        extent: model.extent,
                        floating: model.floating,
                        modal: model.modal,
                        trap_focus: model.trap,
                        dismiss_on_pointer: model.dismiss,
                        snap_points: model
                            .snap
                            .map(|index| DrawerSnapPoints::new(SNAPS, index).unwrap()),
                        ..Default::default()
                    },
                    column(children, fill()),
                    |event| Msg::Drawer(20, event),
                )
                .with_id(20),
            ],
            fill(),
        )
    }

    fn update(model: &mut Model, message: Msg, _: &mut arboard::Clipboard) {
        model.messages.push(message);
        if model.accepted {
            match message {
                Msg::Drawer(20, DrawerEvent::Dismiss(_)) => model.open = false,
                Msg::Drawer(30, DrawerEvent::Dismiss(_)) => model.nested = false,
                Msg::Drawer(20, DrawerEvent::SnapTo(index)) => model.snap = Some(index),
                _ => {}
            }
        }
    }
}

fn runner<const RTL: bool>(
    model: Model,
    size: (u32, u32),
    scale: f64,
) -> RutterRunner<DrawerApp<RTL>> {
    let mut engine = RutterEngine::<DrawerApp<RTL>>::new().unwrap();
    engine.app_state = model;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new(
            (size.0 as f64 * scale) as u32,
            (size.1 as f64 * scale) as u32,
        ),
        scale,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    engine.scale_factor = scale as f32;
    let mut runner = RutterRunner::with_active_test_engine(engine);
    publish(&mut runner);
    runner
}

fn publish<const RTL: bool>(runner: &mut RutterRunner<DrawerApp<RTL>>) {
    runner.refresh_layout_before_keyboard_input().unwrap();
    assert!(runner.fatal_error.is_none());
}

fn event<const RTL: bool>(runner: &mut RutterRunner<DrawerApp<RTL>>, event: WindowEvent) {
    runner.window_event(&MemoryEventLoop::default(), WindowId::from_raw(1), event);
    publish(runner);
}

fn pointer<const RTL: bool>(
    runner: &mut RutterRunner<DrawerApp<RTL>>,
    point: (f64, f64),
    state: ElementState,
) {
    let scale = f64::from(runner.engine.scale_factor);
    event(
        runner,
        WindowEvent::PointerButton {
            device_id: None,
            primary: true,
            position: PhysicalPosition::new(point.0 * scale, point.1 * scale),
            button: ButtonSource::Mouse(MouseButton::Left),
            state,
            is_macos_activation_click: false,
        },
    );
}

fn click<const RTL: bool>(runner: &mut RutterRunner<DrawerApp<RTL>>, point: (f64, f64)) {
    pointer(runner, point, ElementState::Pressed);
    pointer(runner, point, ElementState::Released);
}

fn move_pointer<const RTL: bool>(
    runner: &mut RutterRunner<DrawerApp<RTL>>,
    point: (f64, f64),
    source: PointerSource,
) {
    let scale = f64::from(runner.engine.scale_factor);
    event(
        runner,
        WindowEvent::PointerMoved {
            device_id: None,
            position: PhysicalPosition::new(point.0 * scale, point.1 * scale),
            primary: matches!(source, PointerSource::Mouse),
            source,
        },
    );
}

fn preview_panel<const RTL: bool>(
    runner: &mut RutterRunner<DrawerApp<RTL>>,
) -> Option<crate::widget::drawer::DrawerPanel> {
    let engine = &mut runner.engine;
    let frame = engine.runtime_caches.drawer_frame(20)?;
    engine.prepare_drawer_preview(engine.window.as_ref()?.surface_size())?;
    let preview = engine.drawer_capture.as_ref()?.preview_tree()?;
    crate::widget::drawer::DrawerPanel::get(
        preview,
        frame.host_node,
        Point::new(frame.host.left, frame.host.top),
    )
}

fn key<const RTL: bool>(runner: &mut RutterRunner<DrawerApp<RTL>>, named: NamedKey) {
    runner.handle_key(&Key::Named(named), false);
    publish(runner);
}

fn button_id<const RTL: bool>(runner: &RutterRunner<DrawerApp<RTL>>, button: u64) -> Option<u64> {
    runner
        .engine
        .runtime_caches
        .buttons
        .iter()
        .find_map(|(&id, msg)| (*msg == Msg::Button(button)).then_some(id))
}

#[test]
fn drawer_physical_edges_leave_background_in_flow_in_ltr_and_rtl() {
    fn check<const RTL: bool>() {
        for (size, scale) in [((320, 120), 1.0), ((800, 360), 1.5), ((320, 120), 2.0)] {
            let (w, h) = (size.0 as f32, size.1 as f32);
            let mut runner = runner::<RTL>(Model::default(), size, scale);
            for (side, expected) in [
                (DrawerSide::Left, SkiaRect::from_xywh(0.0, 0.0, w / 2.0, h)),
                (
                    DrawerSide::Right,
                    SkiaRect::from_xywh(w / 2.0, 0.0, w / 2.0, h),
                ),
                (DrawerSide::Top, SkiaRect::from_xywh(0.0, 0.0, w, h / 2.0)),
                (
                    DrawerSide::Bottom,
                    SkiaRect::from_xywh(0.0, h / 2.0, w, h / 2.0),
                ),
            ] {
                runner.engine.app_state.side = side;
                runner.engine.layout_dirty = true;
                publish(&mut runner);
                let frame = runner.engine.runtime_caches.drawer_frame(20).unwrap();
                assert_eq!(frame.panel, expected, "{side:?}, RTL={RTL}");
                let background = runner
                    .engine
                    .taffy
                    .child_at_index(runner.engine.last_root_node, 0)
                    .unwrap();
                let background = runner.engine.taffy.layout(background).unwrap();
                assert_eq!(
                    (
                        background.location.x,
                        background.location.y,
                        background.size.width,
                        background.size.height
                    ),
                    (0.0, 0.0, w, h)
                );
            }
        }
    }
    check::<false>();
    check::<true>();
}

#[test]
fn drawer_floating_edges_preserve_extent_and_respect_small_hosts_in_rtl_and_ltr() {
    fn check<const RTL: bool>() {
        for ((w, h), scale) in [((320, 240), 1.5), ((800, 360), 2.0), ((40, 40), 1.0)] {
            let mut runner = runner::<RTL>(
                Model {
                    floating: true,
                    ..Default::default()
                },
                (w, h),
                scale,
            );
            let (w, h) = (w as f32, h as f32);
            for extent in [0.5_f32, 1.0] {
                let fraction = extent.min(0.95);
                for (side, x, y, width, height) in [
                    (
                        DrawerSide::Left,
                        w * 0.025,
                        h * 0.025,
                        w * fraction,
                        h * 0.95,
                    ),
                    (
                        DrawerSide::Right,
                        w * (0.975 - fraction),
                        h * 0.025,
                        w * fraction,
                        h * 0.95,
                    ),
                    (
                        DrawerSide::Top,
                        w * 0.025,
                        h * 0.025,
                        w * 0.95,
                        h * fraction,
                    ),
                    (
                        DrawerSide::Bottom,
                        w * 0.025,
                        h * (0.975 - fraction),
                        w * 0.95,
                        h * fraction,
                    ),
                ] {
                    runner.engine.app_state.side = side;
                    runner.engine.app_state.extent = extent;
                    runner.engine.layout_dirty = true;
                    publish(&mut runner);
                    let frame = runner.engine.runtime_caches.drawer_frame(20).unwrap();
                    assert_eq!(frame.host, SkiaRect::from_xywh(0.0, 0.0, w, h));
                    for (actual, expected) in [
                        (frame.panel.left, x),
                        (frame.panel.top, y),
                        (frame.panel.width(), width),
                        (frame.panel.height(), height),
                    ] {
                        assert!(
                            (actual - expected).abs() <= 1.0,
                            "{side:?}, RTL={RTL}, {actual} != {expected}"
                        );
                    }
                    assert!(frame.panel.left > 0.0 && frame.panel.top > 0.0);
                    assert!(frame.panel.right < w && frame.panel.bottom < h);
                }
            }
        }
    }
    check::<false>();
    check::<true>();
}

#[test]
fn drawer_floating_gap_routes_pointer_and_wheel_like_backdrop() {
    for modal in [true, false] {
        let mut runner = runner::<false>(
            Model {
                side: DrawerSide::Left,
                floating: true,
                modal,
                accepted: false,
                ..Default::default()
            },
            (320, 240),
            1.5,
        );
        let point = (4.0, 16.0); // Between the attached edge and the panel, over button 11.
        click(&mut runner, point);
        let dismissal = Msg::Drawer(20, DrawerEvent::Dismiss(DrawerDismissReason::OutsidePress));
        let expected = if modal {
            vec![dismissal]
        } else {
            vec![Msg::Button(11), dismissal]
        };
        assert_eq!(runner.engine.app_state.messages, expected);
        runner.update_cursor_position(PhysicalPosition::new(point.0 * 1.5, point.1 * 1.5));
        event(
            &mut runner,
            WindowEvent::MouseWheel {
                device_id: None,
                delta: MouseScrollDelta::LineDelta(0.0, -1.0),
                phase: TouchPhase::Moved,
            },
        );
        assert_eq!(
            runner.engine.widget_states[&10]
                .as_scroll()
                .unwrap()
                .offset_y,
            if modal { 0.0 } else { 40.0 }
        );
    }
}

#[test]
fn drawer_floating_preview_tracks_the_handle_and_keeps_the_edge_gap_at_the_cap() {
    let mut runner = runner::<true>(
        Model {
            floating: true,
            snap: Some(1),
            ..Default::default()
        },
        (320, 240),
        2.0,
    );
    let base = runner.engine.runtime_caches.drawer_frame(20).unwrap();
    let start = base.handle.unwrap().center();
    let start = (f64::from(start.x), f64::from(start.y));
    pointer(&mut runner, start, ElementState::Pressed);
    move_pointer(&mut runner, (start.0, start.1 - 30.0), PointerSource::Mouse);
    let preview = preview_panel(&mut runner).unwrap().rect;
    assert_eq!(preview.top, base.panel.top - 30.0);
    assert_eq!(
        (preview.left, preview.right, preview.bottom),
        (8.0, 312.0, 234.0)
    );
    move_pointer(&mut runner, (start.0, 1.0), PointerSource::Mouse);
    assert_eq!(preview_panel(&mut runner).unwrap().rect.top, 6.0);
    assert_eq!(runner.engine.runtime_caches.drawer_frame(20), Some(base));
    assert!(runner.engine.app_state.messages.is_empty());
    pointer(&mut runner, (start.0, 1.0), ElementState::Released);
    assert_eq!(
        runner.engine.app_state.messages,
        [Msg::Drawer(20, DrawerEvent::SnapTo(2))]
    );
    assert_eq!(
        runner
            .engine
            .runtime_caches
            .drawer_frame(20)
            .unwrap()
            .panel
            .height(),
        204.0
    );
}

#[test]
fn drawer_trap_only_passes_outside_press_and_wheel_but_not_keyboard_focus() {
    let mut runner = runner::<false>(
        Model {
            trap: true,
            dismiss: false,
            ..Default::default()
        },
        (320, 240),
        1.5,
    );
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 21));
    click(&mut runner, (65.0, 16.0));
    assert_eq!(runner.engine.app_state.messages, [Msg::Button(11)]);
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 21));
    key(&mut runner, NamedKey::Tab);
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 22));
    key(&mut runner, NamedKey::Tab);
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 21));
    event(
        &mut runner,
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::LineDelta(0.0, -1.0),
            phase: TouchPhase::Moved,
        },
    );
    assert_eq!(
        runner.engine.widget_states[&10]
            .as_scroll()
            .unwrap()
            .offset_y,
        40.0
    );
    // A blank panel blocks wheel routing through to the background.
    runner.update_cursor_position(PhysicalPosition::new(160.0 * 1.5, 235.0 * 1.5));
    event(
        &mut runner,
        WindowEvent::MouseWheel {
            device_id: None,
            delta: MouseScrollDelta::LineDelta(0.0, -1.0),
            phase: TouchPhase::Moved,
        },
    );
    assert_eq!(
        runner.engine.widget_states[&10]
            .as_scroll()
            .unwrap()
            .offset_y,
        40.0
    );
    key(&mut runner, NamedKey::Escape);
    assert_eq!(
        runner.engine.app_state.messages.last(),
        Some(&Msg::Drawer(
            20,
            DrawerEvent::Dismiss(DrawerDismissReason::Escape)
        ))
    );
}

#[test]
fn drawer_modal_consumes_backdrop_newest_nested_drawer_dismisses_first() {
    let mut runner = runner::<false>(
        Model {
            modal: true,
            nested: true,
            ..Default::default()
        },
        (320, 280),
        1.0,
    );
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 31));
    assert_eq!(
        runner.engine.runtime_caches.drawer_frame(30).unwrap().host,
        SkiaRect::from_xywh(0.0, 164.0, 320.0, 116.0)
    );
    click(&mut runner, (50.0, 16.0));
    assert!(runner.engine.app_state.messages.is_empty());
    click(&mut runner, (50.0, 178.0));
    assert_eq!(
        runner.engine.app_state.messages,
        [Msg::Drawer(
            30,
            DrawerEvent::Dismiss(DrawerDismissReason::OutsidePress)
        )]
    );
    assert!(runner.engine.app_state.open);
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 21));
    runner.engine.app_state.nested = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    key(&mut runner, NamedKey::Escape);
    key(&mut runner, NamedKey::Escape);
    assert_eq!(
        runner.engine.app_state.messages[1..],
        [
            Msg::Drawer(30, DrawerEvent::Dismiss(DrawerDismissReason::Escape)),
            Msg::Drawer(20, DrawerEvent::Dismiss(DrawerDismissReason::Escape)),
        ]
    );
}

#[test]
fn drawer_nonmodal_outside_press_reports_background_before_dismiss_and_remains_controlled() {
    let mut runner = runner::<false>(
        Model {
            accepted: false,
            ..Default::default()
        },
        (320, 240),
        1.0,
    );
    click(&mut runner, (50.0, 16.0));
    assert_eq!(runner.engine.focused_widget_id, button_id(&runner, 11));
    assert_eq!(
        runner.engine.app_state.messages,
        [
            Msg::Button(11),
            Msg::Drawer(20, DrawerEvent::Dismiss(DrawerDismissReason::OutsidePress))
        ]
    );
    assert!(runner.engine.runtime_caches.drawer_frame(20).is_some());
}

#[test]
fn drawer_swipe_snaps_on_release_and_drops_stale_capture() {
    let mut runner = runner::<true>(
        Model {
            snap: Some(1),
            dismiss: false,
            ..Default::default()
        },
        (320, 240),
        2.0,
    );
    pointer(&mut runner, (160.0, 118.0), ElementState::Pressed);
    let base = runner.engine.runtime_caches.drawer_frame(20).unwrap();
    move_pointer(&mut runner, (160.0, 112.0), PointerSource::Mouse);
    assert!(preview_panel(&mut runner).is_none(), "below slop");
    move_pointer(&mut runner, (220.0, 80.0), PointerSource::Mouse);
    assert!(preview_panel(&mut runner).is_none(), "cross-axis movement");
    move_pointer(&mut runner, (160.0, 83.0), PointerSource::Mouse);
    assert_eq!(
        preview_panel(&mut runner).unwrap().rect.top,
        base.panel.top - 35.0
    );
    assert_eq!(runner.engine.runtime_caches.drawer_frame(20), Some(base));
    assert_eq!(runner.engine.app_state.snap, Some(1));
    assert!(runner.engine.app_state.messages.is_empty());
    pointer(&mut runner, (160.0, 45.0), ElementState::Released);
    assert_eq!(
        runner.engine.app_state.messages,
        [Msg::Drawer(20, DrawerEvent::SnapTo(2))]
    );
    assert_eq!(
        runner
            .engine
            .runtime_caches
            .drawer_frame(20)
            .unwrap()
            .panel
            .height(),
        204.0
    );
    pointer(&mut runner, (160.0, 45.0), ElementState::Pressed);
    move_pointer(&mut runner, (160.0, 165.0), PointerSource::Mouse);
    assert!(preview_panel(&mut runner).is_some());
    runner.engine.app_state.open = false;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    runner.engine.app_state.open = true;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert!(preview_panel(&mut runner).is_none());
    pointer(&mut runner, (160.0, 236.0), ElementState::Released);
    assert_eq!(runner.engine.app_state.messages.len(), 1);
    pointer(&mut runner, (160.0, 45.0), ElementState::Pressed);
    pointer(&mut runner, (160.0, 186.0), ElementState::Released);
    assert_eq!(
        runner.engine.app_state.messages.last(),
        Some(&Msg::Drawer(20, DrawerEvent::SnapTo(0)))
    );
    pointer(&mut runner, (160.0, 186.0), ElementState::Pressed);
    pointer(&mut runner, (160.0, 235.0), ElementState::Released);
    assert_eq!(
        runner.engine.app_state.messages.last(),
        Some(&Msg::Drawer(
            20,
            DrawerEvent::Dismiss(DrawerDismissReason::Swipe)
        ))
    );
}

#[test]
fn drawer_swipe_preview_paints_and_focus_loss_restores_the_panel() {
    use crate::engine::test_surface::RasterPopup;

    let mut runner = runner::<false>(
        Model {
            modal: true,
            ..Default::default()
        },
        (320, 120),
        1.0,
    );
    let mut surface = skia_safe::surfaces::raster_n32_premul((320, 120)).unwrap();
    runner.engine.graphics_backend = Some(Box::new(RasterPopup {
        window: runner.engine.window.as_ref().unwrap().clone(),
        surface: surface.clone(),
        frames: Rc::default(),
        drops: Rc::default(),
        configure_on_frame: None,
    }));
    let focus = runner.engine.focused_widget_id;
    event(&mut runner, WindowEvent::RedrawRequested);
    let backdrop_pixel = surface.peek_pixels().unwrap().get_color((100, 40));

    pointer(&mut runner, (160.0, 65.0), ElementState::Pressed);
    move_pointer(&mut runner, (160.0, 115.0), PointerSource::Mouse);
    let preview = preview_panel(&mut runner).unwrap();
    assert_eq!(preview.rect.bottom, 120.0);
    assert_eq!(preview.body.height(), 1.0);
    move_pointer(&mut runner, (160.0, 35.0), PointerSource::Mouse);
    event(&mut runner, WindowEvent::RedrawRequested);
    assert_eq!(
        surface.peek_pixels().unwrap().get_color((100, 40)),
        DrawerApp::<false>::theme_for(&runner.engine.app_state).surface
    );
    assert!(runner.engine.app_state.messages.is_empty());

    event(&mut runner, WindowEvent::Focused(false));
    event(&mut runner, WindowEvent::RedrawRequested);
    assert_eq!(
        surface.peek_pixels().unwrap().get_color((100, 40)),
        backdrop_pixel
    );
    assert_eq!(runner.engine.focused_widget_id, focus);
    pointer(&mut runner, (160.0, 115.0), ElementState::Released);
    assert!(runner.engine.app_state.open);
    assert!(runner.engine.app_state.messages.is_empty());
}

#[test]
fn drawer_drag_reuses_layout_until_the_base_is_republished() {
    let mut runner = runner::<false>(Model::default(), (320, 240), 1.0);
    let reflows = |runner: &RutterRunner<DrawerApp<false>>| {
        runner
            .engine
            .drawer_capture
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .unwrap()
            .reflows
    };
    pointer(&mut runner, (160.0, 130.0), ElementState::Pressed);
    move_pointer(&mut runner, (160.0, 100.0), PointerSource::Mouse);
    let first = preview_panel(&mut runner).unwrap().rect;
    assert_eq!(reflows(&runner), 1);
    assert_eq!(preview_panel(&mut runner).unwrap().rect, first);
    assert_eq!(reflows(&runner), 1, "unchanged redraw needs no reflow");

    move_pointer(&mut runner, (160.0, 80.0), PointerSource::Mouse);
    let second = preview_panel(&mut runner).unwrap().rect;
    assert_eq!(second.top, first.top - 20.0);
    assert_eq!(
        reflows(&runner),
        2,
        "changed extent reuses the scratch tree"
    );

    runner.engine.layout_dirty = true;
    publish(&mut runner);
    assert_eq!(preview_panel(&mut runner).unwrap().rect, second);
    assert_eq!(reflows(&runner), 1, "a new base needs a fresh scratch tree");
    assert!(runner.engine.app_state.messages.is_empty());
}

#[test]
fn drawer_escape_gives_open_select_priority() {
    let mut runner = runner::<false>(
        Model {
            modal: true,
            select: true,
            ..Default::default()
        },
        (320, 340),
        1.0,
    );
    click(&mut runner, (120.0, 284.0));
    assert!(
        runner.engine.widget_states[&24]
            .as_select()
            .unwrap()
            .is_open
    );
    key(&mut runner, NamedKey::Escape);
    assert!(runner.engine.app_state.open);
    assert!(
        !runner.engine.widget_states[&24]
            .as_select()
            .unwrap()
            .is_open
    );
    key(&mut runner, NamedKey::Escape);
    assert!(!runner.engine.app_state.open);
}

#[test]
fn drawer_touch_closing_swipe_requires_the_original_pointer() {
    let mut runner = runner::<true>(
        Model {
            side: DrawerSide::Right,
            ..Default::default()
        },
        (320, 240),
        1.5,
    );
    let touch = |finger, x, state| WindowEvent::PointerButton {
        device_id: None,
        primary: finger == 1,
        position: PhysicalPosition::new(x, 140.0),
        button: ButtonSource::Touch {
            finger_id: winit::event::FingerId::from_raw(finger),
            force: None,
        },
        state,
        is_macos_activation_click: false,
    };
    let touch_source = |finger| PointerSource::Touch {
        finger_id: winit::event::FingerId::from_raw(finger),
        force: None,
    };
    event(&mut runner, touch(1, 250.0, ElementState::Pressed));
    move_pointer(&mut runner, (280.0, 140.0 / 1.5), touch_source(2));
    assert!(preview_panel(&mut runner).is_none());
    move_pointer(&mut runner, (210.0, 140.0 / 1.5), touch_source(1));
    assert_eq!(preview_panel(&mut runner).unwrap().rect.left.round(), 203.0);
    click(&mut runner, (50.0, 16.0));
    event(&mut runner, touch(2, 430.0, ElementState::Released));
    assert!(runner.engine.app_state.messages.is_empty());
    event(&mut runner, touch(1, 430.0, ElementState::Released));
    assert_eq!(
        runner.engine.app_state.messages,
        [Msg::Drawer(
            20,
            DrawerEvent::Dismiss(DrawerDismissReason::Swipe)
        )]
    );
}

#[test]
fn drawer_snap_validation_rejects_invalid_fractions_and_indices() {
    for points in [
        &[][..],
        &[f32::NAN],
        &[f32::INFINITY],
        &[0.0],
        &[1.1],
        &[0.5, 0.5],
        &[0.8, 0.2],
    ] {
        assert!(DrawerSnapPoints::new(points, 0).is_err(), "{points:?}");
    }
    assert!(DrawerSnapPoints::new(SNAPS, 3).is_err());
    assert_eq!(DrawerSnapPoints::new(SNAPS, 1).unwrap().active_index(), 1);
}

#[test]
fn drawer_raster_clips_content_and_publishes_dialog_bounds() {
    use crate::Theme;
    use skia_safe::{Color, surfaces};

    for ((width, height), scale, theme, floating) in [
        ((320, 120), 1.5, Theme::dark(), false),
        ((800, 360), 2.0, Theme::light(), false),
        ((320, 120), 1.5, Theme::light(), true),
    ] {
        let mut runner = runner::<false>(
            Model {
                modal: true,
                floating,
                ..Default::default()
            },
            (width, height),
            scale,
        );
        let engine = &mut runner.engine;
        let widget = DrawerApp::<false>::view(&mut engine.app_state);
        let panel = engine.runtime_caches.drawer_frame(20).unwrap().panel;
        let update = crate::accessibility::build_accessibility_update(
            &engine.taffy,
            &widget,
            engine.last_root_node,
            crate::accessibility::AccessibilityInputs {
                input_states: &engine.input_states,
                widget_states: &engine.widget_states,
                focused_widget_id: engine.focused_widget_id,
                viewport: (width as f32, height as f32),
                direction: LayoutDirection::Ltr,
            },
        );
        let (_, dialog) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == accesskit::NodeId(20))
            .unwrap();
        assert_eq!(dialog.role(), accesskit::Role::Dialog);
        assert_eq!(dialog.label(), Some("Settings"));
        assert!(dialog.is_modal());
        let bounds = dialog.bounds().unwrap();
        assert_eq!(
            (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
            (
                panel.left as f64,
                panel.top as f64,
                panel.right as f64,
                panel.bottom as f64
            )
        );

        let mut surface = surfaces::raster_n32_premul((
            (width as f64 * scale) as i32,
            (height as f64 * scale) as i32 + 4,
        ))
        .unwrap();
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        canvas.scale((scale as f32, scale as f32));
        crate::render::draw_widgets(
            canvas,
            &engine.taffy,
            engine.last_root_node,
            &widget,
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
        let pixel = |x: f32, y: f32| {
            pixels.get_color(((x as f64 * scale) as i32, (y as f64 * scale) as i32))
        };
        let x = panel.left + theme.radius_md + 3.0;
        assert_eq!(pixel(x, panel.top + 4.0), theme.surface);
        assert_ne!(pixel(width as f32 / 2.0, panel.top + 12.0), theme.surface);
        assert_ne!(pixel(x, panel.top - 2.0), theme.surface);
        // On a transparent surface both the scrim and shadow are black;
        // the shadow increases opacity next to the panel.
        assert!(pixel(x, panel.top - 2.0).a() > pixel(x, panel.top - 10.0).a());
        if floating {
            assert_eq!(
                pixel(panel.left - 2.0, panel.top + 4.0),
                pixel(x, panel.bottom + 1.0)
            );
            assert!(
                pixel(x, panel.bottom + 1.0).a() > 0,
                "gap still has a scrim"
            );
        }
        assert_eq!(pixel(x, height as f32 + 1.0), Color::TRANSPARENT);
    }
}
