use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use rutter::{
    AppLogic, ButtonVariant, HeadingLevel, InputState, Kbd, LayoutDirection, Locale, RutterRunner,
    ShortcutEvent, ShortcutKey, ShortcutNamedKey, ShortcutOutcome, Theme, Widget,
};
use taffy::prelude::*;

use super::{
    layout::{flow, page_with_document_gutter, responsive_width, section},
    theme_selector::{ExampleTheme, example_theme_selector},
};

const SAVE: &[&str] = &["Ctrl", "S"];
const SUBMIT: &[&str] = &["Ctrl", "Enter"];

#[derive(Default)]
struct State {
    theme: ExampleTheme,
    command: String,
    status: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Theme(ExampleTheme),
    Save,
    Help,
    Edit(String),
    Submit,
}

struct KbdDemo<const RTL: bool>;

impl<const RTL: bool> AppLogic for KbdDemo<RTL> {
    type State = State;
    type Message = Message;

    fn new(_: &mut FontSystem) -> State {
        State {
            status: "Try a shortcut below.".into(),
            ..State::default()
        }
    }

    fn view(state: &mut State) -> Widget<'_, Message> {
        page_with_document_gutter(
            "Keyboard shortcuts",
            Widget::Column {
                style: Style::default(),
                children: vec![
                    example_theme_selector(state.theme, Message::Theme),
                    text(
                        "Keycaps describe a shortcut. The application decides which keys activate it.",
                    ),
                    section(vec![
                        heading("Keycaps"),
                        Widget::Row {
                            style: flow(),
                            children: vec![
                                Widget::kbd("Esc", Style::default()),
                                Widget::kbd_group(&["Ctrl", "Shift", "P"], Style::default()),
                                Widget::kbd_group(&["Alt", "Tab"], Style::default())
                                    .with_direction(LayoutDirection::Ltr),
                            ],
                        },
                    ]),
                    section(vec![
                        heading("Button and input addon"),
                        save_button(),
                        command_field(state),
                    ]),
                    section(vec![
                        heading("Tooltip"),
                        help_tooltip(),
                        text(&state.status),
                    ]),
                ],
            },
            spacing::MD,
        )
    }

    fn update(state: &mut State, message: Message, _: &mut Clipboard) {
        match message {
            Message::Theme(theme) => state.theme = theme,
            Message::Save => state.status = "Saved the demo command.".into(),
            Message::Help => state.status = "Use Ctrl + S to save or Ctrl + Enter to run.".into(),
            Message::Edit(value) => state.command = value,
            Message::Submit => state.status = format!("Ran: {}", state.command.trim()),
        }
    }

    fn theme_for(state: &State) -> Theme {
        state.theme.resolve()
    }

    fn locale() -> Locale {
        Locale::parse(if RTL { "ar" } else { "en-US" }).expect("fixed demo locale")
    }

    fn shortcut(state: &State, event: ShortcutEvent) -> ShortcutOutcome<Message> {
        if event.alt || event.shift || event.super_key {
            return ShortcutOutcome::Ignored;
        }
        let message = match (&event.key, event.control) {
            (ShortcutKey::Character(key), true) if key.eq_ignore_ascii_case("s") => Message::Save,
            (ShortcutKey::Named(ShortcutNamedKey::Function(1)), false) => Message::Help,
            (ShortcutKey::Named(ShortcutNamedKey::Enter), true)
                if !state.command.trim().is_empty() =>
            {
                Message::Submit
            }
            _ => return ShortcutOutcome::Ignored,
        };
        if event.repeat {
            ShortcutOutcome::Consumed
        } else {
            ShortcutOutcome::Message(message)
        }
    }
}

fn heading(label: &str) -> Widget<'_, Message> {
    Widget::heading(HeadingLevel::H2, label, Style::default())
}

fn text<'a>(label: &str) -> Widget<'a, Message> {
    Widget::Text {
        content: label.into(),
        style: Style::default(),
        color: None,
        size: 14.0,
    }
}

