// ============================================================
// Rutter Framework - demos/popover_demo.rs
// Demo isolada de Widget::Popover.
// Exercita overlay generico ancorado, clique externo e conteudo interativo.
// ============================================================

use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use taffy::prelude::*;

use rutter::{AppLogic, ButtonVariant, RutterRunner, Theme, Widget};

use super::{
    layout::{disabled_checkbox, responsive_width},
    theme_selector::{ExampleTheme, example_theme_selector},
};

pub struct PopoverDemoState {
    pub theme: ExampleTheme,
    pub open: bool,
    disabled: bool,
    pub selected: &'static str,
    pub last_action: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    ThemeChanged(ExampleTheme),
    SetDisabled(bool),
    Toggle,
    Close,
    Pick(&'static str),
    Apply,
}

pub struct PopoverDemo;

impl AppLogic for PopoverDemo {
    type State = PopoverDemoState;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Self::State {
        PopoverDemoState {
            theme: ExampleTheme::Dark,
            open: false,
            disabled: false,
            selected: "Amber",
            last_action: "Open the popover and pick an option.".into(),
        }
    }

    fn view<'a>(s: &'a mut PopoverDemoState) -> Widget<'a, Msg> {
        let root = Style {
            flex_direction: FlexDirection::Column,
            align_items: Some(AlignItems::Stretch),
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::percent(1.0),
            },
            padding: Rect::length(spacing::XL),
            gap: Size::length(spacing::LG),
            ..Default::default()
        };

        let anchor_style = responsive_width(190.0, Dimension::length(40.0));

        let popup_style = responsive_width(320.0, Dimension::auto());

        let popover_style = responsive_width(320.0, Dimension::auto());

        let popup_content_style = Style {
            flex_direction: FlexDirection::Column,
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            padding: Rect::length(spacing::LG),
            gap: Size::length(spacing::MD),
            ..Default::default()
        };

        let row_style = Style {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            gap: Size::length(spacing::MD),
            ..Default::default()
        };

        let option_button = |label: &'static str| Widget::Button {
            text: label,
            on_press: Msg::Pick(label),
            style: responsive_width(104.0, Dimension::length(36.0)),
            color: None,
            variant: ButtonVariant::Ghost,
        };

        let anchor = Widget::Button {
            text: if s.open {
                "Close popover"
            } else {
                "Open popover"
            },
            on_press: Msg::Toggle,
            style: anchor_style.clone(),
            color: None,
            variant: ButtonVariant::Primary,
        };

        let content = Widget::Column {
            style: popup_content_style,
            children: vec![
                Widget::Text {
                    content: "Generic dropdown content".into(),
                    color: None,
                    size: 16.0,
                    style: Style::default(),
                },
                Widget::Text {
                    content: format!("Selected palette: {}", s.selected),
                    color: None,
                    size: 13.0,
                    style: Style::default(),
                },
                Widget::Row {
                    style: row_style,
                    children: vec![
                        option_button("Amber"),
                        option_button("Cyan"),
                        option_button("Graphite"),
                    ],
                },
                Widget::Button {
                    text: "Apply selection",
                    on_press: Msg::Apply,
                    style: responsive_width(160.0, Dimension::length(36.0)),
                    color: None,
                    variant: ButtonVariant::Primary,
                },
            ],
        };

        super::layout::page(
            "Popover",
            Widget::Column {
                style: root,
                children: vec![
                    example_theme_selector(s.theme, Msg::ThemeChanged),
                    Widget::Text {
                        content: "Popover Demo".into(),
                        color: None,
                        size: 22.0,
                        style: Style::default(),
                    },
                    Widget::Text {
                        content:
                            "The floating panel is measured by Taffy and clamped to the viewport."
                                .into(),
                        color: None,
                        size: 13.0,
                        style: Style::default(),
                    },
                    disabled_checkbox("Disable popover", s.disabled, Msg::SetDisabled),
                    Widget::popover(
                        s.open,
                        anchor,
                        content,
                        Some(Msg::Close),
                        popover_style,
                        popup_style,
                    )
                    .with_id(910)
                    .enabled(!s.disabled),
                    Widget::Text {
                        content: s.last_action.clone(),
                        color: None,
                        size: 13.0,
                        style: Style::default(),
                    },
                ],
            },
        )
    }

    fn update(s: &mut PopoverDemoState, msg: Msg, _: &mut Clipboard) {
        match msg {
            Msg::ThemeChanged(theme) => s.theme = theme,
            Msg::SetDisabled(disabled) => {
                s.disabled = disabled;
                if disabled {
                    // Do not reopen a previously open popup on re-enable.
                    s.open = false;
                }
            }
            Msg::Toggle => s.open = !s.open,
            Msg::Close => s.open = false,
            Msg::Pick(value) => {
                s.selected = value;
                s.last_action = format!("Picked {value} from the popover.");
            }
            Msg::Apply => {
                s.open = false;
                s.last_action = format!("Applied {}.", s.selected);
            }
        }
    }

    fn theme_for(state: &Self::State) -> Theme {
        state.theme.resolve()
    }
}

pub fn run() {
    RutterRunner::<PopoverDemo>::run();
}

#[cfg(test)]
mod page_tests {
    use super::PopoverDemo;

    #[test]
    fn page_reflows_and_retains_a_reachable_document() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(cosmic_text::FontSystem::new()));
        super::super::layout::test_support::assert_application::<PopoverDemo>(&fonts);
    }

    #[test]
    fn starts_dark_with_a_theme_selector() {
        super::super::theme_selector::test_support::assert_single_window_theme::<PopoverDemo>();
    }
}
