// ============================================================
// Rutter Framework — demos/vgrid_demo.rs
// Demo isolada de Widget::VirtualGrid.
// Exercita scroll virtualizado, clique e navegação por teclado.
// ============================================================

use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::spacing;
use taffy::prelude::*;

use rutter::{
    AppLogic, GridSection, GridSections, HeadingLevel, KeyedVirtualItems, RutterRunner, Theme,
    VirtualItemKey, VirtualSelection, Widget,
};

use super::{
    layout::{disabled_checkbox, responsive_width},
    theme_selector::{ExampleTheme, example_theme_selector},
};

const TOTAL_ITEMS: usize = 1_200;

pub struct VGridDemoState {
    pub theme: ExampleTheme,
    pub selected: Vec<usize>,
    pub file_keys: Vec<VirtualItemKey>,
    pub file_sections: Vec<GridSection<'static>>,
    pub selected_files: Vec<usize>,
    grid_disabled: bool,
    explorer_disabled: bool,
    first_folder_disabled: bool,
}

impl Default for VGridDemoState {
    fn default() -> Self {
        Self {
            theme: ExampleTheme::default(),
            selected: Vec::new(),
            selected_files: Vec::new(),
            grid_disabled: false,
            explorer_disabled: false,
            first_folder_disabled: false,
            file_keys: (1..=120)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            file_sections: vec![
                GridSection {
                    key: VirtualItemKey::new(1).unwrap(),
                    first_index: 0,
                    label: "Pastas",
                },
                GridSection {
                    key: VirtualItemKey::new(2).unwrap(),
                    first_index: 5,
                    label: "Arquivos — documentos e imagens compartilhados",
                },
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    ThemeChanged(ExampleTheme),
    SetGridDisabled(bool),
    SetExplorerDisabled(bool),
    SetFirstFolderDisabled(bool),
    SelectionChanged(Vec<usize>),
    FileSelected(usize),
    FilesSelected(Vec<usize>),
}

pub struct VGridDemo;

impl AppLogic for VGridDemo {
    type State = VGridDemoState;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Self::State {
        VGridDemoState::default()
    }

    fn view<'a>(s: &'a mut VGridDemoState) -> Widget<'a, Msg> {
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
        let grid_s = responsive_width(720.0, Dimension::length(420.0));
        let file_selection = VirtualSelection::multiple(&s.selected_files, Msg::FilesSelected);
        let build_file: &dyn Fn(usize) -> Option<Widget<'a, Msg>> = if s.first_folder_disabled {
            &file_card_with_disabled_folder
        } else {
            &file_card
        };
        let files = KeyedVirtualItems::try_new(&s.file_keys, build_file)
            .unwrap()
            .with_grid_sections(
                GridSections::try_new(&s.file_sections, s.file_keys.len(), Default::default())
                    .unwrap(),
            )
            .unwrap()
            .with_selection(file_selection);

        super::layout::page("Virtual grid", Widget::Column {
            style: root,
            children: vec![
                example_theme_selector(s.theme, Msg::ThemeChanged),
                Widget::Text {
                    content: format!(
                        "{} células — virtualização lazy em grade nativa",
                        TOTAL_ITEMS
                    ),
                    color: None,
                    size: 13.0,
                    style: Style::default(),
                },
                Widget::Text {
                    content: grid_selection_caption(&s.selected),
                    color: None,
                    size: 14.0,
                    style: Style::default(),
                },
                disabled_checkbox("Disable virtual grid", s.grid_disabled, Msg::SetGridDisabled),
                Widget::virtual_grid_with_selection(
                    4,
                    72.0,
                    TOTAL_ITEMS,
                    &|i| Some(format!("Card #{:04}", i + 1)),
                    VirtualSelection::multiple(&s.selected, Msg::SelectionChanged),
                    grid_s,
                )
                .with_id(70)
                .enabled(!s.grid_disabled),
                Widget::Text {
                    content: "Arraste para selecionar um retângulo. Shift+setas estende; Ctrl/Command+A seleciona tudo."
                        .into(),
                    color: None,
                    size: 11.0,
                    style: Style::default(),
                },
                Widget::heading(HeadingLevel::H2, "Explorador com seções — seleção múltipla",
                    // The page owns the 24px separation between independent blocks.
                    Style::default()),
                Widget::Text {
                    content: file_selection_caption(&s.selected_files),
                    color: None, size: 13.0, style: Style::default(),
                },
                Widget::Row {
                    children: vec![
                        disabled_checkbox("Disable file explorer", s.explorer_disabled, Msg::SetExplorerDisabled),
                        disabled_checkbox("Disable first folder", s.first_folder_disabled, Msg::SetFirstFolderDisabled),
                    ],
                    style: super::layout::flow(),
                },
                Widget::interactive_virtual_grid_content(3, 72.0, files, Msg::FileSelected,
                    responsive_width(720.0, Dimension::length(240.0)))
                    .with_id(71)
                    .enabled(!s.explorer_disabled),
                Widget::Text {
                    content: "Clique ou arraste para selecionar; Ctrl/Command alterna ou adiciona. Shift estende uma faixa; setas, Home/End, Page Up/Down, Espaço e Ctrl/Command+A também funcionam. Cabeçalhos não são selecionáveis.".into(),
                    color: None, size: 11.0, style: Style::default(),
                },
            ],
        })
    }

