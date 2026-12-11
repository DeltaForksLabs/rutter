// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use rutter::{
    AppLogic, ChangeCallback, FileTreeAvailability, FileTreeEvent, FileTreeItem, FileTreeKey,
    FileTreeKind, FileTreeModel, FileTreeOptions, HeadingLevel, LayoutDirection, RutterRunner,
    Theme, Widget,
};
use taffy::prelude::*;

use super::layout::{disabled_checkbox, page_with_document_gutter, responsive_width, section};
use super::theme_selector::{ExampleTheme, example_theme_selector};

pub struct FileTreeDemo<const RTL: bool = false>;

#[derive(Debug, Clone)]
pub enum Msg {
    Tree(FileTreeEvent),
    Theme(ExampleTheme),
    Protect(bool),
}

pub struct Model {
    tree: FileTreeModel,
    selected: Option<FileTreeKey>,
    opened: Option<FileTreeKey>,
    protect: bool,
    theme: ExampleTheme,
}

fn key(value: u64) -> FileTreeKey {
    FileTreeKey::new(value).unwrap()
}

fn sample() -> FileTreeModel {
    use FileTreeAvailability::{DisabledItem, DisabledSubtree};
    use FileTreeKind::{File, Folder};
    let mut items = vec![
        FileTreeItem::new(key(1), "Rutter project", Folder).with_expanded(true),
        FileTreeItem::new(key(2), "src", Folder)
            .with_parent(key(1))
            .with_expanded(true),
        FileTreeItem::new(key(3), "main.rs", File).with_parent(key(2)),
        FileTreeItem::new(key(4), "generated.rs", File)
            .with_parent(key(2))
            .with_availability(DisabledItem),
        FileTreeItem::new(key(5), "protected", Folder)
            .with_parent(key(1))
            .with_expanded(true)
            .with_availability(DisabledSubtree),
        FileTreeItem::new(key(6), "settings.toml", File).with_parent(key(5)),
        FileTreeItem::new(key(7), "README.md", File).with_parent(key(1)),
        FileTreeItem::new(key(8), "Fixtures", Folder).with_parent(key(1)),
    ];
    items.extend((1..=200).map(|index| {
        FileTreeItem::new(
            key(1000 + index),
            format!("Generated layout fixture {index:03}.json"),
            File,
        )
        .with_parent(key(8))
    }));
    FileTreeModel::try_new(items).expect("demo keys and parents are valid")
}

impl<const RTL: bool> AppLogic for FileTreeDemo<RTL> {
    type State = Model;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Model {
        Model {
            tree: sample(),
            selected: None,
            opened: None,
            protect: true,
            theme: ExampleTheme::default(),
        }
    }

    fn view(model: &mut Model) -> Widget<'_, Msg> {
        let heading = Widget::heading(HeadingLevel::H2, "Project files", Style::default());
        let instructions =
            line("Select a row or use the arrow keys. Press Enter or double-click to open a file.");
        let opened = model
            .opened
            .and_then(|key| model.tree.item(key))
            .map_or_else(
                || "No file opened".to_owned(),
                |item| format!("Opened: {}", item.name()),
            );
        let direction = if RTL {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        };
        page_with_document_gutter(
            "File Tree",
            Widget::Column {
                style: Style {
                    gap: Size::length(spacing::LG),
                    ..Style::default()
                },
                children: vec![
                    example_theme_selector(model.theme, Msg::Theme),
                    section(vec![
                        heading,
                        instructions,
                        disabled_checkbox("Protect sample items", model.protect, Msg::Protect),
                        Widget::file_tree(
                            model.tree.clone(),
                            FileTreeOptions::new("Project files").with_selected(model.selected),
                            ChangeCallback::new(Msg::Tree),
                            responsive_width(640.0, Dimension::length(272.0)),
                        )
                        .with_id(70),
                        line(opened),
                    ])
                    .with_direction(direction),
                ],
            },
            rutter::layout::SCROLLBAR_W + 2.0 + spacing::SM,
        )
    }

    fn update(model: &mut Model, message: Msg, _: &mut Clipboard) {
        match message {
            Msg::Theme(theme) => model.theme = theme,
            Msg::Tree(FileTreeEvent::Select(key)) => model.selected = Some(key),
            Msg::Tree(FileTreeEvent::Open(key)) => model.opened = Some(key),
            Msg::Tree(FileTreeEvent::SetExpanded { key, expanded }) => {
                update_items(model, |item| {
                    if item.key() == key {
                        item.with_expanded(expanded)
                    } else {
                        item
                    }
                });
            }
            Msg::Protect(protect) => {
                model.protect = protect;
                update_items(model, |item| {
                    let availability = match (item.key().get(), protect) {
                        (4, true) => FileTreeAvailability::DisabledItem,
                        (5, true) => FileTreeAvailability::DisabledSubtree,
                        (4 | 5, false) => FileTreeAvailability::Enabled,
                        _ => return item,
                    };
                    item.with_availability(availability)
                });
            }
            Msg::Tree(_) => {}
        }
    }

    fn theme_for(model: &Model) -> Theme {
        model.theme.resolve()
    }
}

fn update_items(model: &mut Model, update: impl FnMut(FileTreeItem) -> FileTreeItem) {
    model.tree = FileTreeModel::try_new(model.tree.items().iter().cloned().map(update).collect())
        .expect("demo updates preserve keys and parent links");
}

fn line<'a>(content: impl Into<String>) -> Widget<'a, Msg> {
    Widget::Text {
        content: content.into(),
        color: None,
        size: 14.0,
        style: Style::default(),
    }
}

pub fn run() {
    RutterRunner::<FileTreeDemo>::run();
}
pub fn run_rtl() {
    RutterRunner::<FileTreeDemo<true>>::run();
}

#[cfg(test)]
mod page_tests {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    use rutter::layout::{build_taffy_tree, compute_layout};
    use rutter::render::RichTextRenderer;
    use winit::dpi::PhysicalSize;

    use super::*;

    #[test]
    fn file_tree_demo_reflows_in_both_directions() {
        let fonts = Rc::new(RefCell::new(FontSystem::new()));
        super::super::layout::test_support::assert_application::<FileTreeDemo>(&fonts);
        super::super::layout::test_support::assert_application::<FileTreeDemo<true>>(&fonts);
        assert_scrollbar_clearance::<false>(&fonts);
        assert_scrollbar_clearance::<true>(&fonts);
    }

    fn assert_scrollbar_clearance<const RTL: bool>(fonts: &Rc<RefCell<FontSystem>>) {
        let mut model = FileTreeDemo::<RTL>::new(&mut fonts.borrow_mut());
        let view = FileTreeDemo::<RTL>::view(&mut model);
        let mut tree = TaffyTree::new();
        let root = build_taffy_tree(&mut tree, &view, fonts.clone(), &HashMap::new());
        compute_layout(
            &mut tree,
            root,
            PhysicalSize::new(320, 450),
            fonts.clone(),
            &RichTextRenderer::default(),
        );
        let page = tree.children(root).unwrap()[1];
        let document = tree.children(page).unwrap()[0];
        let section = tree.children(document).unwrap()[1];
        let page = tree.layout(page).unwrap();
        let document = tree.layout(document).unwrap();
        let section = tree.layout(section).unwrap();
        assert!(document.size.height > page.size.height);
        let track_left = page.size.width - rutter::layout::SCROLLBAR_W - 2.0;
        let section_right = document.location.x + section.location.x + section.size.width;
        assert!(section_right + spacing::SM <= track_left + 1.0);
    }
}
