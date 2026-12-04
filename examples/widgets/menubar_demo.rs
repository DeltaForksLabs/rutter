// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{
    layout::{page, responsive_width, section},
    theme_selector::{ExampleTheme, example_theme_selector},
};
use rutter::spacing;
use rutter::{
    AppLogic, DropdownMenuEntry as Entry, HeadingLevel, MenubarMenu, MenubarModel, MenubarOptions,
    MenubarRadioGroup, MenubarRadioItem, RutterRunner, Theme, Widget,
};
use taffy::prelude::*;

const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path fill="#598de8" d="M2 1h8l4 4v10H2z"/><path fill="white" d="M4 7h8v1H4zm0 3h8v1H4z"/></svg>"##;

pub struct MenubarDemo<const RTL: bool>;
pub struct State {
    theme: ExampleTheme,
    grid: bool,
    density: u64,
    last_command: &'static str,
}
#[derive(Clone, Debug)]
pub enum Message {
    Theme(ExampleTheme),
    Grid(bool),
    Density(u64),
    Command(&'static str),
}

impl<const RTL: bool> AppLogic for MenubarDemo<RTL> {
    type State = State;
    type Message = Message;
    fn new(_: &mut cosmic_text::FontSystem) -> State {
        State {
            theme: ExampleTheme::Dark,
            grid: true,
            density: 1,
            last_command: "Ready",
        }
    }
    fn view(state: &mut State) -> Widget<'_, Message> {
        let options = MenubarOptions::default().with_label(if RTL {
            "قائمة التطبيق"
        } else {
            "Editor commands"
        });
        page(
            "Menubar",
            Widget::Column {
                children: vec![
                    example_theme_selector(state.theme, Message::Theme),
                    Widget::heading(HeadingLevel::H1, "Menubar", Style::default()),
                    text(
                        "One horizontal menu system: commands, controlled checkboxes, exclusive radio choices, icons and nested submenus.",
                    ),
                    section(vec![
                        Widget::heading(HeadingLevel::H2, "Editor", Style::default()),
                        Widget::menubar(
                            model(state, RTL),
                            options,
                            responsive_width(760.0, Dimension::auto()),
                        )
                        .with_id(940),
                        text(&format!(
                            "Grid: {} · Density: {} · Last command: {}",
                            state.grid, state.density, state.last_command
                        )),
                    ]),
                    section(vec![
                        Widget::heading(
                            HeadingLevel::H2,
                            "Locally constrained bar",
                            Style::default(),
                        ),
                        text(
                            "This bar has a 240px row. Inline scroll buttons and arrow keys reveal full-sized triggers without wrapping.",
                        ),
                        Widget::menubar(
                            model(state, RTL),
                            options,
                            responsive_width(240.0, Dimension::auto()),
                        )
                        .with_id(941),
                    ]),
                    section(vec![
                        Widget::heading(HeadingLevel::H2, "Disabled", Style::default()),
                        Widget::menubar(
                            model(state, RTL),
                            options,
                            responsive_width(760.0, Dimension::auto()),
                        )
                        .with_id(942)
                        .enabled(false),
                    ]),
                    text(
                        "Tab enters/exits the bar. Left/Right roves (mirrored in RTL); Home/End selects an endpoint. Inline scroll buttons reveal overflow by pointer without selecting a menu. Enter/Space/Down opens; Up opens at the last item. Submenu arrows take precedence. Escape returns one level. Hover switches siblings only while a menu is open. Run `cargo run -- menubar_rtl` for Arabic triggers.",
                    ),
                ],
                style: Style {
                    gap: Size::length(spacing::XL),
                    ..Default::default()
                },
            },
        )
    }
    fn update(state: &mut State, message: Message, _: &mut arboard::Clipboard) {
        match message {
            Message::Theme(theme) => state.theme = theme,
            Message::Grid(checked) => state.grid = checked,
            Message::Density(key) => state.density = key,
            Message::Command(command) => state.last_command = command,
        }
    }
    fn theme_for(state: &State) -> Theme {
        state.theme.resolve()
    }
    fn locale() -> rutter::i18n::Locale {
        rutter::i18n::Locale::parse(if RTL { "ar" } else { "en-US" }).expect("fixed demo locale")
    }
}

