// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{
    layout::{page, responsive_width, section},
    theme_selector::{ExampleTheme, example_theme_selector},
};
use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use rutter::{
    AppLogic, BreadcrumbItem as Item, BreadcrumbModel, BreadcrumbOptions, BreadcrumbSeparator,
    DropdownMenuEntry, HeadingLevel, RutterRunner, Theme, Widget,
};
use taffy::prelude::*;

pub struct BreadcrumbDemo<const RTL: bool>;
pub struct State {
    theme: ExampleTheme,
    depth: usize,
}
#[derive(Clone, Debug)]
pub enum Message {
    Navigate(usize),
    Theme(ExampleTheme),
}

impl<const RTL: bool> AppLogic for BreadcrumbDemo<RTL> {
    type State = State;
    type Message = Message;

    fn new(_: &mut FontSystem) -> State {
        State {
            theme: ExampleTheme::Dark,
            depth: 3,
        }
    }

    fn view(state: &mut State) -> Widget<'_, Message> {
        let options = if RTL {
            BreadcrumbOptions::default().with_labels("مسار التنقل", "المستويات السابقة")
        } else {
            BreadcrumbOptions::default()
        };
        page(
            "Breadcrumb",
            Widget::Column {
                children: vec![
                    example_theme_selector(state.theme, Message::Theme),
                    Widget::heading(HeadingLevel::H1, "Breadcrumb navigation", Style::default()),
                    text(
                        "Navigate with links or grouped ancestors. Resize the window: the middle collapses using each path's own allocated width.",
                    ),
                    section(vec![
                        title("Controlled navigation"),
                        Widget::breadcrumb(
                            path(state.depth, RTL),
                            options,
                            responsive_width(760.0, Dimension::auto()),
                        )
                        .with_id(930),
                        text(&format!("Current route: {}", labels(RTL)[state.depth])),
                        Widget::Button {
                            text: "Return to Breadcrumb",
                            on_press: Message::Navigate(3),
                            style: responsive_width(200.0, Dimension::length(36.0)),
                            color: None,
                            variant: Default::default(),
                        },
                    ]),
                    section(vec![
                        title("Custom separator"),
                        Widget::breadcrumb(
                            path(3, RTL),
                            options.with_separator(BreadcrumbSeparator::Text {
                                text: "/",
                                rtl_text: Some("\\"),
                            }),
                            responsive_width(760.0, Dimension::auto()),
                        )
                        .with_id(931),
                    ]),
                    section(vec![
                        title("Grouped ancestors"),
                        grouped(options, 760.0, 932, RTL),
                    ]),
                    section(vec![
                        title("Locally constrained path"),
                        text(
                            "This path is capped at 280px even in a wide window. Hidden dropdown groups remain nested inside the overflow menu.",
                        ),
                        grouped(options, 280.0, 933, RTL),
                    ]),
                    section(vec![
                        title("Unavailable navigation"),
                        Widget::breadcrumb(
                            path(3, RTL),
                            options,
                            responsive_width(760.0, Dimension::auto()),
                        )
                        .with_id(934)
                        .enabled(false),
                    ]),
                    text(
                        "Tab / Shift+Tab: visible ancestors. Enter follows links; Enter / Space opens menus. Menu arrows navigate, Escape returns focus. Run `cargo run -- breadcrumb_rtl` for RTL layout and mirrored chevrons.",
                    ),
                ],
                style: Style {
                    gap: Size::length(spacing::XL),
                    ..Default::default()
                },
            },
        )
    }

    fn update(state: &mut State, message: Message, _: &mut Clipboard) {
        match message {
            Message::Navigate(depth) => state.depth = depth,
            Message::Theme(theme) => state.theme = theme,
        }
    }
    fn theme_for(state: &State) -> Theme {
        state.theme.resolve()
    }
    fn locale() -> rutter::i18n::Locale {
        rutter::i18n::Locale::parse(if RTL { "ar" } else { "en-US" }).expect("fixed demo locale")
    }
}

fn labels(rtl: bool) -> [&'static str; 4] {
    if rtl {
        ["الرئيسية", "مساحة العمل", "المكونات", "مسار التنقل"]
    } else {
        ["Home", "Workspace", "Components", "Breadcrumb"]
    }
}

fn path<'a>(depth: usize, rtl: bool) -> BreadcrumbModel<'a, Message> {
    BreadcrumbModel::new(
        labels(rtl)
            .into_iter()
            .enumerate()
            .take(depth + 1)
            .map(|(index, label)| {
                if index == depth {
                    Item::current(index as u64 + 1, label)
                } else {
                    Item::link(index as u64 + 1, label, Message::Navigate(index))
                }
            })
            .collect(),
    )
    .expect("fixed keyed path with a terminal current page")
}

