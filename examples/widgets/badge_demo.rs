// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{
    layout::{flow, page, responsive_width, section},
    theme_selector::{ExampleTheme, example_theme_selector},
};
use rutter::skia_safe::Color;
use rutter::spacing;
use rutter::{
    AppLogic, Badge, BadgeAdornment as Art, BadgeVariant, HeadingLevel, RutterRunner, Theme, Widget,
};
use taffy::prelude::*;

const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path fill="#4285f4" d="M1 1h10v10H1z"/><path fill="white" d="m3 6 2 2 4-5 1 1-5 6-3-3z"/></svg>"##;

pub struct BadgeDemo<const RTL: bool>;
pub struct State {
    theme: ExampleTheme,
    actions: usize,
    destination: &'static str,
}
#[derive(Debug, Clone)]
pub enum Message {
    Theme(ExampleTheme),
    Increment,
    Follow,
}

impl<const RTL: bool> AppLogic for BadgeDemo<RTL> {
    type State = State;
    type Message = Message;
    fn new(_: &mut rutter::cosmic_text::FontSystem) -> State {
        State {
            theme: ExampleTheme::Dark,
            actions: 0,
            destination: "Overview",
        }
    }
    fn view(state: &mut State) -> Widget<'_, Message> {
        let status = format!(
            "Actions: {} · Current page: {}",
            state.actions, state.destination
        );
        page(
            "Badge",
            Widget::Column {
                children: vec![
                    example_theme_selector(state.theme, Message::Theme),
                    Widget::heading(HeadingLevel::H1, "Compact badges", Style::default()),
                    text(
                        "Status, categories and compact actions. Resize the page; groups wrap and long labels ellipsize without losing their accessible names.",
                    ),
                    section(vec![
                        title("Theme variants"),
                        Widget::Row {
                            children: [
                                ("Primary", BadgeVariant::Primary),
                                ("Secondary", BadgeVariant::Secondary),
                                ("Success", BadgeVariant::Success),
                                ("Danger", BadgeVariant::Danger),
                                ("Outline", BadgeVariant::Outline),
                            ]
                            .into_iter()
                            .map(|(label, variant)| badge(model(label).with_variant(variant)))
                            .collect(),
                            style: flow(),
                        },
                    ]),
                    section(vec![
                        title("Logical adornments"),
                        text(
                            "Start/end slots swap in RTL; SVG artwork keeps its original colors and orientation.",
                        ),
                        Widget::Row {
                            children: vec![
                                badge(model("Verified").with_start(Art::Svg(ICON))),
                                badge(model("Syncing").with_end(Art::Spinner)),
                                badge(
                                    model(if RTL {
                                        "جار التحميل · Loading"
                                    } else {
                                        "Loading"
                                    })
                                    .with_start(Art::Svg(ICON))
                                    .with_end(Art::Spinner),
                                ),
                                badge(
                                    model("Two spinners, one phase")
                                        .with_start(Art::Spinner)
                                        .with_end(Art::Spinner),
                                ),
                            ],
                            style: flow(),
                        },
                    ]),
                    section(vec![
                        title("Custom appearance"),
                        badge(
                            model("Custom palette + border")
                                .with_colors(
                                    Color::from_rgb(255, 235, 180),
                                    Color::from_rgb(65, 40, 0),
                                )
                                .with_border(Color::from_rgb(140, 90, 0), 1.0)
                                .unwrap()
                                .with_radius(12.0)
                                .unwrap(),
                        ),
                    ]),
                    section(vec![
                        title("Actions and links"),
                        Widget::Row {
                            children: vec![
                                badge(
                                    model("Add one")
                                        .with_variant(BadgeVariant::Primary)
                                        .on_press(Message::Increment),
                                )
                                .with_id(940),
                                badge(
                                    model("Open details")
                                        .with_variant(BadgeVariant::Outline)
                                        .on_follow(Message::Follow),
                                )
                                .with_id(941),
                                badge(model("Unavailable").on_press(Message::Increment))
                                    .with_id(942)
                                    .enabled(false),
                                badge(
                                    model("Busy but actionable")
                                        .with_end(Art::Spinner)
                                        .on_press(Message::Increment),
                                )
                                .with_id(943),
                            ],
                            style: flow(),
                        },
                        text(&status),
                        text(
                            "Tab / Shift+Tab reaches actions and links only. Enter / Space activates actions; Enter follows links. Spinners do not disable actions or announce a live region.",
                        ),
                    ]),
                    section(vec![
                        title("Constrained and composed"),
                        Widget::badge(
                            model(
                                "Long category · القاهرة · 東京 · Documentation and release status",
                            ),
                            responsive_width(200.0, Dimension::auto()),
                        )
                        .with_id(944),
                        Widget::button_content(
                            "Open release details",
                            badge(model("Release ready").with_variant(BadgeVariant::Success)),
                            Message::Follow,
                            Style {
                                padding: Rect::length(spacing::SM),
                                ..responsive_width(220.0, Dimension::auto())
                            },
                            None,
                            Default::default(),
                        ),
                        text(
                            "A passive badge can be content inside a button; the outer button owns the action and accessible name. Run `cargo run -- badge_rtl` for Arabic layout direction.",
                        ),
                    ]),
                ],
                style: Style {
                    gap: Size::length(spacing::XL),
                    align_items: Some(AlignItems::FlexStart),
                    ..Default::default()
                },
            },
        )
    }
    fn update(state: &mut State, message: Message, _: &mut rutter::arboard::Clipboard) {
        match message {
            Message::Theme(theme) => state.theme = theme,
            Message::Increment => state.actions += 1,
            Message::Follow => state.destination = "Release details",
        }
    }
    fn theme_for(state: &State) -> Theme {
        state.theme.resolve()
    }
    fn locale() -> rutter::Locale {
        rutter::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }
}