    fn update(s: &mut VGridDemoState, msg: Msg, _: &mut Clipboard) {
        match msg {
            Msg::ThemeChanged(theme) => s.theme = theme,
            Msg::SetGridDisabled(disabled) => s.grid_disabled = disabled,
            Msg::SetExplorerDisabled(disabled) => s.explorer_disabled = disabled,
            Msg::SetFirstFolderDisabled(disabled) => s.first_folder_disabled = disabled,
            Msg::SelectionChanged(selected) => s.selected = selected,
            Msg::FileSelected(index) => s.selected_files = vec![index],
            Msg::FilesSelected(indices) => s.selected_files = indices,
        }
    }

    fn theme_for(state: &Self::State) -> Theme {
        state.theme.resolve()
    }
}

fn grid_selection_caption(selected: &[usize]) -> String {
    match selected {
        [] => "Nenhuma célula selecionada. Use clique ou setas.".into(),
        [index] => format!("Selecionado: card #{:04}", index + 1),
        indices => format!("{} cards selecionados", indices.len()),
    }
}

fn file_name(index: usize) -> String {
    if index < 5 {
        format!("Pasta {:02}", index + 1)
    } else {
        format!("Documento {:03}.txt", index - 4)
    }
}

fn file_selection_caption(selected: &[usize]) -> String {
    match selected {
        [] => "Nenhum arquivo selecionado.".into(),
        [index] => format!("Selecionado: {}", file_name(*index)),
        indices => format!("{} pastas e arquivos selecionados", indices.len()),
    }
}

fn file_card<'a>(index: usize) -> Option<Widget<'a, Msg>> {
    Some(Widget::Text {
        content: file_name(index),
        color: None,
        size: 13.0,
        style: Style {
            padding: Rect::length(spacing::SM),
            ..Style::default()
        },
    })
}

fn file_card_with_disabled_folder<'a>(index: usize) -> Option<Widget<'a, Msg>> {
    file_card(index).map(|card| card.enabled(index != 0))
}

pub fn run() {
    RutterRunner::<VGridDemo>::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_selection_caption_describes_empty_single_and_multiple_sets() {
        assert_eq!(
            grid_selection_caption(&[]),
            "Nenhuma célula selecionada. Use clique ou setas."
        );
        assert_eq!(grid_selection_caption(&[4]), "Selecionado: card #0005");
        assert_eq!(grid_selection_caption(&[1, 3]), "2 cards selecionados");
    }
}

#[cfg(test)]
mod page_tests {
    use super::VGridDemo;

    #[test]
    fn page_reflows_and_retains_a_reachable_document() {
        let fonts = std::rc::Rc::new(std::cell::RefCell::new(cosmic_text::FontSystem::new()));
        super::super::layout::test_support::assert_application::<VGridDemo>(&fonts);
    }

    #[test]
    fn starts_dark_with_a_theme_selector() {
        super::super::theme_selector::test_support::assert_single_window_theme::<VGridDemo>();
    }
}
