// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use rutter::spacing;
use rutter::{
    AppLogic, DrawerEvent, DrawerOptions, DrawerSide, DrawerSnapPoints, HeadingLevel, RutterRunner,
    Theme, Widget,
};
use taffy::prelude::*;

use super::layout::{flow, page, responsive_width, scroll_document, section};
use super::theme_selector::{ExampleTheme, example_theme_selector};

const SIDES: &[(DrawerSide, &str)] = &[
    (DrawerSide::Top, "Open top"),
    (DrawerSide::Right, "Open right"),
    (DrawerSide::Bottom, "Open bottom"),
    (DrawerSide::Left, "Open left"),
];
const MODES: &[&str] = &["Modal", "Non-modal", "Trap focus"];
const SNAPS: &[f32] = &[0.40, 0.65, 0.90];
const SIDE_EXTENT: f32 = 0.30;
const PANEL: u64 = 960;
const NESTED: u64 = 961;

pub struct DrawerDemo<const RTL: bool>;

pub struct State {
    theme: ExampleTheme,
    mode: usize,
    outside_dismissal: bool,
    floating: bool,
    side: DrawerSide,
    open: bool,
    nested: bool,
    snap: usize,
    background_actions: usize,
}

#[derive(Clone, Debug)]
pub enum Message {
    Theme(ExampleTheme),
    Mode(usize),
    OutsideDismissal(bool),
    Floating(bool),
    Open(DrawerSide),
    Close,
    Nested(bool),
    Panel(DrawerEvent),
    NestedPanel(DrawerEvent),
    Snap(usize),
    BackgroundAction,
}

impl State {
    fn apply(&mut self, message: Message) {
        match message {
            Message::Theme(theme) => self.theme = theme,
            Message::Mode(mode) if mode < MODES.len() => self.mode = mode,
            Message::Mode(_) => {}
            Message::OutsideDismissal(allow) => self.outside_dismissal = allow,
            Message::Floating(floating) => self.floating = floating,
            Message::Open(side) => {
                self.side = side;
                self.snap = 1;
                self.nested = false;
                self.open = true;
            }
            Message::Close | Message::Panel(DrawerEvent::Dismiss(_)) => {
                self.open = false;
                self.nested = false;
            }
            Message::Snap(index) | Message::Panel(DrawerEvent::SnapTo(index)) => {
                if index < SNAPS.len() {
                    self.snap = index;
                }
            }
            Message::Nested(open) => self.nested = open,
            Message::NestedPanel(DrawerEvent::Dismiss(_)) => self.nested = false,
            Message::NestedPanel(DrawerEvent::SnapTo(_)) => {}
            Message::BackgroundAction => self.background_actions += 1,
        }
    }

    fn side_panel(&self) -> bool {
        matches!(self.side, DrawerSide::Left | DrawerSide::Right)
    }

    fn options(&self) -> DrawerOptions<'static> {
        DrawerOptions {
            side: self.side,
            extent: if self.side_panel() { SIDE_EXTENT } else { 0.78 },
            floating: self.floating,
            modal: self.mode == 0,
            trap_focus: self.mode == 2,
            dismiss_on_pointer: self.outside_dismissal,
            snap_points: DrawerSnapPoints::new(SNAPS, self.snap).ok(),
            ..Default::default()
        }
    }
}

impl<const RTL: bool> AppLogic for DrawerDemo<RTL> {
    type State = State;
    type Message = Message;

    fn new(_: &mut rutter::cosmic_text::FontSystem) -> State {
        State {
            theme: ExampleTheme::Dark,
            mode: 0,
            outside_dismissal: true,
            floating: false,
            side: DrawerSide::Bottom,
            open: false,
            nested: false,
            snap: 1,
            background_actions: 0,
        }
    }