fn grouped<'a>(
    options: BreadcrumbOptions<'a>,
    width: f32,
    id: u64,
    rtl: bool,
) -> Widget<'a, Message> {
    let names = labels(rtl);
    let model = BreadcrumbModel::new(vec![
        Item::link(1, names[0], Message::Navigate(0)),
        Item::group(
            2,
            names[1],
            vec![
                DropdownMenuEntry::item("Personal workspace", Message::Navigate(1)),
                DropdownMenuEntry::submenu(
                    "Team workspaces",
                    vec![
                        DropdownMenuEntry::item("Design system", Message::Navigate(2)),
                        DropdownMenuEntry::item("Documentation", Message::Navigate(2)),
                    ],
                ),
                DropdownMenuEntry::disabled_item("Archived workspace"),
            ],
        ),
        Item::link(
            3,
            "Component library and documentation",
            Message::Navigate(2),
        ),
        Item::link(4, "Navigation patterns", Message::Navigate(2)),
        Item::current(5, names[3]),
    ])
    .expect("fixed grouped breadcrumb");
    Widget::breadcrumb(model, options, responsive_width(width, Dimension::auto())).with_id(id)
}

fn text<'a>(content: &str) -> Widget<'a, Message> {
    Widget::Text {
        content: content.to_owned(),
        size: 14.0,
        style: Style::default(),
        color: None,
    }
}
fn title<'a>(content: &str) -> Widget<'a, Message> {
    Widget::heading(HeadingLevel::H2, content, Style::default())
}

pub fn run() {
    RutterRunner::<BreadcrumbDemo<false>>::run();
}
pub fn run_rtl() {
    RutterRunner::<BreadcrumbDemo<true>>::run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rutter::layout::{RutterContext, build_taffy_tree_with_direction, compute_layout};
    use rutter::skia_safe::Rect as SkiaRect;
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    fn breadcrumb_bounds(
        widget: &Widget<'_, Message>,
        tree: &TaffyTree<RutterContext>,
        node: NodeId,
        parent: (f32, f32),
        out: &mut Vec<SkiaRect>,
    ) {
        if let Widget::Disabled { child } = widget {
            breadcrumb_bounds(child, tree, node, parent, out);
            return;
        }
        let bounds = tree.layout(node).unwrap();
        let origin = (parent.0 + bounds.location.x, parent.1 + bounds.location.y);
        let nodes = tree.children(node).unwrap();
        match widget {
            Widget::Breadcrumb { .. } => out.push(SkiaRect::from_xywh(
                origin.0,
                origin.1,
                bounds.size.width,
                bounds.size.height,
            )),
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                for (child, node) in children.iter().zip(nodes) {
                    breadcrumb_bounds(child, tree, node, origin, out);
                }
            }
            Widget::ScrollView { child, .. } | Widget::Container { child, .. } => {
                breadcrumb_bounds(child, tree, nodes[0], origin, out)
            }
            _ => {}
        }
    }

    fn assert_demo<const RTL: bool>(width: u32, theme: ExampleTheme) {
        let mut state = State { theme, depth: 3 };
        let view = BreadcrumbDemo::<RTL>::view(&mut state);
        let fonts = Rc::new(RefCell::new(FontSystem::new()));
        let mut tree = TaffyTree::new();
        let root = build_taffy_tree_with_direction(
            &mut tree,
            &view,
            fonts.clone(),
            &HashMap::new(),
            BreadcrumbDemo::<RTL>::locale().direction(),
        );
        compute_layout(
            &mut tree,
            root,
            winit::dpi::PhysicalSize::new(width, 180),
            fonts,
            &rutter::render::RichTextRenderer::default(),
        );
        let mut bounds = Vec::new();
        breadcrumb_bounds(&view, &tree, root, (0.0, 0.0), &mut bounds);
        assert_eq!(bounds.len(), 5);
        for rect in &bounds {
            assert!(rect.left >= 0.0 && rect.right <= width as f32 + 1.0);
            assert!(rect.width() > 0.0 && rect.height() >= 32.0);
        }
        for pair in bounds.windows(2) {
            assert!(pair[0].bottom < pair[1].top);
        }
    }

    #[test]
    fn breadcrumb_demo_reflows_narrow_and_desktop_in_short_viewports_both_themes_and_directions() {
        for width in [320, 800] {
            for theme in [ExampleTheme::Light, ExampleTheme::Dark] {
                assert_demo::<false>(width, theme);
                assert_demo::<true>(width, theme);
            }
        }
    }
}
