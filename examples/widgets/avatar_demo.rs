// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{
    layout::{flow, page, responsive_width, section},
    theme_selector::{ExampleTheme, example_theme_selector},
};
use rutter::skia_safe::Color;
use rutter::spacing;
use rutter::{
    AppLogic, Avatar, AvatarGroup, AvatarMember, AvatarSize, DropdownMenuEntry as Entry,
    HeadingLevel, RutterRunner, Theme, Widget,
};
use taffy::prelude::*;

// Existing landscape fixture stands in for an application-supplied profile.
const PROFILE: &[u8] = include_bytes!("yosemite_falls_badge.jpg");
const SIZES: [AvatarSize; 5] = [
    AvatarSize::Small,
    AvatarSize::Medium,
    AvatarSize::Large,
    AvatarSize::ExtraLarge,
    AvatarSize::Hero,
];
const SIZE_LABELS: [&str; SIZES.len()] = ["Small", "Medium", "Large", "Extra Large", "Hero"];
pub struct AvatarDemo<const RTL: bool>;
pub struct State {
    theme: ExampleTheme,
    enabled: bool,
    size_index: usize,
    notifications: bool,
    destination: &'static str,
    actions: usize,
}
#[derive(Debug, Clone)]
pub enum Message {
    Theme(ExampleTheme),
    Enabled(bool),
    SizeChanged(usize),
    Notifications,
    Profile,
    Settings,
    SignOut,
}