    fn view(state: &mut State) -> Widget<'_, Message> {
        page(
            "Drawer",
            Widget::Column {
                children: vec![
                    example_theme_selector(state.theme, Message::Theme),
                    heading(HeadingLevel::H1, "Drawer"),
                    text("Try the modes on any edge."),
                    section(vec![
                        heading(HeadingLevel::H2, "Interaction"),
                        Widget::select(
                            MODES,
                            state.mode,
                            Message::Mode,
                            responsive_width(240.0, Dimension::auto()),
                            "Drawer mode",
                            "Choose a mode",
                        )
                        .with_id(962),
                        checkbox(
                            "Dismiss on outside press",
                            state.outside_dismissal,
                            Message::OutsideDismissal,
                        ),
                        checkbox("Floating panel", state.floating, Message::Floating),
                        Widget::Row {
                            children: SIDES
                                .iter()
                                .map(|&(side, label)| button(label, Message::Open(side)))
                                .collect(),
                            style: flow(),
                        },
                    ]),
                    section(vec![
                        heading(HeadingLevel::H2, "Background content"),
                        button("Count background action", Message::BackgroundAction),
                        text(format!("Background actions: {}", state.background_actions)),
                        text(
                            "In non-modal and trap-focus modes the uncovered page still accepts pointer input and can scroll. Turn off outside dismissal to try these actions without closing the panel.",
                        ),
                    ]),
                    Widget::drawer(
                        "Drawer controls",
                        state.open,
                        state.options(),
                        drawer_content(state.open, || panel(state)),
                        Message::Panel,
                    )
                    .with_id(PANEL),
                ],
                style: Style::default(),
            },
        )
    }

    fn update(state: &mut State, message: Message, _: &mut rutter::arboard::Clipboard) {
        state.apply(message);
    }

    fn theme_for(state: &State) -> Theme {
        state.theme.resolve()
    }

    fn locale() -> rutter::Locale {
        rutter::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }
}

fn panel<'a>(state: &State) -> Widget<'a, Message> {
    let compact = state.side_panel();
    let actions = if compact {
        vec![
            labeled_button("Close", "Close", Message::Close, spacing::XS),
            labeled_button(
                "Open nested drawer",
                "Nested",
                Message::Nested(true),
                spacing::XS,
            ),
        ]
    } else {
        vec![
            button("Close", Message::Close),
            button("Open nested drawer", Message::Nested(true)),
            button("Smaller", Message::Snap(state.snap.saturating_sub(1))).enabled(state.snap > 0),
            button(
                "Larger",
                Message::Snap((state.snap + 1).min(SNAPS.len() - 1)),
            )
            .enabled(state.snap + 1 < SNAPS.len()),
        ]
    };
    Widget::Column {
        children: vec![
            scroll_document(
                963,
                panel_document(
                    vec![
                        heading(
                            HeadingLevel::H2,
                            if compact { "Side" } else { "Drawer controls" },
                        ),
                        Widget::Row {
                            children: actions,
                            style: flow(),
                        },
                        text(if compact {
                            "Drag to close"
                        } else {
                            "Drag the handle toward the edge to dismiss. Top and bottom panels also resize to the nearest snap point on release. The Smaller and Larger buttons provide the same resizing without a gesture."
                        }),
                        text(if compact {
                            "Esc closes the top panel"
                        } else {
                            "This content scrolls within the panel on a short surface. Escape closes the topmost drawer first."
                        }),
                    ],
                    compact,
                ),
            ),
            Widget::drawer(
                "Nested drawer",
                state.nested,
                DrawerOptions {
                    // Nest from the bottom of narrow side panels so both
                    // handles don't compete for the same width.
                    side: if compact {
                        DrawerSide::Bottom
                    } else {
                        DrawerSide::Right
                    },
                    extent: if compact { 0.70 } else { 0.92 },
                    floating: state.floating,
                    ..Default::default()
                },
                drawer_content(state.nested, || nested_panel(compact)),
                Message::NestedPanel,
            )
            .with_id(NESTED),
        ],
        style: fill(),
    }
}

