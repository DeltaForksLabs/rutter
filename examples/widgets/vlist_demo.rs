// ============================================================
// Rutter Framework — demos/vlist_demo.rs
// Demo isolada de Widget::VirtualList.
// Renderiza 1000+ itens sem instanciar todos — lazy via viewport.
// ============================================================

use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use taffy::prelude::*;

use rutter::{AppLogic, RutterRunner, Theme, VirtualSelectionWith, Widget};

use super::{
    layout::{disabled_checkbox, responsive_width},
    theme_selector::{ExampleTheme, example_theme_selector},
};

const TOTAL_ITEMS: usize = 1_000;

#[derive(Default)]
pub struct VListDemoState {
    pub theme: ExampleTheme,
    pub selected: Vec<usize>,
    pub filter: String,
    opened: Option<usize>,
    disabled: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Theme(ExampleTheme),
    SetDisabled(bool),
    Selection(Vec<usize>),
    Open(usize),
    Filter(String),
}

pub struct VListDemo;

impl AppLogic for VListDemo {
    type State = VListDemoState;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Self::State {
        VListDemoState::default()
    }

    fn view<'a>(s: &'a mut VListDemoState) -> Widget<'a, Msg> {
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
        let list_s = responsive_width(420.0, Dimension::length(400.0));
        let inp_s = responsive_width(420.0, Dimension::length(40.0));

        super::layout::page_with_document_gutter("Virtual list", Widget::Column {
            style: root,
            children: vec![
                example_theme_selector(s.theme, Msg::Theme),
                Widget::Text {
                    content: format!("{} itens — renderização lazy (VirtualList)", TOTAL_ITEMS),
                    color: None,
                    size: 13.0,
                    style: Style::default(),
                },
                Widget::TextInput {
                    id: 1,
                    model_value: None,
                    on_change: Msg::Filter,
                    on_submit: None,
                    style: inp_s,
                    label: "",
                    placeholder: "Buscar item...",
                    state: rutter::InputState::Idle,
                    error_msg: None,
                    is_password: false,
                },
                Widget::Text {
                    content: format!(
                        "{}\n{}",
                        list_selection_caption(&s.selected),
                        s.opened.map_or_else(
                            || "Nenhum item aberto.".into(),
                            |index| format!("Último item aberto: #{:04}", index + 1),
                        ),
                    ),
                    color: None,
                    size: 14.0,
                    style: Style::default(),
                },
                disabled_checkbox("Disable virtual list", s.disabled, Msg::SetDisabled),
                Widget::virtual_list_with_selection_with(
                    32.0,
                    TOTAL_ITEMS,
                    &|i| Some(format!("Item #{:04} — log #{}", i + 1, i * 7 + 1)),
                    VirtualSelectionWith::multiple_with_activation(&s.selected, Msg::Selection, Msg::Open),
                    list_s,
                )
                .with_id(60)
                .enabled(!s.disabled),
                Widget::Text {
                    content: "Arraste para selecionar um intervalo. Shift estende; Ctrl/Command alterna ou adiciona. Abra com duplo clique ou Enter."
                        .into(),
                    color: None,
                    size: 11.0,
                    style: Style::default(),
                },
            ],
        }, rutter::layout::SCROLLBAR_W + 2.0 + spacing::SM)
    }

    fn update(s: &mut VListDemoState, msg: Msg, _: &mut Clipboard) {
        match msg {
            Msg::Theme(theme) => s.theme = theme,
            Msg::SetDisabled(disabled) => s.disabled = disabled,
            Msg::Selection(selected) => s.selected = selected,
            Msg::Open(index) => s.opened = Some(index),
            Msg::Filter(v) => s.filter = v,
        }
    }

    fn theme_for(state: &Self::State) -> Theme {
        state.theme.resolve()
    }
}

fn list_selection_caption(selected: &[usize]) -> String {
    match selected {
        [] => "Nenhum selecionado".into(),
        [index] => format!("Selecionado: item #{:04}", index + 1),
        indices => format!("{} itens selecionados", indices.len()),
    }
}

pub fn run() {
    RutterRunner::<VListDemo>::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_selection_caption_describes_empty_single_and_multiple_sets() {
        assert_eq!(list_selection_caption(&[]), "Nenhum selecionado");
        assert_eq!(list_selection_caption(&[4]), "Selecionado: item #0005");
        assert_eq!(list_selection_caption(&[1, 3]), "2 itens selecionados");
    }
}

#[cfg(test)]
mod page_tests {
    use super::VListDemo;

    #[test]
    fn page_reflows_and_retains_a_reachable_document() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(cosmic_text::FontSystem::new()));
        super::super::layout::test_support::assert_application::<VListDemo>(&fonts);
    }

    #[test]
    fn starts_dark_with_a_theme_selector() {
        super::super::theme_selector::test_support::assert_single_window_theme::<VListDemo>();
    }
}
