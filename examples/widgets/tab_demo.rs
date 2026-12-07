use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use rutter::{
    AppLogic, HeadingLevel, LayoutDirection, RutterRunner, TabBarOptions, TabItem, TabOrientation,
    TabVariant, Theme, Widget,
};
use taffy::prelude::*;

use super::layout::{page_with_document_gutter, responsive_width, section};
use super::theme_selector::{ExampleTheme, example_theme_selector};

const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path fill="#62a4e8" d="M2 2h5v5H2zm7 0h5v5H9zM2 9h5v5H2zm7 0h5v5H9z"/></svg>"##;
const PROFILE: &[&str] = &["Profile", "Preferences", "Security"];
const WORKSPACE: &[TabItem<'static>] = &[
    TabItem::new("Home").with_svg_icon(ICON),
    TabItem::new("Library").with_svg_icon(ICON),
    TabItem::new("Billing").with_svg_icon(ICON).disabled(true),
    TabItem::new("Projects"),
    TabItem::new("Activity"),
    TabItem::new("Notifications"),
    TabItem::new("Reports"),
    TabItem::new("Integrations"),
    TabItem::new("Administration settings"),
    TabItem::new("Archive"),
];

#[derive(Default)]
pub struct TabDemoState {
    theme: ExampleTheme,
    profile: usize,
    workspace: usize,
    settings: usize,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Theme(ExampleTheme),
    Profile(usize),
    Workspace(usize),
    Settings(usize),
}

pub struct TabDemo<const RTL: bool = false>;

fn heading<'a>(title: &str) -> Widget<'a, Msg> {
    Widget::heading(HeadingLevel::H2, title.to_owned(), Style::default())
}

fn line<'a>(content: impl Into<String>) -> Widget<'a, Msg> {
    Widget::Text {
        content: content.into(),
        color: None,
        size: 14.0,
        style: Style::default(),
    }
}

impl<const RTL: bool> AppLogic for TabDemo<RTL> {
    type State = TabDemoState;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Self::State {
        TabDemoState::default()
    }

    fn view(s: &mut TabDemoState) -> Widget<'_, Msg> {
        let direction = if RTL {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        };
        let horizontal = responsive_width(760.0, Dimension::length(44.0));
        page_with_document_gutter(
            "Tabs",
            Widget::Column {
                style: Style::default(),
                children: vec![
                    example_theme_selector(s.theme, Msg::Theme),
                    section(vec![
                        heading("Profile · Line"),
                        Widget::tab_bar(PROFILE, s.profile, Msg::Profile, horizontal.clone())
                            .with_id(50),
                        line(format!("Selected panel: {}", PROFILE[s.profile])),
                    ])
                    .with_direction(direction),
                    section(vec![
                        heading("Workspace · Pill"),
                        line(
                            "Scroll over the tabs to see more, or use the arrow keys, Home and End",
                        ),
                        Widget::tab_bar_configured(
                            WORKSPACE,
                            s.workspace,
                            Msg::Workspace,
                            TabBarOptions {
                                variant: TabVariant::Pill,
                                ..Default::default()
                            },
                            horizontal,
                        )
                        .with_id(51),
                        line(format!(
                            "Selected panel: {}",
                            WORKSPACE[s.workspace].label()
                        )),
                    ])
                    .with_direction(direction),
                    section(vec![
                        heading("Settings · Vertical"),
                        Widget::Row {
                            style: Style {
                                flex_wrap: FlexWrap::Wrap,
                                gap: Size::length(spacing::LG),
                                ..Default::default()
                            },
                            children: vec![
                                Widget::tab_bar_configured(
                                    WORKSPACE,
                                    s.settings,
                                    Msg::Settings,
                                    TabBarOptions {
                                        orientation: TabOrientation::Vertical,
                                        variant: TabVariant::Line,
                                    },
                                    responsive_width(176.0, Dimension::length(128.0)),
                                )
                                .with_id(52),
                                line(format!("Selected panel: {}", WORKSPACE[s.settings].label())),
                            ],
                        },
                    ])
                    .with_direction(direction),
                ],
            },
            spacing::MD,
        )
    }

    fn update(s: &mut TabDemoState, msg: Msg, _: &mut Clipboard) {
        match msg {
            Msg::Theme(theme) => s.theme = theme,
            Msg::Profile(index) => s.profile = index,
            Msg::Workspace(index) => s.workspace = index,
            Msg::Settings(index) => s.settings = index,
        }
    }

    fn theme_for(state: &Self::State) -> Theme {
        state.theme.resolve()
    }
}

pub fn run() {
    RutterRunner::<TabDemo>::run();
}

pub fn run_rtl() {
    RutterRunner::<TabDemo<true>>::run();
}

#[cfg(test)]
mod page_tests {
    use super::TabDemo;

    #[test]
    fn page_reflows_and_retains_a_reachable_document() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(cosmic_text::FontSystem::new()));
        super::super::layout::test_support::assert_application::<TabDemo>(&fonts);
        super::super::layout::test_support::assert_application::<TabDemo<true>>(&fonts);
    }

    #[test]
    fn starts_dark_with_a_theme_selector() {
        super::super::theme_selector::test_support::assert_single_window_theme::<TabDemo>();
        super::super::theme_selector::test_support::assert_single_window_theme::<TabDemo<true>>();
    }
}