fn save_button<'a>() -> Widget<'a, Message> {
    Widget::button_content(
        "Save command",
        Widget::Row {
            style: Style {
                justify_content: Some(JustifyContent::Center),
                gap: Size::length(spacing::SM),
                padding: Rect::length(spacing::SM),
                ..flow()
            },
            children: vec![text("Save"), Widget::kbd_group(SAVE, Style::default())],
        },
        Message::Save,
        Style {
            justify_content: Some(JustifyContent::Center),
            ..responsive_width(220.0, Dimension::length(44.0))
        },
        None,
        ButtonVariant::Primary,
    )
}

fn command_field(state: &State) -> Widget<'_, Message> {
    Widget::TextInputWithKbd {
        id: 990,
        model_value: Some(&state.command),
        on_change: Message::Edit,
        on_submit: None,
        style: responsive_width(360.0, Dimension::length(40.0)),
        label: "Command",
        placeholder: "Type a command",
        state: InputState::Idle,
        error_msg: None,
        is_password: false,
        keys: Kbd::Group(SUBMIT),
    }
}

fn help_tooltip<'a>() -> Widget<'a, Message> {
    Widget::tooltip_with_kbd(
        Widget::Button {
            text: "Help",
            on_press: Message::Help,
            style: responsive_width(128.0, Dimension::length(40.0)),
            color: None,
            variant: ButtonVariant::Ghost,
        },
        "Show keyboard help",
        Kbd::Key("F1"),
        Style {
            // Reserve room above Help so its popup doesn't cover the heading or status.
            padding: Rect {
                top: LengthPercentage::length(spacing::TWO_XL),
                ..Rect::zero()
            },
            ..responsive_width(128.0, Dimension::auto())
        },
    )
}

pub fn run() {
    RutterRunner::<KbdDemo<false>>::run();
}

pub fn run_rtl() {
    RutterRunner::<KbdDemo<true>>::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kbd_demo_reflows_at_narrow_and_desktop_sizes() {
        use super::super::layout::test_support::{assert_application, assert_page_with_direction};

        let fonts = std::rc::Rc::new(std::cell::RefCell::new(FontSystem::new()));
        assert_application::<KbdDemo<false>>(&fonts);
        let mut state = KbdDemo::<true>::new(&mut fonts.borrow_mut());
        let view = KbdDemo::<true>::view(&mut state);
        assert_page_with_direction(
            &view,
            &fonts,
            "kbd_rtl",
            KbdDemo::<true>::locale().direction(),
        );
    }

    #[test]
    fn kbd_demo_binds_its_visual_save_shortcut_and_suppresses_repeats() {
        let state = State::default();
        let mut event = ShortcutEvent {
            key: ShortcutKey::Character("s".into()),
            control: true,
            alt: false,
            shift: false,
            super_key: false,
            repeat: false,
        };
        assert_eq!(
            KbdDemo::<false>::shortcut(&state, event.clone()),
            ShortcutOutcome::Message(Message::Save)
        );
        event.repeat = true;
        assert_eq!(
            KbdDemo::<true>::shortcut(&state, event.clone()),
            ShortcutOutcome::Consumed
        );
        event.control = false;
        assert_eq!(
            KbdDemo::<false>::shortcut(&state, event),
            ShortcutOutcome::Ignored
        );
    }

    #[test]
    fn kbd_demo_binds_help_and_submits_only_a_nonempty_command() {
        let mut state = State::default();
        let mut event = ShortcutEvent {
            key: ShortcutKey::Named(ShortcutNamedKey::Function(1)),
            control: false,
            alt: false,
            shift: false,
            super_key: false,
            repeat: false,
        };
        assert_eq!(
            KbdDemo::<true>::shortcut(&state, event.clone()),
            ShortcutOutcome::Message(Message::Help)
        );
        event.key = ShortcutKey::Named(ShortcutNamedKey::Enter);
        event.control = true;
        assert_eq!(
            KbdDemo::<true>::shortcut(&state, event.clone()),
            ShortcutOutcome::Ignored
        );
        state.command = "list".into();
        assert_eq!(
            KbdDemo::<true>::shortcut(&state, event),
            ShortcutOutcome::Message(Message::Submit)
        );
    }
}