fn model<'a>(state: &State, rtl: bool) -> MenubarModel<'a, Message> {
    let mut view = vec![
        Entry::checkbox(
            "Show grid / إظهار الشبكة",
            state.grid,
            Message::Grid(!state.grid),
        )
        .with_key(101)
        .with_svg_icon(ICON),
        Entry::separator(),
    ];
    view.extend(
        MenubarRadioGroup::new(
            10,
            "Density / الكثافة",
            state.density,
            vec![
                MenubarRadioItem::new(1, "Comfortable", Message::Density(1)),
                MenubarRadioItem::new(2, "Compact", Message::Density(2)),
                MenubarRadioItem::disabled(3, "Touch (unavailable)"),
            ],
        )
        .expect("fixed exclusive density group")
        .into_entries(),
    );
    MenubarModel::new(vec![
        MenubarMenu::new(
            1,
            if rtl { "ملف" } else { "File" },
            vec![
                Entry::item("New document", Message::Command("New"))
                    .with_svg_icon(ICON)
                    .with_shortcut("Ctrl+N"),
                Entry::submenu(
                    "Export",
                    vec![
                        Entry::submenu(
                            "Image",
                            vec![
                                Entry::item("PNG", Message::Command("Export PNG")),
                                Entry::item("SVG", Message::Command("Export SVG")),
                            ],
                        ),
                        Entry::item("PDF", Message::Command("Export PDF")),
                    ],
                ),
                Entry::separator(),
                Entry::disabled_item("Print (no printer)"),
            ],
        ),
        MenubarMenu::new(
            2,
            if rtl { "تحرير" } else { "Edit" },
            vec![
                Entry::item("Undo", Message::Command("Undo")).with_shortcut("Ctrl+Z"),
                Entry::item("Copy", Message::Command("Copy")),
            ],
        ),
        MenubarMenu::new(3, if rtl { "عرض" } else { "View" }, view),
        MenubarMenu::new(
            4,
            if rtl {
                "أدوات متقدمة"
            } else {
                "Advanced tools"
            },
            vec![Entry::item("Inspect", Message::Command("Inspect"))],
        ),
        MenubarMenu::new(
            5,
            if rtl { "مساعدة" } else { "Help" },
            vec![Entry::item(
                "Documentation",
                Message::Command("Documentation"),
            )],
        ),
        MenubarMenu::new(6, "Unavailable", Vec::new()).enabled(false),
    ])
    .expect("fixed keyed menus")
}
fn text<'a>(content: &str) -> Widget<'a, Message> {
    Widget::Text {
        content: content.to_owned(),
        size: 14.0,
        style: Style::default(),
        color: None,
    }
}
pub fn run() {
    RutterRunner::<MenubarDemo<false>>::run();
}
pub fn run_rtl() {
    RutterRunner::<MenubarDemo<true>>::run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rutter::layout::{RutterContext, build_taffy_tree_with_direction, compute_layout};
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    fn bars(
        widget: &Widget<'_, Message>,
        tree: &TaffyTree<RutterContext>,
        node: NodeId,
        parent: (f32, f32),
        out: &mut Vec<rutter::skia_safe::Rect>,
    ) {
        if let Widget::Disabled { child } = widget {
            bars(child, tree, node, parent, out);
            return;
        }
        let layout = tree.layout(node).unwrap();
        let origin = (parent.0 + layout.location.x, parent.1 + layout.location.y);
        let nodes = tree.children(node).unwrap();
        match widget {
            Widget::Menubar { .. } => out.push(rutter::skia_safe::Rect::from_xywh(
                origin.0,
                origin.1,
                layout.size.width,
                layout.size.height,
            )),
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                for (child, node) in children.iter().zip(nodes) {
                    bars(child, tree, node, origin, out);
                }
            }
            Widget::ScrollView { child, .. } | Widget::Container { child, .. } => {
                bars(child, tree, nodes[0], origin, out)
            }
            _ => {}
        }
    }
    fn assert_demo<const RTL: bool>(width: u32, theme: ExampleTheme) {
        let mut state = State {
            theme,
            grid: true,
            density: 2,
            last_command: "Ready",
        };
        let view = MenubarDemo::<RTL>::view(&mut state);
        let fonts = Rc::new(RefCell::new(cosmic_text::FontSystem::new()));
        let mut tree = TaffyTree::new();
        let root = build_taffy_tree_with_direction(
            &mut tree,
            &view,
            fonts.clone(),
            &HashMap::new(),
            MenubarDemo::<RTL>::locale().direction(),
        );
        compute_layout(
            &mut tree,
            root,
            winit::dpi::PhysicalSize::new(width, 180),
            fonts,
            &rutter::render::RichTextRenderer::default(),
        );
        let mut bounds = Vec::new();
        bars(&view, &tree, root, (0.0, 0.0), &mut bounds);
        assert_eq!(bounds.len(), 3);
        for rect in &bounds {
            assert!(
                rect.left >= 0.0
                    && rect.right <= width as f32 + 1.0
                    && rect.width() > 0.0
                    && rect.height() >= 32.0
            );
        }
        for pair in bounds.windows(2) {
            assert!(pair[0].bottom + spacing::LG <= pair[1].top);
        }
    }
    #[test]
    fn menubar_demo_has_bounded_nonoverlapping_sections_at_320_800_short_viewport_both_themes_and_directions()
     {
        for width in [320, 800] {
            for theme in [ExampleTheme::Light, ExampleTheme::Dark] {
                assert_demo::<false>(width, theme);
                assert_demo::<true>(width, theme);
            }
        }
    }
}