fn nested_panel<'a>(compact: bool) -> Widget<'a, Message> {
    Widget::Column {
        children: vec![scroll_document(
            964,
            panel_document(
                vec![
                    heading(
                        HeadingLevel::H3,
                        if compact { "Inner" } else { "Nested drawer" },
                    ),
                    if compact {
                        labeled_button(
                            "Close nested drawer",
                            "Close",
                            Message::Nested(false),
                            spacing::XS,
                        )
                    } else {
                        button("Close nested drawer", Message::Nested(false))
                    },
                    text(if compact {
                        "Inside the main panel"
                    } else {
                        "This panel is bounded by the parent drawer's body, not the entire window."
                    }),
                ],
                compact,
            ),
        )],
        style: fill(),
    }
}

fn drawer_content<'a>(
    open: bool,
    build: impl FnOnce() -> Widget<'a, Message>,
) -> Widget<'a, Message> {
    if open {
        build()
    } else {
        // Keep the controlled Drawer mounted, but skip building its hidden document
        // on each view reconstruction (including pointer movement and repaint).
        Widget::Spacer {
            style: Style::default(),
        }
    }
}

fn fill() -> Style {
    Style {
        size: Size::percent(1.0_f32),
        min_size: Size::zero(),
        ..Default::default()
    }
}

fn panel_document<'a>(children: Vec<Widget<'a, Message>>, compact: bool) -> Widget<'a, Message> {
    Widget::Column {
        children,
        style: Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            padding: Rect::length(if compact { spacing::XS } else { spacing::LG }),
            gap: Size::length(spacing::MD),
            align_items: Some(AlignItems::FlexStart),
            flex_shrink: 0.0,
            ..Default::default()
        },
    }
}

fn checkbox(label: &str, checked: bool, on_change: fn(bool) -> Message) -> Widget<'_, Message> {
    Widget::Checkbox {
        checked,
        on_change,
        label,
        style: Style {
            min_size: Size {
                width: Dimension::auto(),
                height: Dimension::length(24.0),
            },
            ..Default::default()
        },
    }
}

fn button(text: &str, on_press: Message) -> Widget<'_, Message> {
    labeled_button(text, text, on_press, spacing::LG)
}

fn labeled_button<'a>(
    label: &'a str,
    caption: &str,
    on_press: Message,
    horizontal_padding: f32,
) -> Widget<'a, Message> {
    // A plain Button is an unmeasured layout leaf. In a wrapping row, its
    // auto width collapses to zero. Let the label provide an intrinsic width.
    Widget::button_content(
        label,
        text(caption),
        on_press,
        Style {
            min_size: Size {
                width: Dimension::auto(),
                height: Dimension::length(36.0),
            },
            justify_content: Some(JustifyContent::Center),
            align_items: Some(AlignItems::Center),
            padding: Rect {
                left: LengthPercentage::length(horizontal_padding),
                right: LengthPercentage::length(horizontal_padding),
                ..Rect::length(spacing::SM)
            },
            ..Default::default()
        },
        None,
        rutter::ButtonVariant::Primary,
    )
}

fn text<'a>(content: impl Into<String>) -> Widget<'a, Message> {
    Widget::Text {
        content: content.into(),
        style: Style::default(),
        color: None,
        size: 14.0,
    }
}

fn heading(level: HeadingLevel, title: &str) -> Widget<'_, Message> {
    Widget::heading(level, title, Style::default())
}