impl<const RTL: bool> AppLogic for AvatarDemo<RTL> {
    type State = State;
    type Message = Message;
    fn new(_: &mut rutter::cosmic_text::FontSystem) -> State {
        State {
            theme: ExampleTheme::Dark,
            enabled: true,
            size_index: 2,
            notifications: true,
            destination: "Overview",
            actions: 0,
        }
    }
    fn view(state: &mut State) -> Widget<'_, Message> {
        page(
            "Avatar",
            Widget::Column {
                children: vec![
                    example_theme_selector(state.theme, Message::Theme),
                    title(HeadingLevel::H1, "User avatars"),
                    text(
                        "Borrowed profile images, alternate images, explicit initials and a silhouette. Images use a circular center-cover crop; the landscape is an illustrative local fixture.",
                    ),
                    section(vec![
                        title(HeadingLevel::H2, "Sizes"),
                        Widget::Row {
                            children: SIZES
                                .into_iter()
                                .map(|size| {
                                    portrait(user("Ana Silva").with_image(PROFILE).with_size(size))
                                })
                                .collect(),
                            style: flow(),
                        },
                    ]),
                    section(vec![
                        title(HeadingLevel::H2, "Fallbacks and metadata"),
                        Widget::Row {
                            children: vec![
                                portrait(
                                    user("Ana Silva")
                                        .with_image(b"corrupt primary")
                                        .with_alternate_image(PROFILE),
                                ),
                                portrait(
                                    user("Bruno Costa")
                                        .with_image(b"corrupt primary")
                                        .with_initials("BC")
                                        .unwrap(),
                                ),
                                portrait(user("Silhouette fallback")),
                                portrait(
                                    user("Carla Dias")
                                        .with_initials("CD")
                                        .unwrap()
                                        .with_status(Color::from_rgb(52, 168, 83), "Available")
                                        .unwrap(),
                                ),
                                portrait(
                                    user("Daniel Oliveira · القاهرة 東京")
                                        .with_initials("DO")
                                        .unwrap()
                                        .with_status(Color::from_rgb(220, 150, 40), "Away")
                                        .unwrap()
                                        .with_notifications(128, "unread notifications")
                                        .unwrap(),
                                ),
                            ],
                            style: flow(),
                        },
                    ]),
                    section(vec![
                        title(HeadingLevel::H2, "Avatar groups"),
                        text(
                            "Equal peers have an 8px gap and wrap at narrow widths. The explicit limit shows three members; the second group hides its additional-member counter.",
                        ),
                        Widget::avatar_group(team(true), Style::default()).with_id(950),
                        Widget::avatar_group(team(false), Style::default()).with_id(951),
                    ]),
                    section(vec![
                        title(HeadingLevel::H2, "User actions"),
                        Widget::Checkbox {
                            checked: state.enabled,
                            on_change: Message::Enabled,
                            label: "Enable user menu",
                            style: Style::default(),
                        },
                        Widget::select(
                            &SIZE_LABELS,
                            state.size_index,
                            Message::SizeChanged,
                            responsive_width(240.0, Dimension::auto()),
                            "Avatar size",
                            "Choose a size",
                        )
                        .with_id(953),
                        Widget::avatar_menu(
                            user("Ana Silva")
                                .with_size(SIZES[state.size_index])
                                .with_image(PROFILE)
                                .with_status(Color::from_rgb(52, 168, 83), "Available")
                                .unwrap()
                                .with_notifications(
                                    if state.notifications { 8 } else { 0 },
                                    "unread notifications",
                                )
                                .unwrap(),
                            vec![
                                Entry::item("View profile", Message::Profile),
                                Entry::checkbox(
                                    "Notifications",
                                    state.notifications,
                                    Message::Notifications,
                                ),
                                Entry::submenu(
                                    "Account",
                                    vec![
                                        Entry::item("Settings", Message::Settings),
                                        Entry::separator(),
                                        Entry::item("Sign out", Message::SignOut),
                                    ],
                                ),
                            ],
                            Style {
                                align_self: Some(AlignSelf::FlexStart),
                                ..Default::default()
                            },
                        )
                        .with_id(952)
                        .enabled(state.enabled),
                        text(&format!(
                            "Current page: {} · Actions: {}",
                            state.destination, state.actions
                        )),
                        text(
                            "Tab reaches the user menu once; Enter, Space or ArrowDown opens it. Use arrow keys, Enter and Escape for actions and submenus. Disabled portraits keep their full accessible metadata. Run `cargo run -- avatar_rtl` to inspect logical-end badges and group order.",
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
            Message::Enabled(enabled) => state.enabled = enabled,
            Message::SizeChanged(index) if index < SIZES.len() => state.size_index = index,
            Message::SizeChanged(_) => {}
            Message::Notifications => {
                state.notifications = !state.notifications;
                state.actions += 1;
            }
            Message::Profile => {
                state.destination = "Profile";
                state.actions += 1;
            }
            Message::Settings => {
                state.destination = "Settings";
                state.actions += 1;
            }
            Message::SignOut => {
                state.destination = "Signed out";
                state.actions += 1;
            }
        }
    }
    fn theme_for(state: &State) -> Theme {
        state.theme.resolve()
    }
    fn locale() -> rutter::Locale {
        rutter::Locale::parse(if RTL { "ar" } else { "en-US" }).unwrap()
    }
}
fn user(name: &str) -> Avatar<'_> {
    Avatar::new(name).expect("nonblank demo user")
}
fn portrait(avatar: Avatar<'_>) -> Widget<'_, Message> {
    Widget::avatar(
        avatar,
        Style {
            flex_shrink: 0.0,
            ..Default::default()
        },
    )
}
fn team(counter: bool) -> AvatarGroup<'static> {
    AvatarGroup::new(
        "Project team",
        [
            "Ana Silva",
            "Bruno Costa",
            "Carla Dias",
            "Daniel Oliveira",
            "Eva Santos",
        ]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            AvatarMember::new(
                index as u64 + 1,
                user(name)
                    .with_initials(["AS", "BC", "CD", "DO", "ES"][index])
                    .unwrap(),
            )
            .unwrap()
        })
        .collect(),
    )
    .unwrap()
    .with_visible_limit(3)
    .unwrap()
    .with_size(AvatarSize::Medium)
    .with_counter(counter)
}
fn text<'a>(content: &str) -> Widget<'a, Message> {
    Widget::Text {
        content: content.to_owned(),
        style: Style::default(),
        color: None,
        size: 14.0,
    }
}
fn title<'a>(level: HeadingLevel, content: &str) -> Widget<'a, Message> {
    Widget::heading(level, content, Style::default())
}
pub fn run() {
    RutterRunner::<AvatarDemo<false>>::run();
}
pub fn run_rtl() {
    RutterRunner::<AvatarDemo<true>>::run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rutter::layout::{RutterContext, build_taffy_tree_with_direction, compute_layout};
    use rutter::skia_safe::{Point, Rect as Bounds};
    fn inspect(
        widget: &Widget<'_, Message>,
        tree: &TaffyTree<RutterContext>,
        node: NodeId,
        parent: Point,
        faces: &mut Vec<Bounds>,
    ) {
        if let Widget::Disabled { child } = widget {
            return inspect(child, tree, node, parent, faces);
        }
        let layout = tree.layout(node).unwrap();
        let origin = Point::new(parent.x + layout.location.x, parent.y + layout.location.y);
        let nodes = tree.children(node).unwrap();
        match widget {
            Widget::Avatar { .. } | Widget::AvatarGroup { .. } => {
                assert!(layout.size.width > 0.0 && layout.size.height >= 24.0);
                faces.push(Bounds::from_xywh(
                    origin.x,
                    origin.y,
                    layout.size.width,
                    layout.size.height,
                ));
            }
            Widget::Row { children, .. } | Widget::Column { children, .. } => {
                for (child, node) in children.iter().zip(nodes) {
                    inspect(child, tree, node, origin, faces);
                }
            }
            Widget::Container { child, .. } | Widget::ScrollView { child, .. } => {
                inspect(child, tree, nodes[0], origin, faces)
            }
            _ => {}
        }
    }
    fn responsive<const RTL: bool>() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(
            rutter::cosmic_text::FontSystem::new(),
        ));
        let renderer = rutter::render::RichTextRenderer::default();
        for width in [320, 800] {
            for theme in [ExampleTheme::Dark, ExampleTheme::Light] {
                let mut state = AvatarDemo::<RTL>::new(&mut fonts.borrow_mut());
                state.theme = theme;
                state.size_index = if width == 320 { 4 } else { 0 };
                let expected_trigger_size = SIZES[state.size_index].diameter();
                let widget = AvatarDemo::<RTL>::view(&mut state);
                let mut tree = TaffyTree::new();
                let root = build_taffy_tree_with_direction(
                    &mut tree,
                    &widget,
                    fonts.clone(),
                    &std::collections::HashMap::new(),
                    AvatarDemo::<RTL>::locale().direction(),
                );
                compute_layout(
                    &mut tree,
                    root,
                    winit::dpi::PhysicalSize::new(width, 180),
                    fonts.clone(),
                    &renderer,
                );
                let mut faces = Vec::new();
                inspect(&widget, &tree, root, Point::default(), &mut faces);
                assert_eq!(faces.len(), 13);
                for (bounds, size) in faces.iter().zip(SIZES) {
                    assert_eq!(
                        (bounds.width(), bounds.height()),
                        (size.diameter(), size.diameter())
                    );
                }
                let trigger = faces.last().unwrap();
                assert_eq!(
                    (trigger.width(), trigger.height()),
                    (expected_trigger_size, expected_trigger_size)
                );
                for face in &faces {
                    assert!(
                        face.left >= -1.0 && face.right <= width as f32 + 1.0,
                        "{face:?}"
                    );
                }
                for (index, face) in faces.iter().enumerate() {
                    for peer in &faces[index + 1..] {
                        assert!(
                            face.right <= peer.left + 1.0
                                || peer.right <= face.left + 1.0
                                || face.bottom <= peer.top + 1.0
                                || peer.bottom <= face.top + 1.0
                        );
                    }
                }
                assert!(
                    faces.last().unwrap().bottom > 180.0,
                    "short viewport retains reachable document height"
                );
            }
        }
    }
    #[test]
    fn avatar_demo_responsive_ltr() {
        responsive::<false>();
    }
    #[test]
    fn avatar_demo_responsive_rtl() {
        responsive::<true>();
    }
}