fn model(label: &str) -> Badge<'_, Message> {
    Badge::new(label).expect("nonblank demo label")
}
fn badge(model: Badge<'_, Message>) -> Widget<'_, Message> {
    Widget::badge(
        model,
        Style {
            flex_shrink: 0.0,
            ..Default::default()
        },
    )
}
fn text<'a>(content: &str) -> Widget<'a, Message> {
    Widget::Text {
        content: content.to_owned(),
        style: Style::default(),
        color: None,
        size: 14.0,
    }
}
fn title<'a>(content: &str) -> Widget<'a, Message> {
    Widget::heading(HeadingLevel::H2, content, Style::default())
}
pub fn run() {
    RutterRunner::<BadgeDemo<false>>::run();
}
pub fn run_rtl() {
    RutterRunner::<BadgeDemo<true>>::run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rutter::layout::{RutterContext, build_taffy_tree_with_direction, compute_layout};
    use rutter::skia_safe::{Point, Rect as Bounds};

    fn badge_bounds(
        widget: &Widget<'_, Message>,
        tree: &TaffyTree<RutterContext>,
        node: NodeId,
        parent: Point,
        out: &mut Vec<Bounds>,
    ) {
        if let Widget::Disabled { child } = widget {
            return badge_bounds(child, tree, node, parent, out);
        }
        let layout = tree.layout(node).unwrap();
        let origin = Point::new(parent.x + layout.location.x, parent.y + layout.location.y);
        let nodes = tree.children(node).unwrap();
        match widget {
            Widget::Badge { badge, .. } => {
                if badge.is_interactive() {
                    assert!(layout.size.width >= 32.0 && layout.size.height >= 32.0);
                }
                out.push(Bounds::from_xywh(
                    origin.x,
                    origin.y,
                    layout.size.width,
                    layout.size.height,
                ));
            }
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                for (child, node) in children.iter().zip(nodes) {
                    badge_bounds(child, tree, node, origin, out);
                }
            }
            Widget::ScrollView { child, .. } | Widget::ButtonContent { child, .. } => {
                badge_bounds(child, tree, nodes[0], origin, out)
            }
            _ => {}
        }
    }
    #[test]
    fn badge_demo_responsive_page_both_directions() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(
            rutter::cosmic_text::FontSystem::new(),
        ));
        super::super::layout::test_support::assert_application::<BadgeDemo<false>>(&fonts);
        super::super::layout::test_support::assert_application::<BadgeDemo<true>>(&fonts);
    }

    #[test]
    fn badge_demo_actual_rtl_allocations_wrap_and_keep_all_labels_inside_document() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(
            rutter::cosmic_text::FontSystem::new(),
        ));
        let mut state = BadgeDemo::<true>::new(&mut fonts.borrow_mut());
        let view = BadgeDemo::<true>::view(&mut state);
        let renderer = rutter::render::RichTextRenderer::default();
        for width in [320, 800] {
            for height in [260, 700] {
                let mut tree = TaffyTree::new();
                let root = build_taffy_tree_with_direction(
                    &mut tree,
                    &view,
                    fonts.clone(),
                    &std::collections::HashMap::new(),
                    rutter::LayoutDirection::Rtl,
                );
                compute_layout(
                    &mut tree,
                    root,
                    winit::dpi::PhysicalSize::new(width, height),
                    fonts.clone(),
                    &renderer,
                );
                let mut bounds = vec![];
                badge_bounds(&view, &tree, root, Point::default(), &mut bounds);
                assert!(bounds.len() >= 16);
                for (index, rect) in bounds.iter().enumerate() {
                    assert!(
                        rect.left >= spacing::XL - 1.0
                            && rect.right <= width as f32 - spacing::XL + 1.0,
                        "badge outside document: {rect:?}"
                    );
                    assert!(rect.width() > 0.0 && rect.height() > 0.0);
                    for peer in &bounds[index + 1..] {
                        assert!(!overlaps(rect, peer), "badges overlap: {rect:?}, {peer:?}");
                    }
                }
            }
        }
    }

    // Shared edges are allowed; overlapping sibling paint allocations are not.
    fn overlaps(a: &Bounds, b: &Bounds) -> bool {
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
    }
}