pub fn run() {
    RutterRunner::<DrawerDemo<false>>::run();
}
pub fn run_rtl() {
    RutterRunner::<DrawerDemo<true>>::run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rutter::layout::{RutterContext, build_taffy_tree_with_direction, compute_layout};
    use rutter::render::{
        RichTextRenderer, draw_widgets,
        hit_test::{HitResult, hit_test},
        text::TextBufferCache,
    };
    use skia_safe::{Point, surfaces};
    use std::{cell::RefCell, collections::HashMap, rc::Rc};
    use winit::dpi::PhysicalSize;

    type Fonts = Rc<RefCell<rutter::cosmic_text::FontSystem>>;

    fn layout<const RTL: bool>(
        view: &Widget<'_, Message>,
        fonts: &Fonts,
        size: PhysicalSize<u32>,
        renderer: &RichTextRenderer,
    ) -> (TaffyTree<RutterContext>, NodeId) {
        let mut tree = TaffyTree::new();
        let root = build_taffy_tree_with_direction(
            &mut tree,
            view,
            fonts.clone(),
            &HashMap::new(),
            DrawerDemo::<RTL>::locale().direction(),
        );
        compute_layout(&mut tree, root, size, fonts.clone(), renderer);
        (tree, root)
    }

    #[test]
    fn drawer_demo_painted_openers_hit_and_paint_the_selected_panel() {
        fn check<const RTL: bool>() {
            let fonts = Rc::new(RefCell::new(rutter::cosmic_text::FontSystem::new()));
            let renderer = RichTextRenderer::default();
            for (width, height, scale, theme) in [
                (800, 600, 1.0, ExampleTheme::Dark),
                (320, 460, 1.5, ExampleTheme::Light),
                (320, 460, 2.0, ExampleTheme::Dark),
            ] {
                let size = PhysicalSize::new(width, height);
                for (index, &(side, label)) in SIDES.iter().enumerate() {
                    let mut state = DrawerDemo::<RTL>::new(&mut fonts.borrow_mut());
                    state.apply(Message::Theme(theme));
                    let theme = DrawerDemo::<RTL>::theme_for(&state);
                    let mut surface = surfaces::raster_n32_premul((
                        (width as f32 * scale) as i32,
                        (height as f32 * scale) as i32,
                    ))
                    .unwrap();
                    let mut paint_frame =
                        |view: &Widget<'_, Message>,
                         tree: &TaffyTree<RutterContext>,
                         root,
                         sample: Point| {
                            let canvas = surface.canvas();
                            canvas.clear(skia_safe::Color::TRANSPARENT);
                            canvas.save();
                            canvas.scale((scale, scale));
                            draw_widgets(
                                canvas,
                                tree,
                                root,
                                view,
                                &mut fonts.borrow_mut(),
                                &mut rutter::cosmic_text::SwashCache::new(),
                                Point::new(-1.0, -1.0),
                                None,
                                &HashMap::new(),
                                &HashMap::new(),
                                &mut HashMap::new(),
                                &mut TextBufferCache::default(),
                                false,
                                &theme,
                                scale,
                            );
                            canvas.restore();
                            surface
                                .peek_pixels()
                                .unwrap()
                                .get_color(((sample.x * scale) as i32, (sample.y * scale) as i32))
                        };

                    let view = DrawerDemo::<RTL>::view(&mut state);
                    let (tree, root) = layout::<RTL>(&view, &fonts, size, &renderer);
                    let toggle = locate(&tree, root, &[1, 0, 1, 3]);
                    let floating = if index % 2 == 0 {
                        let Some(HitResult::Message {
                            msg: toggle @ Message::Floating(true),
                            ..
                        }) = hit_test(
                            &view,
                            &tree,
                            root,
                            toggle.center(),
                            Point::default(),
                            &HashMap::new(),
                        )
                        else {
                            panic!("floating toggle isn't clickable ({size:?}, RTL={RTL})");
                        };
                        Some(toggle)
                    } else {
                        None
                    };
                    // Page viewport → document → Interaction → edge row → button.
                    let rect = locate(&tree, root, &[1, 0, 1, 4, index]);
                    let Some(HitResult::Message { msg, .. }) = hit_test(
                        &view,
                        &tree,
                        root,
                        rect.center(),
                        Point::default(),
                        &HashMap::new(),
                    ) else {
                        panic!("{label} isn't clickable at {rect:?} ({size:?}, RTL={RTL})");
                    };
                    assert!(matches!(&msg, Message::Open(hit_side) if *hit_side == side));
                    assert_eq!(
                        paint_frame(
                            &view,
                            &tree,
                            root,
                            Point::new(rect.left + 6.0, rect.center_y())
                        ),
                        theme.primary,
                        "{label} must paint a button at its hit target",
                    );
                    drop(view);
                    if let Some(toggle) = floating {
                        state.apply(toggle);
                    }
                    state.apply(msg);
                    assert!(state.open);

                    let view = DrawerDemo::<RTL>::view(&mut state);
                    let (tree, root) = layout::<RTL>(&view, &fonts, size, &renderer);
                    let panel = locate(&tree, root, &[2, 0]);
                    assert_eq!(
                        paint_frame(
                            &view,
                            &tree,
                            root,
                            Point::new(panel.left + theme.radius_md + 3.0, panel.top + 3.0)
                        ),
                        theme.surface,
                        "{label} must paint the opened panel",
                    );
                }
            }
        }

        check::<false>();
        check::<true>();
    }

    fn locate(tree: &TaffyTree<RutterContext>, root: NodeId, path: &[usize]) -> skia_safe::Rect {
        use super::super::layout::test_support::bounds;
        let mut node = root;
        let mut rect = bounds(tree, root, Point::default());
        for &index in path {
            node = tree.child_at_index(node, index).unwrap();
            rect = bounds(tree, node, Point::new(rect.left, rect.top));
        }
        rect
    }

    fn assert_open_layout<const RTL: bool>() {
        let fonts = Rc::new(RefCell::new(rutter::cosmic_text::FontSystem::new()));
        let renderer = rutter::render::RichTextRenderer::default();
        for (width, height) in [(320, 260), (800, 700)] {
            for (theme, floating) in [(ExampleTheme::Light, false), (ExampleTheme::Dark, true)] {
                for &(side, _) in SIDES {
                    let mut state = DrawerDemo::<RTL>::new(&mut fonts.borrow_mut());
                    state.apply(Message::Theme(theme));
                    state.apply(Message::Floating(floating));
                    state.apply(Message::Open(side));
                    state.apply(Message::Nested(true));
                    let view = DrawerDemo::<RTL>::view(&mut state);
                    rutter::WidgetIdSnapshot::capture(&view).unwrap();
                    let (tree, root) =
                        layout::<RTL>(&view, &fonts, PhysicalSize::new(width, height), &renderer);
                    let host = tree.child_at_index(root, 2).unwrap();
                    let panel = tree.child_at_index(host, 0).unwrap();
                    let host_layout = tree.layout(host).unwrap();
                    let panel_layout = tree.layout(panel).unwrap();
                    assert_eq!(
                        host_layout.size,
                        Size {
                            width: width as f32,
                            height: height as f32
                        }
                    );
                    let Size {
                        width: w,
                        height: h,
                    } = panel_layout.size;
                    let taffy::Point { x, y } = panel_layout.location;
                    let (gap, extent, expected_extent) = match side {
                        DrawerSide::Top => (y, h, height as f32 * SNAPS[1]),
                        DrawerSide::Bottom => (height as f32 - y - h, h, height as f32 * SNAPS[1]),
                        DrawerSide::Left => (x, w, width as f32 * 0.30),
                        DrawerSide::Right => (width as f32 - x - w, w, width as f32 * 0.30),
                    };
                    let expected_gap = if !floating {
                        0.0
                    } else if matches!(side, DrawerSide::Left | DrawerSide::Right) {
                        width as f32 * 0.025
                    } else {
                        height as f32 * 0.025
                    };
                    assert!(
                        (gap - expected_gap).abs() <= 1.0
                            && (extent - expected_extent).abs() <= 1.0
                    );
                    let body = tree.child_at_index(panel, 0).unwrap();
                    let content = tree.child_at_index(body, 0).unwrap();
                    let viewport = tree.child_at_index(content, 0).unwrap();
                    assert!(tree.layout(viewport).unwrap().size.height > 0.0);
                    let nested = tree.child_at_index(content, 1).unwrap();
                    assert_eq!(
                        tree.layout(nested).unwrap().size,
                        tree.layout(body).unwrap().size
                    );
                }
            }
        }
    }

    #[test]
    fn drawer_demo_floating_sidebar_actions_fit_and_hit_at_320() {
        fn check<const RTL: bool>(side: DrawerSide) {
            let fonts = Rc::new(RefCell::new(rutter::cosmic_text::FontSystem::new()));
            let renderer = RichTextRenderer::default();
            let mut state = DrawerDemo::<RTL>::new(&mut fonts.borrow_mut());
            state.apply(Message::Floating(true));
            state.apply(Message::Open(side));
            for path in [
                &[2, 0, 0, 0, 0, 0, 1, 1][..], // Main viewport → action row → Nested.
                &[2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1][..], // Nested viewport → Close.
                &[2, 0, 0, 0, 0, 0, 1, 0][..], // Main viewport → action row → Close.
            ] {
                let nested = state.nested;
                let view = DrawerDemo::<RTL>::view(&mut state);
                let (tree, root) =
                    layout::<RTL>(&view, &fonts, PhysicalSize::new(320, 260), &renderer);
                let button = locate(&tree, root, path);
                let caption = locate(&tree, root, &[path, &[0]].concat());
                let viewport_path = if nested { &path[..9] } else { &path[..5] };
                let viewport = locate(&tree, root, viewport_path);
                let heading = locate(&tree, root, &[viewport_path, &[0, 0]].concat());
                assert!(
                    heading.height() <= 36.0,
                    "compact title should fit on one line: {heading:?} ({side:?}, nested={nested}, RTL={RTL})"
                );
                assert!(button.left >= viewport.left && button.right <= viewport.right);
                assert!(button.top >= viewport.top && button.bottom <= viewport.bottom);
                assert!(caption.left >= button.left && caption.right <= button.right);
                assert!(button.width() > 30.0 && button.height() >= 36.0);
                let Some(HitResult::Message { msg, .. }) = hit_test(
                    &view,
                    &tree,
                    root,
                    button.center(),
                    Point::default(),
                    &HashMap::new(),
                ) else {
                    panic!("sidebar action isn't clickable at {button:?} ({side:?}, RTL={RTL})");
                };
                if nested {
                    assert!(matches!(msg, Message::Nested(false)));
                } else if path.last() == Some(&1) {
                    assert!(matches!(msg, Message::Nested(true)));
                } else {
                    assert!(matches!(msg, Message::Close));
                }
                drop(view);
                state.apply(msg);
            }
            assert!(!state.open && !state.nested);
        }
        check::<false>(DrawerSide::Right);
        check::<true>(DrawerSide::Left);
    }

    #[test]
    fn drawer_demo_open_panels_fit_short_and_desktop_hosts() {
        assert_open_layout::<false>();
        assert_open_layout::<true>();
    }

    #[test]
    fn drawer_demo_keeps_snap_and_nested_state_controlled() {
        let mut fonts = rutter::cosmic_text::FontSystem::new();
        let mut state = DrawerDemo::<false>::new(&mut fonts);
        state.apply(Message::Mode(2));
        state.apply(Message::OutsideDismissal(false));
        state.apply(Message::Open(DrawerSide::Top));
        assert!(state.open && state.options().trap_focus);
        assert!(!state.options().modal && !state.options().dismiss_on_pointer);
        state.apply(Message::Panel(DrawerEvent::SnapTo(2)));
        assert_eq!(state.options().snap_points.unwrap().active_index(), 2);
        state.apply(Message::Nested(true));
        let dismiss = DrawerEvent::Dismiss(rutter::DrawerDismissReason::Escape);
        state.apply(Message::NestedPanel(dismiss));
        assert!(state.open && !state.nested);
        state.apply(Message::Panel(dismiss));
        assert!(!state.open);
    }
}
