// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

// ============================================================
// Rutter Framework — widget/mod.rs
// ============================================================

mod change_callback;
mod counter;
pub mod custom;
pub(crate) mod drawer;
mod grid_sections;
pub(crate) mod id;
mod virtual_items;
pub use grid_sections::{GridSection, GridSectionMetrics, GridSections, GridSectionsError};

use std::fmt;

use skia_safe::Color as SkiaColor;
use taffy::prelude::Style;

use self::id::{AUTOMATIC_ID_NAMESPACE_BIT, WidgetId, WidgetIdError};
use crate::PointerRegionConfig;
use crate::widgets::carousel::CarouselConfig;
use crate::widgets::dropdown_menu::{DropdownMenuEntry, entry_at_path, flatten_entry_paths};
use crate::widgets::file_tree::{FileTreeEvent, FileTreeKey, FileTreeModel, FileTreeOptions};
use crate::widgets::rich_text::RichText;
use crate::widgets::search::{SearchSuggestions, SearchSuggestionsWith};
use crate::widgets::tab_bar::{TabBarOptions, TabBarView, TabItem, TabItems};
use crate::widgets::table::{TableColumnKey, TableModel, TableOptions, TableRowKey};
use crate::widgets::table_of_contents::{
    HeadingLevel, TableOfContentsAccordion, TableOfContentsOptions,
};
use crate::widgets::time::{ClockConfig, TimeZone};
use crate::widgets::toast::{
    ToastContent, ToastOptions, ToastPhase, ToastPromise, ToastPromiseContent, ToastSpec,
};
pub use change_callback::ChangeCallback;
pub use counter::{
    CapturedCounterParameters, CounterConfig, CounterConfigError, CounterInput, CounterParameters,
    CounterValue, validate_counter,
};
pub use custom::{
    CUSTOM_WIDGET_API_VERSION, CustomAccessibility, CustomAccessibilityAction,
    CustomAccessibilityActions, CustomAccessibilityNode, CustomAccessibilityRole,
    CustomAccessibilityState, CustomEventOutcome, CustomInteraction, CustomLayout,
    CustomPaintContext, CustomPoint, CustomPointerEvent, CustomSize, CustomWidgetState,
    CustomWidgetStateError, CustomWidgetV1, MAX_CUSTOM_WIDGET_STATE_BYTES,
};
pub use drawer::{
    DrawerDismissReason, DrawerEvent, DrawerOptions, DrawerSide, DrawerSnapError, DrawerSnapPoints,
};
pub(crate) use virtual_items::interactive_item_disabled;
pub use virtual_items::{
    KeyedVirtualItems, KeyedVirtualItemsError, VirtualItemKey, VirtualItemKeyError,
};

/// Sentinel reservado para IDs gerados automaticamente a partir do caminho da
/// árvore. IDs manuais seguros devem ser criados com [`WidgetId::manual`].
pub const AUTO_ID: u64 = 0;

const WIDGET_ID_HASH_OFFSET: u64 = 0xcbf29ce484222325;
const WIDGET_ID_HASH_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetConfigError {
    InvalidSliderRange,
    InvalidVirtualItemHeight,
    InvalidVirtualGridColumns,
    SelectedIndexOutOfBounds,
}

impl fmt::Display for WidgetConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSliderRange => {
                "invalid slider values, expected finite value/min/max/step with min <= max and step > 0"
            }
            Self::InvalidVirtualItemHeight => {
                "invalid virtual item height, expected a finite value > 0"
            }
            Self::InvalidVirtualGridColumns => "invalid virtual grid columns, expected columns > 0",
            Self::SelectedIndexOutOfBounds => {
                "invalid selected index, expected an index within the options slice"
            }
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for WidgetConfigError {}

pub fn validate_slider(value: f32, min: f32, max: f32, step: f32) -> Result<(), WidgetConfigError> {
    if value.is_finite()
        && min.is_finite()
        && max.is_finite()
        && step.is_finite()
        && min <= max
        && step > 0.0
    {
        return Ok(());
    }
    Err(WidgetConfigError::InvalidSliderRange)
}

pub fn validate_virtual_list(item_height: f32) -> Result<(), WidgetConfigError> {
    if item_height.is_finite() && item_height > 0.0 {
        return Ok(());
    }
    Err(WidgetConfigError::InvalidVirtualItemHeight)
}

pub fn validate_virtual_grid(columns: usize, item_height: f32) -> Result<(), WidgetConfigError> {
    if columns == 0 {
        return Err(WidgetConfigError::InvalidVirtualGridColumns);
    }
    validate_virtual_list(item_height)
}

/// Selection configuration for a virtual list or grid.
///
/// [`VirtualSelection::Multiple`] callbacks receive sorted, unique, in-range
/// indices. Keep the returned selection in application state and provide it
/// again on the next view. Pointer dragging selects a range in lists and a
/// rectangle in grids; Ctrl/Command-drag adds that region.
///
/// ```rust
/// use rutter::VirtualSelection;
///
/// let selection = VirtualSelection::multiple(&[1, 4], |_| ());
/// assert!(matches!(selection, VirtualSelection::Multiple { .. }));
/// ```
pub enum VirtualSelection<'a, Msg> {
    Single(fn(usize) -> Msg),
    Multiple {
        selected: &'a [usize],
        on_change: fn(Vec<usize>) -> Msg,
    },
}

impl<Msg> Copy for VirtualSelection<'_, Msg> {}
impl<Msg> Clone for VirtualSelection<'_, Msg> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, Msg> VirtualSelection<'a, Msg> {
    /// Creates a single-selection configuration.
    ///
    /// ```rust
    /// use rutter::VirtualSelection;
    ///
    /// let selection: VirtualSelection<'_, ()> = VirtualSelection::single(|_| ());
    /// assert!(matches!(selection, VirtualSelection::Single(_)));
    /// ```
    pub const fn single(on_select: fn(usize) -> Msg) -> Self {
        Self::Single(on_select)
    }

    /// Creates a controlled multiselection configuration.
    ///
    /// ```rust
    /// use rutter::VirtualSelection;
    ///
    /// let selection: VirtualSelection<'_, ()> = VirtualSelection::multiple(&[1, 4], |_| ());
    /// assert!(matches!(selection, VirtualSelection::Multiple { .. }));
    /// ```
    pub const fn multiple(selected: &'a [usize], on_change: fn(Vec<usize>) -> Msg) -> Self {
        Self::Multiple {
            selected,
            on_change,
        }
    }
}

/// Captured selection policy for virtual lists and grids.
///
/// Multiple selection follows [`VirtualSelection`]'s controlled, sorted-index
/// contract. Clones share owned callback captures; retained clones keep their
/// original context, as described by [`ChangeCallback`].
///
/// ```
/// use rutter::{VirtualSelectionWith, Widget};
/// use taffy::prelude::Style;
///
/// enum Message { Selection(String, Vec<usize>) }
/// let document = String::from("inbox");
/// let selected = [1, 4];
/// let rows = |index| Some(format!("Row {index}"));
/// let policy = VirtualSelectionWith::multiple(&selected, move |indices| {
///     Message::Selection(document.clone(), indices)
/// });
/// let _ = Widget::virtual_list_with_selection_with(
///     32.0, 10, &rows, policy, Style::default(),
/// );
/// ```
pub enum VirtualSelectionWith<'a, Msg> {
    Single(ChangeCallback<usize, Msg>),
    Multiple {
        selected: &'a [usize],
        on_change: ChangeCallback<Vec<usize>, Msg>,
    },
    MultipleWithActivation {
        selected: &'a [usize],
        on_change: ChangeCallback<Vec<usize>, Msg>,
        on_activate: ChangeCallback<usize, Msg>,
    },
}

impl<Msg> Clone for VirtualSelectionWith<'_, Msg> {
    fn clone(&self) -> Self {
        match self {
            Self::Single(callback) => Self::Single(callback.clone()),
            Self::Multiple {
                selected,
                on_change,
            } => Self::Multiple {
                selected,
                on_change: on_change.clone(),
            },
            Self::MultipleWithActivation {
                selected,
                on_change,
                on_activate,
            } => Self::MultipleWithActivation {
                selected,
                on_change: on_change.clone(),
                on_activate: on_activate.clone(),
            },
        }
    }
}

impl<'a, Msg> VirtualSelectionWith<'a, Msg> {
    /// Creates a single-selection policy with an owned capture.
    pub fn single(on_select: impl Fn(usize) -> Msg + Send + Sync + 'static) -> Self {
        Self::Single(ChangeCallback::new(on_select))
    }

    /// Creates a controlled multiselection policy with an owned capture.
    pub fn multiple(
        selected: &'a [usize],
        on_change: impl Fn(Vec<usize>) -> Msg + Send + Sync + 'static,
    ) -> Self {
        Self::Multiple {
            selected,
            on_change: ChangeCallback::new(on_change),
        }
    }

    /// Adds a separate activation callback to a controlled virtual list or grid.
    ///
    /// Two unmodified left clicks on the same source index, or Enter on the
    /// active item, request activation. Selection remains controlled by
    /// `on_change`; keyboard activation does not replace the selection.
    /// This is an index-based policy: use a distinct widget ID when swapping
    /// datasets, and resolve the index against the current source in the app.
    ///
    /// ```
    /// use rutter::{VirtualSelectionWith, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { Select(Vec<usize>), Open(usize) }
    /// let rows = |index| Some(format!("File {index}"));
    /// let selection = VirtualSelectionWith::multiple_with_activation(
    ///     &[0], Msg::Select, Msg::Open,
    /// );
    /// let _ = Widget::virtual_list_with_selection_with(
    ///     32.0, 10, &rows, selection, Style::default(),
    /// );
    /// ```
    pub fn multiple_with_activation(
        selected: &'a [usize],
        on_change: impl Fn(Vec<usize>) -> Msg + Send + Sync + 'static,
        on_activate: impl Fn(usize) -> Msg + Send + Sync + 'static,
    ) -> Self {
        Self::MultipleWithActivation {
            selected,
            on_change: ChangeCallback::new(on_change),
            on_activate: ChangeCallback::new(on_activate),
        }
    }

    pub(crate) fn selected_indices(&self) -> Option<&'a [usize]> {
        match self {
            Self::Single(_) => None,
            Self::Multiple { selected, .. } | Self::MultipleWithActivation { selected, .. } => {
                Some(selected)
            }
        }
    }

    pub(crate) fn activation_callback(&self) -> Option<&ChangeCallback<usize, Msg>> {
        match self {
            Self::MultipleWithActivation { on_activate, .. } => Some(on_activate),
            _ => None,
        }
    }
}

impl<'a, Msg> From<VirtualSelection<'a, Msg>> for VirtualSelectionWith<'a, Msg> {
    fn from(selection: VirtualSelection<'a, Msg>) -> Self {
        match selection {
            VirtualSelection::Single(callback) => {
                Self::Single(ChangeCallback::from_function(callback))
            }
            VirtualSelection::Multiple {
                selected,
                on_change,
            } => Self::Multiple {
                selected,
                on_change: ChangeCallback::from_function(on_change),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum InputState {
    #[default]
    Idle,
    Focused,
    Error,
    Success,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Ghost,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ToastKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ToastPosition {
    TopLeft,
    TopRight,
    #[default]
    BottomRight,
    BottomLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DialogPosition {
    Top,
    #[default]
    Center,
    Bottom,
}

/// Sizing options for a context menu and all of its submenu panels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContextMenuOptions {
    /// Maximum panel height in logical pixels, including padding. Defaults to 320.
    ///
    /// Nonpositive or nonfinite values use the default. Smaller positive
    /// limits are raised to the height of one padded command row (44 px).
    /// The available viewport or native popup bounds can still make a panel
    /// shorter; overflowing rows remain scrollable.
    pub max_height: f32,
}

impl Default for ContextMenuOptions {
    fn default() -> Self {
        Self {
            max_height: crate::widgets::dropdown_menu::MAX_HEIGHT,
        }
    }
}

impl ContextMenuOptions {
    pub(crate) fn effective_max_height(self) -> f32 {
        if self.max_height.is_finite() && self.max_height > 0.0 {
            self.max_height
                .max(CONTEXT_MENU_ITEM_H + CONTEXT_MENU_PAD_Y * 2.0)
        } else {
            Self::default().max_height
        }
    }
}

/// A context-menu command, separator, or recursively owned submenu with borrowed labels.
///
/// Icons and shortcut labels are presentation-only and preserve navigation paths.
#[derive(Debug, Clone, PartialEq)]
pub enum ContextMenuEntry<'a, Msg> {
    Item {
        label: &'a str,
        on_select: Option<Msg>,
    },
    /// Opens child entries without emitting an action itself.
    Submenu {
        label: &'a str,
        entries: Vec<Self>,
        /// Disabled submenus remain keyboard-focusable but cannot open children.
        enabled: bool,
    },
    Separator,
    /// Presentation metadata for a command or submenu, without another navigation level.
    ///
    /// Downstream exhaustive matches must account for this variant. Prefer the
    /// semantic accessors when inspecting entries that may be decorated.
    Decorated {
        entry: Box<Self>,
        svg_icon: Option<&'a [u8]>,
        shortcut_label: Option<&'a str>,
    },
}

impl<'a, Msg> ContextMenuEntry<'a, Msg> {
    pub fn item(label: &'a str, on_select: Msg) -> Self {
        Self::Item {
            label,
            on_select: Some(on_select),
        }
    }

    pub fn disabled(label: &'a str) -> Self {
        Self::Item {
            label,
            on_select: None,
        }
    }

    pub const fn separator() -> Self {
        Self::Separator
    }

    /// Creates an enabled submenu. Child labels retain their borrowed lifetimes.
    ///
    /// ```
    /// use rutter::ContextMenuEntry;
    /// let entries = [ContextMenuEntry::submenu("Edit", vec![
    ///     ContextMenuEntry::submenu("Copy as", vec![ContextMenuEntry::item("Text", 1_u8)]),
    /// ])];
    /// ```
    pub fn submenu(label: &'a str, entries: Vec<Self>) -> Self {
        Self::Submenu {
            label,
            entries,
            enabled: true,
        }
    }

    /// Creates a submenu whose children cannot be opened by pointer or keyboard.
    ///
    /// ```
    /// use rutter::ContextMenuEntry;
    /// let entry = ContextMenuEntry::<u8>::disabled_submenu("Unavailable", Vec::new());
    /// assert!(matches!(entry, ContextMenuEntry::Submenu { enabled: false, .. }));
    /// ```
    pub fn disabled_submenu(label: &'a str, entries: Vec<Self>) -> Self {
        Self::Submenu {
            label,
            entries,
            enabled: false,
        }
    }

    /// Adds a borrowed, color-preserving SVG icon. Separators ignore decoration.
    ///
    /// SVGs use the renderer's bounded validation and image cache. Rejected or
    /// invalid SVGs leave an empty icon gutter; the command remains usable.
    ///
    /// ```
    /// use rutter::ContextMenuEntry;
    /// let svg: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#5086E7"/></svg>"##;
    /// let copy = ContextMenuEntry::item("Copy", 1_u8).with_svg_icon(svg);
    /// assert_eq!(copy.svg_icon(), Some(svg));
    /// assert_eq!(copy.action_message(), Some(&1));
    /// ```
    pub fn with_svg_icon(self, svg_icon: &'a [u8]) -> Self {
        if self.label().is_none() {
            return self;
        }
        match self {
            Self::Decorated {
                entry,
                shortcut_label,
                ..
            } => Self::Decorated {
                entry,
                svg_icon: Some(svg_icon),
                shortcut_label,
            },
            entry => Self::Decorated {
                entry: Box::new(entry),
                svg_icon: Some(svg_icon),
                shortcut_label: None,
            },
        }
    }

    /// Adds a borrowed display label in the shortcut column. This does not
    /// register or interpret a keyboard binding. Separators ignore decoration.
    ///
    /// ```
    /// use rutter::ContextMenuEntry;
    /// let copy = ContextMenuEntry::item("Copy", 1_u8).with_shortcut_label("CTRL+C");
    /// assert_eq!(copy.label(), Some("Copy"));
    /// assert_eq!(copy.shortcut_label(), Some("CTRL+C"));
    /// ```
    pub fn with_shortcut_label(self, shortcut_label: &'a str) -> Self {
        if self.label().is_none() {
            return self;
        }
        match self {
            Self::Decorated {
                entry, svg_icon, ..
            } => Self::Decorated {
                entry,
                svg_icon,
                shortcut_label: Some(shortcut_label),
            },
            entry => Self::Decorated {
                entry: Box::new(entry),
                svg_icon: None,
                shortcut_label: Some(shortcut_label),
            },
        }
    }

    /// Returns the command or submenu label through any presentation wrappers.
    pub fn label(&self) -> Option<&'a str> {
        match self.undecorated() {
            Self::Item { label, .. } | Self::Submenu { label, .. } => Some(label),
            _ => None,
        }
    }

    /// Returns the leaf command message, without cloning it.
    pub fn action_message(&self) -> Option<&Msg> {
        match self.undecorated() {
            Self::Item { on_select, .. } => on_select.as_ref(),
            _ => None,
        }
    }

    /// Returns submenu children, including those of a disabled submenu.
    pub fn submenu_entries(&self) -> Option<&[Self]> {
        match self.undecorated() {
            Self::Submenu { entries, .. } => Some(entries),
            _ => None,
        }
    }

    /// Whether a command cannot activate or a submenu cannot open.
    pub fn is_disabled(&self) -> bool {
        match self.undecorated() {
            Self::Item { on_select, .. } => on_select.is_none(),
            Self::Submenu { enabled, .. } => !enabled,
            _ => false,
        }
    }

    /// Returns the borrowed SVG source, if supplied.
    pub fn svg_icon(&self) -> Option<&'a [u8]> {
        match self {
            Self::Decorated {
                entry, svg_icon, ..
            } => svg_icon.or_else(|| entry.svg_icon()),
            _ => None,
        }
    }

    /// Returns the borrowed presentation-only shortcut label, if supplied.
    pub fn shortcut_label(&self) -> Option<&'a str> {
        match self {
            Self::Decorated {
                entry,
                shortcut_label,
                ..
            } => shortcut_label.or_else(|| entry.shortcut_label()),
            _ => None,
        }
    }

    pub(crate) fn undecorated(&self) -> &Self {
        let mut entry = self;
        while let Self::Decorated { entry: inner, .. } = entry {
            entry = inner;
        }
        entry
    }
}

pub(crate) const CONTEXT_MENU_ITEM_H: f32 = 32.0;
pub(crate) const CONTEXT_MENU_SEPARATOR_H: f32 = 10.0;
pub(crate) const CONTEXT_MENU_MIN_W: f32 = 168.0;
pub(crate) const CONTEXT_MENU_PAD_Y: f32 = 6.0;
pub(crate) const POPOVER_GAP: f32 = 8.0;
pub(crate) const POPOVER_VIEWPORT_MARGIN: f32 = 8.0;

pub(crate) fn estimate_context_menu_width<Msg>(
    entries: &[ContextMenuEntry<'_, Msg>],
    font: &skia_safe::Font,
) -> f32 {
    crate::render::menu_row::context_panel_width(entries, font).max(CONTEXT_MENU_MIN_W)
}

#[cfg(test)]
#[path = "../../tests/unit/context_menu_entry_unit_tests.rs"]
mod context_menu_entry_tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WidgetIdTag {
    TextInput = 1,
    TextArea = 2,
    SearchBar = 3,
    Slider = 4,
    Select = 5,
    ProgressBar = 6,
    Spinner = 7,
    ScrollView = 8,
    Accordion = 9,
    TabBar = 10,
    Modal = 11,
    Dialog = 12,
    Toast = 13,
    VirtualList = 14,
    Button = 15,
    Checkbox = 16,
    Switch = 17,
    Radio = 18,
    Tab = 19,
    DialogConfirm = 20,
    DialogCancel = 21,
    VirtualGrid = 22,
    ContextMenu = 23,
    Popover = 24,
    AccessibilityLeaf = 25,
    CarouselView = 26,
    DropdownMenu = 27,
    DropdownMenuPopup = 28,
    DropdownMenuItem = 29,
    Counter = 30,
    Clock = 31,
    SearchPopup = 32,
    SearchSuggestion = 33,
    TableOfContents = 34,
    TableOfContentsEntry = 35,
    TableOfContentsNavigation = 36,
    TableOfContentsViewport = 37,
    TableOfContentsAccordion = 38,
    Table = 39,
    TableHeader = 40,
    TableRow = 41,
    TableCell = 42,
    TableEmpty = 43,
    TableHeaderRow = 44,
    TableEmptyRow = 45,
    Custom = 46,
    InteractiveVirtualItem = 47,
    PointerRegion = 48,
    ComboBox = 49,
    GridSection = 50,
    Breadcrumb = 51,
    BreadcrumbItem = 52,
    BreadcrumbOverflow = 53,
    Menubar = 54,
    MenubarMenu = 55,
    MenubarRadioGroup = 56,
    MenubarScroll = 57,
    Badge = 58,
    Avatar = 59,
    AvatarGroup = 60,
    AvatarMember = 61,
    AvatarCounter = 62,
    Drawer = 63,
    TabViewport = 64,
    ToastAction = 65,
    ToastClose = 66,
    FileTree = 67,
    FileTreeRow = 68,
    ModalViewport = 69,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialogAction {
    Confirm,
    Cancel,
}

pub(crate) fn resolve_widget_id(raw_id: u64, tag: WidgetIdTag, path: &[usize]) -> u64 {
    if !is_interactive_virtual_item_path(path) && raw_id != AUTO_ID {
        return raw_id;
    }
    let mut hash = hash_widget_id_segment(WIDGET_ID_HASH_OFFSET, tag as u64);
    if is_interactive_virtual_item_path(path) {
        hash = hash_widget_id_segment(hash, WidgetIdTag::InteractiveVirtualItem as u64);
        hash = hash_widget_id_segment(hash, raw_id);
    }
    for &segment in path {
        hash = hash_widget_id_segment(hash, (segment as u64).wrapping_add(1));
    }
    hash | AUTOMATIC_ID_NAMESPACE_BIT
}

const INTERACTIVE_VIRTUAL_ITEM_PATH_MARKER: usize = usize::MAX;

pub(crate) fn grid_section_id(collection: u64, key: VirtualItemKey) -> u64 {
    let value = key.get();
    resolve_subwidget_path_id(
        collection,
        WidgetIdTag::GridSection,
        &[
            (value & 0xffff) as usize,
            ((value >> 16) & 0xffff) as usize,
            ((value >> 32) & 0xffff) as usize,
            ((value >> 48) & 0xffff) as usize,
        ],
    )
}

pub(crate) fn push_interactive_virtual_item_path(path: &mut Vec<usize>, key: VirtualItemKey) {
    path.push(INTERACTIVE_VIRTUAL_ITEM_PATH_MARKER);
    let value = key.get();
    path.push((value & 0xffff) as usize);
    path.push(((value >> 16) & 0xffff) as usize);
    path.push(((value >> 32) & 0xffff) as usize);
    path.push(((value >> 48) & 0xffff) as usize);
}

pub(crate) fn pop_interactive_virtual_item_path(path: &mut Vec<usize>) {
    path.truncate(path.len().saturating_sub(5));
}

pub(crate) fn is_interactive_virtual_item_path(path: &[usize]) -> bool {
    path.contains(&INTERACTIVE_VIRTUAL_ITEM_PATH_MARKER)
}

pub(crate) fn resolve_subwidget_id(base_id: u64, tag: WidgetIdTag, slot: usize) -> u64 {
    let path: [usize; 1] = [slot];
    resolve_subwidget_path_id(base_id, tag, &path)
}

pub(crate) fn resolve_subwidget_path_id(base_id: u64, tag: WidgetIdTag, path: &[usize]) -> u64 {
    let mut hash = hash_widget_id_segment(WIDGET_ID_HASH_OFFSET, tag as u64);
    hash = hash_widget_id_segment(hash, base_id);
    for &segment in path {
        hash = hash_widget_id_segment(hash, (segment as u64).wrapping_add(1));
    }
    hash | AUTOMATIC_ID_NAMESPACE_BIT
}

pub(crate) fn resolve_search_popup_id(search_id: u64) -> u64 {
    resolve_subwidget_path_id(search_id, WidgetIdTag::SearchPopup, &[])
}

pub(crate) fn resolve_search_suggestion_id(search_id: u64, item_index: usize) -> u64 {
    resolve_subwidget_id(search_id, WidgetIdTag::SearchSuggestion, item_index)
}

pub(crate) fn resolve_table_of_contents_navigation_id(table_id: u64) -> u64 {
    resolve_subwidget_id(table_id, WidgetIdTag::TableOfContentsNavigation, 0)
}

pub(crate) fn resolve_table_of_contents_viewport_id(table_id: u64) -> u64 {
    resolve_subwidget_id(table_id, WidgetIdTag::TableOfContentsViewport, 0)
}

pub(crate) fn resolve_table_of_contents_accordion_id(table_id: u64) -> u64 {
    resolve_subwidget_id(table_id, WidgetIdTag::TableOfContentsAccordion, 0)
}

pub(crate) fn resolve_table_header_id(table_id: u64, column: TableColumnKey) -> u64 {
    resolve_keyed_subwidget_id(table_id, WidgetIdTag::TableHeader, &[column.get()])
}

pub(crate) fn resolve_table_row_id(table_id: u64, row: TableRowKey) -> u64 {
    resolve_keyed_subwidget_id(table_id, WidgetIdTag::TableRow, &[row.get()])
}

pub(crate) fn resolve_file_tree_row_id(owner: u64, key: FileTreeKey) -> u64 {
    resolve_keyed_subwidget_id(owner, WidgetIdTag::FileTreeRow, &[key.get()])
}

pub(crate) fn resolve_table_cell_id(
    table_id: u64,
    row: TableRowKey,
    column: TableColumnKey,
) -> u64 {
    resolve_keyed_subwidget_id(table_id, WidgetIdTag::TableCell, &[row.get(), column.get()])
}

pub(crate) fn resolve_table_empty_id(table_id: u64) -> u64 {
    resolve_keyed_subwidget_id(table_id, WidgetIdTag::TableEmpty, &[])
}

pub(crate) fn resolve_table_header_row_id(table_id: u64) -> u64 {
    resolve_keyed_subwidget_id(table_id, WidgetIdTag::TableHeaderRow, &[])
}

pub(crate) fn resolve_table_empty_row_id(table_id: u64) -> u64 {
    resolve_keyed_subwidget_id(table_id, WidgetIdTag::TableEmptyRow, &[])
}

pub(crate) fn resolve_dropdown_item_id(trigger: u64, path: &[usize]) -> u64 {
    resolve_subwidget_path_id(trigger, WidgetIdTag::DropdownMenuItem, path)
}

pub(crate) fn resolve_dropdown_popup_id(trigger: u64, path: &[usize]) -> u64 {
    resolve_subwidget_path_id(trigger, WidgetIdTag::DropdownMenuPopup, path)
}

pub(crate) fn resolve_keyed_subwidget_id(base_id: u64, tag: WidgetIdTag, keys: &[u64]) -> u64 {
    let mut hash = hash_widget_id_segment(WIDGET_ID_HASH_OFFSET, tag as u64);
    hash = hash_widget_id_segment(hash, base_id);
    for key in keys {
        hash = hash_widget_id_segment(hash, key.wrapping_add(1));
    }
    hash | AUTOMATIC_ID_NAMESPACE_BIT
}

fn hash_widget_id_segment(hash: u64, segment: u64) -> u64 {
    let mixed: u64 = hash ^ segment;
    mixed.wrapping_mul(WIDGET_ID_HASH_PRIME)
}

// Keep public Popover fields unboxed so callers can construct this variant directly.
#[allow(clippy::large_enum_variant)]
pub enum Widget<'a, Msg> {
    Column {
        children: Vec<Widget<'a, Msg>>,
        style: Style,
    },
    Row {
        children: Vec<Widget<'a, Msg>>,
        style: Style,
    },
    Container {
        child: Box<Widget<'a, Msg>>,
        style: Style,
        color: Option<SkiaColor>,
        radius: f32,
    },
    Spacer {
        style: Style,
    },
    /// A manually identified leaf implemented through the versioned custom-widget contract.
    Custom {
        id: WidgetId,
        widget: Box<dyn CustomWidgetV1<Msg> + 'a>,
        style: Style,
    },
    /// An opt-in pointer boundary with a stable manual ID.
    PointerRegion {
        id: WidgetId,
        child: Box<Widget<'a, Msg>>,
        config: PointerRegionConfig<Msg>,
        style: Style,
    },
    /// Captured callbacks with the same native pointer-region identity and layout.
    PointerRegionWith {
        id: WidgetId,
        child: Box<Widget<'a, Msg>>,
        config: crate::PointerRegionConfigWith<Msg>,
        style: Style,
    },
    /// Keeps a control visible and accessible without allowing interaction.
    /// The wrapper is layout- and ID-transparent, so toggling it preserves IDs.
    Disabled {
        child: Box<Widget<'a, Msg>>,
    },
    /// Overrides layout and text direction for a subtree without a layout node.
    DirectionProvider {
        direction: crate::LayoutDirection,
        child: Box<Widget<'a, Msg>>,
    },
    Divider {
        style: Style,
        orientation: Orientation,
    },
    Text {
        content: String,
        style: Style,
        color: Option<SkiaColor>,
        size: f32,
    },
    Heading {
        content: String,
        level: HeadingLevel,
        style: Style,
        color: Option<SkiaColor>,
    },
    RichText {
        content: RichText<'a>,
        style: Style,
    },
    /// An intrinsically sized, non-interactive keyboard key or chord.
    Kbd {
        keys: crate::Kbd<'a>,
        style: Style,
    },
    /// A compact, intrinsically measured native label or message-based action/link.
    Badge {
        id: u64,
        badge: crate::Badge<'a, Msg>,
        style: Style,
    },
    Image {
        data: &'a [u8],
        style: Style,
        radius: f32,
    },
    /// A passive user portrait, or exactly one dropdown trigger when entries exist.
    Avatar {
        id: u64,
        avatar: crate::Avatar<'a>,
        entries: Option<Vec<DropdownMenuEntry<'a, Msg>>>,
        style: Style,
    },
    /// A passive, keyed portrait group. Members never own actions.
    AvatarGroup {
        id: u64,
        group: crate::AvatarGroup<'a>,
        style: Style,
    },
    Button {
        text: &'a str,
        on_press: Msg,
        style: Style,
        color: Option<SkiaColor>,
        variant: ButtonVariant,
    },
    /// A button with application-owned compact content layout. The content's
    /// default surface foreground follows the button variant and hover state;
    /// explicit text colors remain unchanged.
    ButtonContent {
        label: &'a str,
        child: Box<Widget<'a, Msg>>,
        on_press: Msg,
        style: Style,
        color: Option<SkiaColor>,
        variant: ButtonVariant,
    },
    TextInput {
        /// Optional application-owned text. Direct enum literals must specify
        /// `None` to retain the uncontrolled behavior of [`Widget::text_input`].
        model_value: Option<&'a str>,
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        style: Style,
        id: u64,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
    },
    /// Native single-line input with a passive shortcut hint inside its trailing edge.
    /// The hint does not register a binding or add a focus stop.
    TextInputWithKbd {
        id: u64,
        model_value: Option<&'a str>,
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
        keys: crate::Kbd<'a>,
    },
    /// Native single-line input with an owned change callback.
    TextInputWith {
        model_value: Option<&'a str>,
        on_change: ChangeCallback<String, Msg>,
        on_submit: Option<Msg>,
        style: Style,
        id: u64,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
    },
    TextArea {
        id: u64,
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        state: InputState,
        placeholder: &'a str,
        error_msg: Option<String>,
    },
    /// Native multiline input with an owned change callback.
    TextAreaWith {
        id: u64,
        on_change: ChangeCallback<String, Msg>,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        state: InputState,
        placeholder: &'a str,
        error_msg: Option<String>,
    },
    /// Controlled editable picker; construct with [`Widget::combo_box`].
    ComboBox {
        id: u64,
        /// Application-owned draft. The constructor always supplies `Some(query)`.
        model_value: Option<&'a str>,
        on_change: fn(String) -> Msg,
        suggestions: SearchSuggestions<'a, Msg>,
        selected_index: Option<usize>,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        style: Style,
    },
    SearchBar {
        id: u64,
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        on_search: Option<Msg>,
        on_clear: Option<Msg>,
        placeholder: &'a str,
        style: Style,
        /// Integrated suggestion source; `None` keeps the plain input
        /// behavior. Constructed via [`Widget::search_bar_with_suggestions`].
        suggestions: Option<SearchSuggestions<'a, Msg>>,
    },
    /// Native search editor with owned draft and optional selection callbacks.
    SearchBarWith {
        id: u64,
        on_change: ChangeCallback<String, Msg>,
        on_submit: Option<Msg>,
        on_search: Option<Msg>,
        on_clear: Option<Msg>,
        placeholder: &'a str,
        style: Style,
        suggestions: Option<SearchSuggestionsWith<'a, Msg>>,
    },
    /// Native controlled editable picker with owned callbacks.
    ComboBoxWith {
        id: u64,
        model_value: Option<&'a str>,
        on_change: ChangeCallback<String, Msg>,
        suggestions: SearchSuggestionsWith<'a, Msg>,
        selected_index: Option<usize>,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        style: Style,
    },
    Checkbox {
        checked: bool,
        on_change: fn(bool) -> Msg,
        label: &'a str,
        style: Style,
    },
    /// Native checkbox with an owned callback; use [`Widget::checkbox_with`].
    CheckboxWith {
        checked: bool,
        on_change: ChangeCallback<bool, Msg>,
        label: &'a str,
        style: Style,
    },
    Switch {
        checked: bool,
        on_change: fn(bool) -> Msg,
        style: Style,
    },
    /// Native switch with an owned callback; use [`Widget::switch_with`].
    SwitchWith {
        checked: bool,
        on_change: ChangeCallback<bool, Msg>,
        style: Style,
    },
    Radio {
        selected: bool,
        on_select: fn() -> Msg,
        label: &'a str,
        style: Style,
    },
    /// Native radio with an owned callback; use [`Widget::radio_with`].
    RadioWith {
        selected: bool,
        on_select: ChangeCallback<(), Msg>,
        label: &'a str,
        style: Style,
    },
    Slider {
        id: u64,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: fn(f32) -> Msg,
        style: Style,
        label: &'a str,
    },
    /// Native slider with an owned change callback.
    SliderWith {
        id: u64,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: ChangeCallback<f32, Msg>,
        style: Style,
        label: &'a str,
    },
    Counter {
        id: u64,
        config: CounterConfig<Msg>,
        style: Style,
        label: &'a str,
    },
    Clock {
        id: u64,
        time_zone: TimeZone,
        config: ClockConfig,
        style: Style,
        label: &'a str,
    },
    Select {
        id: u64,
        options: &'a [&'a str],
        selected_index: usize,
        on_change: fn(usize) -> Msg,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
    },
    /// Native Select with an owned callback; use [`Widget::select_with`].
    SelectWith {
        id: u64,
        options: &'a [&'a str],
        selected_index: usize,
        on_change: ChangeCallback<usize, Msg>,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
    },
    ProgressBar {
        id: u64,
        value: f32,
        indeterminate: bool,
        style: Style,
    },
    Spinner {
        id: u64,
        style: Style,
    },
    /// Vertical viewport retaining the child's intrinsic document height.
    /// Unconsumed Up/Down, PageUp/PageDown and Home/End navigate the nearest
    /// scroll ancestor of the focused control. Editors and collection navigation
    /// retain priority; without focus, the pointer-selected viewport is used.
    ScrollView {
        id: u64,
        child: Box<Widget<'a, Msg>>,
        style: Style,
    },
    /// A document viewport with an automatically generated navigation list.
    TableOfContents {
        id: u64,
        title: &'a str,
        child: Box<Widget<'a, Msg>>,
        style: Style,
        options: TableOfContentsOptions<Msg>,
    },
    /// A controlled file explorer with a bounded, scrollable viewport.
    FileTree {
        id: u64,
        model: FileTreeModel,
        options: FileTreeOptions<'a>,
        on_event: ChangeCallback<FileTreeEvent, Msg>,
        style: Style,
    },
    /// A keyed, text-based table with sticky headers and controlled interactions.
    Table {
        id: u64,
        model: TableModel<'a>,
        options: TableOptions<'a, Msg>,
        style: Style,
    },
    Tooltip {
        child: Box<Widget<'a, Msg>>,
        text: &'a str,
        style: Style,
    },
    /// A passive tooltip with text and keycaps; see [`Widget::tooltip_with_kbd`].
    TooltipWithKbd {
        child: Box<Widget<'a, Msg>>,
        text: &'a str,
        keys: crate::Kbd<'a>,
        style: Style,
    },
    Accordion {
        id: u64,
        title: &'a str,
        expanded: bool,
        on_toggle: Msg,
        child: Box<Widget<'a, Msg>>,
        style: Style,
    },
    TabBar {
        id: u64,
        tabs: &'a [&'a str],
        active: usize,
        on_change: fn(usize) -> Msg,
        style: Style,
    },
    /// Native tab bar with an owned callback; use [`Widget::tab_bar_with`].
    TabBarWith {
        id: u64,
        tabs: &'a [&'a str],
        active: usize,
        on_change: ChangeCallback<usize, Msg>,
        style: Style,
    },
    /// Native tab bar with rich items; use [`Widget::tab_bar_configured`].
    TabBarConfigured {
        id: u64,
        tabs: &'a [TabItem<'a>],
        active: usize,
        on_change: ChangeCallback<usize, Msg>,
        options: TabBarOptions,
        style: Style,
    },
    Modal {
        id: u64,
        visible: bool,
        child: Box<Widget<'a, Msg>>,
        on_dismiss: Option<Msg>,
        style: Style,
    },
    /// Controlled native edge overlay; construct with [`Widget::drawer`].
    Drawer {
        id: u64,
        label: &'a str,
        open: bool,
        options: DrawerOptions<'a>,
        child: Box<Widget<'a, Msg>>,
        on_event: ChangeCallback<DrawerEvent, Msg>,
    },
    Dialog {
        id: u64,
        title: &'a str,
        message: &'a str,
        confirm_label: &'a str,
        cancel_label: &'a str,
        visible: bool,
        on_confirm: Msg,
        on_cancel: Msg,
        on_dismiss: Option<Msg>,
        position: DialogPosition,
        style: Style,
        child: Box<Widget<'a, Msg>>,
    },
    /// A compact notification with a built-in icon selected by `kind`.
    /// See [`Widget::toast`] for dismissal behavior.
    Toast {
        id: u64,
        visible: bool,
        message: &'a str,
        kind: ToastKind,
        position: ToastPosition,
        duration_ms: u32,
        on_dismiss: Option<Msg>,
    },
    /// A rich notification built with [`Widget::toast_with`] or [`Widget::toast_promise`].
    ToastWith {
        id: u64,
        spec: Box<ToastSpec<'a, Msg>>,
    },
    ContextMenu {
        id: u64,
        child: Box<Widget<'a, Msg>>,
        entries: &'a [ContextMenuEntry<'a, Msg>],
        style: Style,
    },
    /// A context menu with custom sizing, built by [`Widget::context_menu_with`].
    ContextMenuWith {
        id: u64,
        child: Box<Widget<'a, Msg>>,
        entries: &'a [ContextMenuEntry<'a, Msg>],
        options: ContextMenuOptions,
        style: Style,
    },
    DropdownMenu {
        id: u64,
        label: &'a str,
        entries: Vec<DropdownMenuEntry<'a, Msg>>,
        style: Style,
    },
    /// Responsive navigation path; construct with [`Widget::breadcrumb`].
    Breadcrumb {
        id: u64,
        model: crate::BreadcrumbModel<'a, Msg>,
        options: crate::BreadcrumbOptions<'a>,
        style: Style,
    },
    Menubar {
        id: u64,
        model: crate::MenubarModel<'a, Msg>,
        options: crate::MenubarOptions<'a>,
        style: Style,
    },
    Popover {
        id: u64,
        open: bool,
        anchor: Box<Widget<'a, Msg>>,
        content: Box<Widget<'a, Msg>>,
        on_dismiss: Option<Msg>,
        style: Style,
        popup_style: Style,
    },
    CarouselViewWith {
        id: u64,
        item_count: usize,
        items: Box<dyn Fn(usize) -> Option<Widget<'a, Msg>> + 'a>,
        on_select: ChangeCallback<usize, Msg>,
        config: CarouselConfig,
        style: Style,
    },
    InteractiveCarouselViewWith {
        id: u64,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: ChangeCallback<usize, Msg>,
        config: CarouselConfig,
        style: Style,
    },
    InteractiveVirtualListContentWith {
        id: u64,
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: ChangeCallback<usize, Msg>,
        style: Style,
    },
    InteractiveVirtualGridContentWith {
        id: u64,
        columns: usize,
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: ChangeCallback<usize, Msg>,
        style: Style,
    },
    VirtualListWith {
        id: u64,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    },
    VirtualListContentWith {
        id: u64,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    },
    VirtualGridWith {
        id: u64,
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    },
    VirtualGridContentWith {
        id: u64,
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    },
    CarouselView {
        id: u64,
        item_count: usize,
        items: Box<dyn Fn(usize) -> Option<Widget<'a, Msg>> + 'a>,
        on_select: fn(usize) -> Msg,
        config: CarouselConfig,
        style: Style,
    },
    InteractiveCarouselView {
        id: u64,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: fn(usize) -> Msg,
        config: CarouselConfig,
        style: Style,
    },
    VirtualList {
        id: u64,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        on_select: fn(usize) -> Msg,
        style: Style,
    },
    VirtualListContent {
        id: u64,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        on_select: fn(usize) -> Msg,
        style: Style,
    },
    InteractiveVirtualListContent {
        id: u64,
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: fn(usize) -> Msg,
        style: Style,
    },
    VirtualGrid {
        id: u64,
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        on_select: fn(usize) -> Msg,
        style: Style,
    },
    VirtualGridContent {
        id: u64,
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        on_select: fn(usize) -> Msg,
        style: Style,
    },
    InteractiveVirtualGridContent {
        id: u64,
        columns: usize,
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: fn(usize) -> Msg,
        style: Style,
    },
    VirtualListWithSelection {
        id: u64,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    },
    VirtualListContentWithSelection {
        id: u64,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    },
    VirtualGridWithSelection {
        id: u64,
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    },
    VirtualGridContentWithSelection {
        id: u64,
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    },
}

impl<'a, Msg> Widget<'a, Msg> {
    pub(crate) fn virtual_selection(&self) -> Option<VirtualSelectionWith<'a, Msg>> {
        match self {
            Self::InteractiveVirtualGridContent { items, .. }
            | Self::InteractiveVirtualGridContentWith { items, .. } => items.selection(),
            Self::VirtualListWith { selection, .. }
            | Self::VirtualListContentWith { selection, .. }
            | Self::VirtualGridWith { selection, .. }
            | Self::VirtualGridContentWith { selection, .. } => Some(selection.clone()),
            Self::VirtualListWithSelection { selection, .. }
            | Self::VirtualListContentWithSelection { selection, .. }
            | Self::VirtualGridWithSelection { selection, .. }
            | Self::VirtualGridContentWithSelection { selection, .. } => Some(match selection {
                VirtualSelection::Single(callback) => {
                    VirtualSelectionWith::Single(ChangeCallback::from_function(*callback))
                }
                VirtualSelection::Multiple {
                    selected,
                    on_change,
                } => VirtualSelectionWith::Multiple {
                    selected,
                    on_change: ChangeCallback::from_function(*on_change),
                },
            }),
            _ => None,
        }
    }

    pub(crate) fn virtual_on_select(&self) -> ChangeCallback<usize, Msg> {
        match self {
            Self::CarouselViewWith { on_select, .. }
            | Self::InteractiveCarouselViewWith { on_select, .. }
            | Self::InteractiveVirtualListContentWith { on_select, .. }
            | Self::InteractiveVirtualGridContentWith { on_select, .. } => on_select.clone(),
            Self::CarouselView { on_select, .. }
            | Self::InteractiveCarouselView { on_select, .. }
            | Self::InteractiveVirtualListContent { on_select, .. }
            | Self::InteractiveVirtualGridContent { on_select, .. }
            | Self::VirtualList { on_select, .. }
            | Self::VirtualListContent { on_select, .. }
            | Self::VirtualGrid { on_select, .. }
            | Self::VirtualGridContent { on_select, .. } => {
                ChangeCallback::from_function(*on_select)
            }
            _ => unreachable!("selection callback requested for a different widget family"),
        }
    }
    /// Declares whether this widget and its descendants can be interacted with.
    ///
    /// Controls are enabled by default. A disabled control cannot receive
    /// pointer, keyboard, or accessibility actions; its existing label and
    /// value remain available to assistive technology.
    ///
    /// ```rust
    /// use rutter::Widget;
    /// use taffy::prelude::Style;
    /// let button = Widget::Button {
    ///     text: "Launch", on_press: (), style: Style::default(),
    ///     color: None, variant: Default::default(),
    /// }.enabled(false);
    /// assert!(matches!(button, Widget::Disabled { .. }));
    /// ```
    pub fn enabled(self, enabled: bool) -> Self {
        if enabled {
            self
        } else {
            Self::Disabled {
                child: Box::new(self),
            }
        }
    }

    /// Sets the layout and text direction of this widget and its descendants.
    /// A nested provider overrides its nearest ancestor; without a provider,
    /// widgets inherit the window's application locale. This does not change
    /// the locale, translations, layout depth, or widget IDs.
    pub fn direction_provider(direction: crate::LayoutDirection, child: Self) -> Self {
        Self::DirectionProvider {
            direction,
            child: Box::new(child),
        }
    }

    /// Wraps this widget in a direction provider.
    pub fn with_direction(self, direction: crate::LayoutDirection) -> Self {
        Self::direction_provider(direction, self)
    }

    // Once layout has consumed the provider, other visitors can use the same
    // widget path and layout node as the child. Disabled is deliberately opaque.
    pub(crate) fn without_direction_provider(&self) -> &Self {
        let mut widget = self;
        while let Self::DirectionProvider { child, .. } = widget {
            widget = child;
        }
        widget
    }

    pub(crate) fn is_disabled(&self) -> bool {
        matches!(self.without_direction_provider(), Self::Disabled { .. })
    }

    /// Creates a framework-integrated custom leaf with a stable manual ID.
    ///
    /// The custom implementation receives only confined paint and event-loop
    /// callback contexts. Its declared `Style` participates in normal Taffy
    /// layout, clipping, direction, and scale handling.
    ///
    /// ```
    /// use rutter::{CustomPaintContext, CustomWidgetV1, Widget, WidgetId};
    /// use taffy::prelude::Style;
    ///
    /// struct Rule;
    /// impl CustomWidgetV1<()> for Rule {
    ///     fn paint(&self, _: CustomPaintContext<'_>) {}
    /// }
    /// let _: Widget<'_, ()> = Widget::custom(WidgetId::manual(7).unwrap(), Rule, Style::default());
    /// ```
    pub fn custom(id: WidgetId, widget: impl CustomWidgetV1<Msg> + 'a, style: Style) -> Self {
        Self::Custom {
            id,
            widget: Box::new(widget),
            style,
        }
    }

    /// Wraps content in an opt-in typed pointer and drag/drop boundary.
    ///
    /// The wrapper owns primary-pointer input inside its bounds, so keep an
    /// equivalent keyboard control in the child when the gesture is an action.
    ///
    /// ```
    /// # use rutter::{PointerEvent, PointerRegionConfig, Widget, WidgetId};
    /// # use taffy::prelude::Style;
    /// # enum Msg { Pointer(PointerEvent) }
    /// let region = Widget::pointer_region(
    ///     WidgetId::manual(9).unwrap(),
    ///     Widget::Spacer { style: Style::default() },
    ///     PointerRegionConfig::new(Msg::Pointer).with_pointer_capture(),
    ///     Style::default(),
    /// );
    /// ```
    pub fn pointer_region(
        id: WidgetId,
        child: Widget<'a, Msg>,
        config: PointerRegionConfig<Msg>,
        style: Style,
    ) -> Self {
        Self::PointerRegion {
            id,
            child: Box::new(child),
            config,
            style,
        }
    }

    pub(crate) fn pointer_region_passes_to_child(&self) -> bool {
        match self {
            Self::PointerRegion { config, .. } => {
                config.on_hover.is_some()
                    && !config.capture_on_press
                    && config.drag_source.is_none()
            }
            Self::PointerRegionWith { config, .. } => {
                config.on_hover.is_some()
                    && !config.capture_on_press
                    && config.drag_source.is_none()
            }
            _ => false,
        }
    }

    pub(crate) fn pointer_region_has_hover(&self) -> bool {
        match self {
            Self::PointerRegion { config, .. } => config.on_hover.is_some(),
            Self::PointerRegionWith { config, .. } => config.on_hover.is_some(),
            _ => false,
        }
    }

    /// Creates a pointer boundary whose callbacks may own context.
    pub fn pointer_region_with(
        id: WidgetId,
        child: Widget<'a, Msg>,
        config: crate::PointerRegionConfigWith<Msg>,
        style: Style,
    ) -> Self {
        Self::PointerRegionWith {
            id,
            child: Box::new(child),
            config,
            style,
        }
    }

    /// Creates one non-interactive text leaf from styled spans.
    ///
    /// ```rust
    /// use rutter::{RichText, RichTextSpan, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let content = RichText::from_span(RichTextSpan::new("2026").bold());
    /// let text: Widget<'_, ()> = Widget::rich_text(content, Style::default());
    /// assert!(matches!(text, Widget::RichText { .. }));
    /// ```
    pub fn rich_text(content: RichText<'a>, style: Style) -> Self {
        Self::RichText { content, style }
    }

    /// Displays a passive keycap. A long label may ellipsize visually, but its
    /// full text remains available to assistive technology.
    pub fn kbd(label: &'a str, style: Style) -> Self {
        Self::Kbd {
            keys: crate::Kbd::Key(label),
            style,
        }
    }

    /// Displays a passive chord in logical reading order (for example, `Ctrl` then `S`).
    /// Keycaps wrap between labels if space is limited. The full chord is exposed
    /// to assistive technology as one label, and no shortcut is registered.
    pub fn kbd_group(labels: &'a [&'a str], style: Style) -> Self {
        Self::Kbd {
            keys: crate::Kbd::Group(labels),
            style,
        }
    }

    /// Centers supplemental content beside a field in a [`Widget::Row`]. Put
    /// it before or after the field for logical start or end placement. A Kbd
    /// child is a passive label; the field keeps its own focus, value and ID.
    /// Use the row's gap to separate the addon from the field.
    pub fn input_group_addon(child: Self, mut style: Style) -> Self {
        style
            .align_items
            .get_or_insert(taffy::prelude::AlignItems::Center);
        style
            .justify_content
            .get_or_insert(taffy::prelude::JustifyContent::Center);
        Self::Container {
            child: Box::new(child),
            style,
            color: None,
            radius: 0.0,
        }
    }

    /// Creates a passive badge unless the model specifies `on_press` or `on_follow`.
    pub fn badge(badge: crate::Badge<'a, Msg>, style: Style) -> Self {
        Self::Badge {
            id: AUTO_ID,
            badge,
            style,
        }
    }

    /// Creates a passive portrait with no keyboard stop.
    pub fn avatar(avatar: crate::Avatar<'a>, style: Style) -> Self {
        Self::Avatar {
            id: AUTO_ID,
            avatar,
            entries: None,
            style,
        }
    }
    /// Creates one dropdown trigger using the normal native-menu policy.
    pub fn avatar_menu(
        avatar: crate::Avatar<'a>,
        entries: Vec<DropdownMenuEntry<'a, Msg>>,
        style: Style,
    ) -> Self {
        Self::Avatar {
            id: AUTO_ID,
            avatar,
            entries: Some(entries),
            style,
        }
    }
    /// Creates a passive group with stable keyed accessibility children.
    pub fn avatar_group(group: crate::AvatarGroup<'a>, style: Style) -> Self {
        Self::AvatarGroup {
            id: AUTO_ID,
            group,
            style,
        }
    }

    /// Creates a button whose visual content is another widget.
    ///
    /// Example:
    /// ```
    /// # use rutter::{ButtonVariant, Widget};
    /// # use taffy::prelude::Style;
    /// # enum Msg { Save }
    /// let button = Widget::button_content(
    ///     "Save",
    ///     Widget::Text {
    ///         content: "Save".into(),
    ///         style: Style::default(),
    ///         color: None,
    ///         size: 14.0,
    ///     },
    ///     Msg::Save,
    ///     Style::default(),
    ///     None,
    ///     ButtonVariant::Primary,
    /// );
    /// ```
    pub fn button_content(
        label: &'a str,
        child: Widget<'a, Msg>,
        on_press: Msg,
        style: Style,
        color: Option<SkiaColor>,
        variant: ButtonVariant,
    ) -> Self {
        Self::ButtonContent {
            label,
            child: Box::new(child),
            on_press,
            style,
            color,
            variant,
        }
    }

    // This positional constructor is public API; changing it would be breaking.
    #[allow(clippy::too_many_arguments)]
    pub fn text_input(
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
    ) -> Self {
        Self::TextInput {
            model_value: None,
            on_change,
            on_submit,
            style,
            id: AUTO_ID,
            label,
            placeholder,
            state,
            error_msg,
            is_password,
        }
    }

    /// Creates a single-line input whose text follows the application model.
    ///
    /// Feed edits from `on_change` back into `value`. Equal-text echoes preserve
    /// the caret, selection, and undo history. A different value replaces the
    /// editor text after layout, clears selection and stale undo/redo history,
    /// and starts a new undo baseline without calling `on_change`. The engine
    /// retains only committed IME text, not a separate preedit composition.
    /// Values rejected by the application's input limits leave the editor text
    /// intact and report the widget ID and limit error to stderr, never the value.
    ///
    /// [`Widget::text_input`] remains uncontrolled. Direct `TextInput` enum
    /// literals now require `model_value: None` (or `Some(value)` to opt in).
    #[allow(clippy::too_many_arguments)]
    pub fn controlled_text_input(
        value: &'a str,
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
    ) -> Self {
        Self::TextInput {
            model_value: Some(value),
            on_change,
            on_submit,
            style,
            id: AUTO_ID,
            label,
            placeholder,
            state,
            error_msg,
            is_password,
        }
    }

    pub fn text_area(
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        state: InputState,
        placeholder: &'a str,
        error_msg: Option<String>,
    ) -> Self {
        Self::TextArea {
            id: AUTO_ID,
            on_change,
            on_submit,
            style,
            label,
            state,
            placeholder,
            error_msg,
        }
    }

    /// Creates an uncontrolled native input with an owned callback.
    /// Captures follow the snapshot semantics of [`Self::counter_with`].
    #[allow(clippy::too_many_arguments)]
    pub fn text_input_with(
        on_change: impl Fn(String) -> Msg + Send + Sync + 'static,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
    ) -> Self {
        Self::TextInputWith {
            model_value: None,
            on_change: ChangeCallback::new(on_change),
            on_submit,
            style,
            id: AUTO_ID,
            label,
            placeholder,
            state,
            error_msg,
            is_password,
        }
    }

    /// Creates a captured-callback input with the model synchronization behavior
    /// of [`Self::controlled_text_input`], without emitting changes for model echoes.
    #[allow(clippy::too_many_arguments)]
    pub fn controlled_text_input_with(
        value: &'a str,
        on_change: impl Fn(String) -> Msg + Send + Sync + 'static,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
        state: InputState,
        error_msg: Option<String>,
        is_password: bool,
    ) -> Self {
        Self::TextInputWith {
            model_value: Some(value),
            on_change: ChangeCallback::new(on_change),
            on_submit,
            style,
            id: AUTO_ID,
            label,
            placeholder,
            state,
            error_msg,
            is_password,
        }
    }

    /// Creates a native multiline input with an owned callback.
    pub fn text_area_with(
        on_change: impl Fn(String) -> Msg + Send + Sync + 'static,
        on_submit: Option<Msg>,
        style: Style,
        label: &'a str,
        state: InputState,
        placeholder: &'a str,
        error_msg: Option<String>,
    ) -> Self {
        Self::TextAreaWith {
            id: AUTO_ID,
            on_change: ChangeCallback::new(on_change),
            on_submit,
            style,
            label,
            state,
            placeholder,
            error_msg,
        }
    }

    pub fn search_bar(
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        on_search: Option<Msg>,
        on_clear: Option<Msg>,
        placeholder: &'a str,
        style: Style,
    ) -> Self {
        Self::SearchBar {
            id: AUTO_ID,
            on_change,
            on_submit,
            on_search,
            on_clear,
            placeholder,
            style,
            suggestions: None,
        }
    }

    /// Search input with an integrated suggestions popup.
    ///
    /// The popup opens while the field is focused and its text is non-empty;
    /// it ranks `suggestions` items with the configured matcher. Selecting a
    /// row dispatches `on_select(original_index)`; keyboard navigation
    /// (arrows/Home/End/PageUp/PageDown to move, Enter to select, Escape to
    /// dismiss) mirrors the [`Widget::Select`] behavior.
    ///
    /// ```
    /// use rutter::{SearchMatcher, Widget};
    /// use rutter::search::SearchSuggestions;
    /// use taffy::prelude::Style;
    ///
    /// enum Msg {
    ///     Query(String),
    ///     Picked(usize),
    /// }
    ///
    /// let movies = ["Matrix", "Interestelar"];
    /// let suggestions = SearchSuggestions::new(
    ///     &movies,
    ///     SearchMatcher::Fuzzy,
    ///     5,
    ///     Some(Msg::Picked),
    /// )
    /// .unwrap();
    /// let bar: Widget<'_, Msg> = Widget::search_bar_with_suggestions(
    ///     Msg::Query,
    ///     None,
    ///     None,
    ///     None,
    ///     "Buscar...",
    ///     suggestions,
    ///     Style::default(),
    /// );
    /// ```
    pub fn search_bar_with_suggestions(
        on_change: fn(String) -> Msg,
        on_submit: Option<Msg>,
        on_search: Option<Msg>,
        on_clear: Option<Msg>,
        placeholder: &'a str,
        suggestions: SearchSuggestions<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::SearchBar {
            id: AUTO_ID,
            on_change,
            on_submit,
            on_search,
            on_clear,
            placeholder,
            style,
            suggestions: Some(suggestions),
        }
    }

    /// Creates a native search field with an owned draft callback.
    pub fn search_bar_with(
        on_change: impl Fn(String) -> Msg + Send + Sync + 'static,
        on_submit: Option<Msg>,
        on_search: Option<Msg>,
        on_clear: Option<Msg>,
        placeholder: &'a str,
        style: Style,
    ) -> Self {
        Self::SearchBarWith {
            id: AUTO_ID,
            on_change: ChangeCallback::new(on_change),
            on_submit,
            on_search,
            on_clear,
            placeholder,
            style,
            suggestions: None,
        }
    }

    /// Adds owned or explicitly adapted legacy suggestions to an owned search field.
    /// A legacy draft function can be passed directly to capture selection independently.
    pub fn search_bar_with_suggestions_with(
        on_change: impl Fn(String) -> Msg + Send + Sync + 'static,
        on_submit: Option<Msg>,
        on_search: Option<Msg>,
        on_clear: Option<Msg>,
        placeholder: &'a str,
        suggestions: impl Into<SearchSuggestionsWith<'a, Msg>>,
        style: Style,
    ) -> Self {
        Self::SearchBarWith {
            id: AUTO_ID,
            on_change: ChangeCallback::new(on_change),
            on_submit,
            on_search,
            on_clear,
            placeholder,
            style,
            suggestions: Some(suggestions.into()),
        }
    }

    pub fn slider(
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: fn(f32) -> Msg,
        style: Style,
        label: &'a str,
    ) -> Self {
        Self::Slider {
            id: AUTO_ID,
            value,
            min,
            max,
            step,
            on_change,
            style,
            label,
        }
    }

    pub fn try_slider(
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: fn(f32) -> Msg,
        style: Style,
        label: &'a str,
    ) -> Result<Self, WidgetConfigError> {
        validate_slider(value, min, max, step)?;
        Ok(Self::slider(value, min, max, step, on_change, style, label))
    }

    /// Creates a native slider with an owned callback, as in [`Self::slider`].
    pub fn slider_with(
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: impl Fn(f32) -> Msg + Send + Sync + 'static,
        style: Style,
        label: &'a str,
    ) -> Self {
        Self::SliderWith {
            id: AUTO_ID,
            value,
            min,
            max,
            step,
            on_change: ChangeCallback::new(on_change),
            style,
            label,
        }
    }

    /// Validates and creates an owned-callback slider, as in [`Self::try_slider`].
    pub fn try_slider_with(
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: impl Fn(f32) -> Msg + Send + Sync + 'static,
        style: Style,
        label: &'a str,
    ) -> Result<Self, WidgetConfigError> {
        validate_slider(value, min, max, step)?;
        Ok(Self::slider_with(
            value, min, max, step, on_change, style, label,
        ))
    }

    /// Creates a controlled integer or floating-point Counter rendered as `- value +`.
    ///
    /// The value, bounds, step and callback share one numeric type (`i64` or `f64`).
    /// Integer arithmetic remains exact. Floating-point values use IEEE-754 arithmetic
    /// and `to_string()` formatting; decimal steps can accumulate rounding error.
    /// Adjustments clamp to inclusive bounds and stop when the step cannot change
    /// the representable value. There is no text input or localized decimal parsing.
    /// Use [`Self::try_counter`] for validated construction.
    ///
    /// ```rust
    /// use rutter::{CounterConfig, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { QuantityChanged(i64), AmountChanged(f64) }
    /// let counter = Widget::counter(1, 0, 9, 1, Msg::QuantityChanged, Style::default(), "Quantity");
    /// assert!(matches!(counter, Widget::Counter { config: CounterConfig::Integer(_), .. }));
    /// let amount = Widget::counter(0.5, 0.0, 1.0, 0.125, Msg::AmountChanged, Style::default(), "Amount");
    /// assert!(matches!(amount, Widget::Counter { config: CounterConfig::Float(_), .. }));
    /// ```
    ///
    /// Integer and float parameters cannot be mixed:
    /// ```compile_fail
    /// use rutter::Widget;
    /// let _: Widget<'_, ()> = Widget::counter(
    ///     1_i64, 0.0, 10.0, 0.5, |_| (), taffy::Style::default(), "Amount",
    /// );
    /// ```
    /// The callback must receive the same numeric type:
    /// ```compile_fail
    /// use rutter::Widget;
    /// let _: Widget<'_, ()> = Widget::counter(
    ///     0.5, 0.0, 1.0, 0.125, |_: i64| (), taffy::Style::default(), "Amount",
    /// );
    /// ```
    pub fn counter<N: CounterInput>(
        value: N,
        min: N,
        max: N,
        step: N,
        on_change: fn(N) -> Msg,
        style: Style,
        label: &'a str,
    ) -> Self {
        Self::Counter {
            id: AUTO_ID,
            config: N::configure(CounterParameters {
                value,
                min,
                max,
                step,
                on_change,
            }),
            style,
            label,
        }
    }

    /// Validates and creates an integer or floating-point Counter.
    ///
    /// All numbers must be finite, `min <= value <= max`, and `step > 0`.
    ///
    /// ```rust
    /// use rutter::Widget;
    /// use taffy::prelude::Style;
    ///
    /// let counter: Widget<'_, ()> = Widget::try_counter(1, 0, 9, 1, |_| (), Style::default(), "Quantity")?;
    /// let amount: Widget<'_, ()> = Widget::try_counter(0.5, 0.0, 1.0, 0.125, |_| (), Style::default(), "Amount")
    ///     .expect("finite fractional parameters");
    /// # Ok::<(), rutter::CounterConfigError>(())
    /// ```
    pub fn try_counter<N: CounterInput>(
        value: N,
        min: N,
        max: N,
        step: N,
        on_change: fn(N) -> Msg,
        style: Style,
        label: &'a str,
    ) -> Result<Self, CounterConfigError<N>> {
        validate_counter(value, min, max, step)?;
        Ok(Self::counter(
            value, min, max, step, on_change, style, label,
        ))
    }

    /// Creates a native Counter with an owned, per-instance callback.
    ///
    /// Numeric behavior is identical to [`Self::counter`]. Move an immutable
    /// context snapshot into the closure to retain source identity and epoch in
    /// each message. Runtime metadata uses the current view's callback, including
    /// during hold repeat after a view rebuild; queued messages keep their capture.
    /// Captures must be owned and `Send + Sync`; the callback runs on the UI thread.
    ///
    /// ```rust
    /// use rutter::Widget;
    /// let context = (String::from("panel"), String::from("instance"), 7_u64);
    /// let counter = Widget::try_counter_with(
    ///     1_i64, 0, 9, 1,
    ///     move |value| (context.clone(), value),
    ///     taffy::Style::default(), "Quantity",
    /// ).unwrap();
    /// ```
    pub fn counter_with<N: CounterInput>(
        value: N,
        min: N,
        max: N,
        step: N,
        on_change: impl Fn(N) -> Msg + Send + Sync + 'static,
        style: Style,
        label: &'a str,
    ) -> Self {
        Self::Counter {
            id: AUTO_ID,
            config: N::configure_with(CapturedCounterParameters {
                value,
                min,
                max,
                step,
                on_change: ChangeCallback::new(on_change),
            }),
            style,
            label,
        }
    }

    /// Validates and creates a captured-callback Counter, as in [`Self::try_counter`].
    pub fn try_counter_with<N: CounterInput>(
        value: N,
        min: N,
        max: N,
        step: N,
        on_change: impl Fn(N) -> Msg + Send + Sync + 'static,
        style: Style,
        label: &'a str,
    ) -> Result<Self, CounterConfigError<N>> {
        validate_counter(value, min, max, step)?;
        Ok(Self::counter_with(
            value, min, max, step, on_change, style, label,
        ))
    }

    pub fn select(
        options: &'a [&'a str],
        selected_index: usize,
        on_change: fn(usize) -> Msg,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
    ) -> Self {
        Self::Select {
            id: AUTO_ID,
            options,
            selected_index,
            on_change,
            style,
            label,
            placeholder,
        }
    }

    pub fn try_select(
        options: &'a [&'a str],
        selected_index: usize,
        on_change: fn(usize) -> Msg,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
    ) -> Result<Self, WidgetConfigError> {
        if options.is_empty() || selected_index >= options.len() {
            return Err(WidgetConfigError::SelectedIndexOutOfBounds);
        }
        Ok(Self::select(
            options,
            selected_index,
            on_change,
            style,
            label,
            placeholder,
        ))
    }

    /// Creates a native Select with an owned, per-instance callback.
    ///
    /// The closure has the same capture and rebuild semantics as
    /// [`Self::counter_with`]. Selection, keyboard and accessibility behavior
    /// follow the same native path as [`Self::select`].
    ///
    /// ```rust
    /// use rutter::Widget;
    /// let context = (String::from("panel"), String::from("instance"), 7_u64);
    /// let select = Widget::try_select_with(
    ///     &["Compact", "Expanded"], 0,
    ///     move |index| (context.clone(), index),
    ///     taffy::Style::default(), "Mode", "Choose a mode",
    /// ).unwrap();
    /// ```
    pub fn select_with(
        options: &'a [&'a str],
        selected_index: usize,
        on_change: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
    ) -> Self {
        Self::SelectWith {
            id: AUTO_ID,
            options,
            selected_index,
            on_change: ChangeCallback::new(on_change),
            style,
            label,
            placeholder,
        }
    }

    /// Validates and creates a captured-callback Select, as in [`Self::try_select`].
    pub fn try_select_with(
        options: &'a [&'a str],
        selected_index: usize,
        on_change: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
        label: &'a str,
        placeholder: &'a str,
    ) -> Result<Self, WidgetConfigError> {
        if options.is_empty() || selected_index >= options.len() {
            return Err(WidgetConfigError::SelectedIndexOutOfBounds);
        }
        Ok(Self::select_with(
            options,
            selected_index,
            on_change,
            style,
            label,
            placeholder,
        ))
    }

    pub fn progress_bar(value: f32, indeterminate: bool, style: Style) -> Self {
        Self::ProgressBar {
            id: AUTO_ID,
            value,
            indeterminate,
            style,
        }
    }

    pub fn spinner(style: Style) -> Self {
        Self::Spinner { id: AUTO_ID, style }
    }

    pub fn scroll_view(child: Widget<'a, Msg>, style: Style) -> Self {
        Self::ScrollView {
            id: AUTO_ID,
            child: Box::new(child),
            style,
        }
    }

    /// Creates a semantic heading that an enclosing table of contents discovers.
    ///
    /// ```rust
    /// use rutter::{HeadingLevel, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let heading: Widget<'_, ()> = Widget::heading(HeadingLevel::H2, "Install", Style::default());
    /// ```
    pub fn heading(level: HeadingLevel, content: impl Into<String>, style: Style) -> Self {
        Self::Heading {
            content: content.into(),
            level,
            style,
            color: None,
        }
    }

    /// Creates a scrollable document with a single-column inline navigation list.
    ///
    /// An absolute style height constrains the document viewport. Relative and
    /// flex sizing establish the table's minimum allocation while navigation
    /// remains fully visible without receiving a scrollbar.
    ///
    /// ```rust
    /// use rutter::{HeadingLevel, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let document: Widget<'_, ()> = Widget::table_of_contents(
    ///     "Contents",
    ///     Widget::Column {
    ///         children: vec![Widget::heading(HeadingLevel::H1, "Overview", Style::default())],
    ///         style: Style::default(),
    ///     },
    ///     Style::default(),
    /// );
    /// ```
    pub fn table_of_contents(title: &'a str, child: Widget<'a, Msg>, style: Style) -> Self {
        Self::table_of_contents_with_options(title, child, style, TableOfContentsOptions::default())
    }

    /// Creates a scrollable document with configurable navigation columns and accordion behavior.
    ///
    /// ```
    /// use rutter::{TableOfContentsOptions, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let options = TableOfContentsOptions::new(2).unwrap().with_accordion(());
    /// let contents: Widget<'_, ()> = Widget::table_of_contents_with_options(
    ///     "On this page",
    ///     Widget::Column { children: vec![], style: Style::default() },
    ///     Style::default(),
    ///     options,
    /// );
    /// ```
    pub fn table_of_contents_with_options(
        title: &'a str,
        child: Widget<'a, Msg>,
        style: Style,
        options: TableOfContentsOptions<Msg>,
    ) -> Self {
        Self::TableOfContents {
            id: AUTO_ID,
            title,
            child: Box::new(child),
            style,
            options,
        }
    }

    /// Creates a semantic table with sticky headers and no row interaction.
    ///
    /// ```rust
    /// use rutter::{TableColumn, TableColumnKey, TableColumnWidth, TableModel, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let columns = vec![TableColumn::new(
    ///     TableColumnKey::new(1),
    ///     "Name",
    ///     TableColumnWidth::flex(120.0, 1).unwrap(),
    /// )];
    /// let model = TableModel::new("People", columns, Vec::new()).unwrap();
    /// let table: Widget<'_, ()> = Widget::table(model, Style::default());
    /// ```
    pub fn table(model: TableModel<'a>, style: Style) -> Self {
        Self::table_with_options(model, TableOptions::default(), style)
    }

    /// Builds an explorer from a validated snapshot without accessing the filesystem.
    /// Give `style` a bounded height. Apply accepted events in the app's update
    /// handler and pass the updated model or selection on the next view.
    ///
    /// ```
    /// use rutter::{ChangeCallback, FileTreeEvent, FileTreeItem, FileTreeKey, FileTreeKind,
    ///     FileTreeModel, FileTreeOptions, Widget};
    /// use taffy::prelude::{Size, Style};
    ///
    /// let key = FileTreeKey::new(1).unwrap();
    /// let model = FileTreeModel::try_new(vec![FileTreeItem::new(key, "README.md", FileTreeKind::File)]).unwrap();
    /// let tree: Widget<'_, FileTreeEvent> = Widget::file_tree(
    ///     model,
    ///     FileTreeOptions::new("Project files"),
    ///     ChangeCallback::new(|event| event),
    ///     Style { size: Size::from_lengths(280.0, 240.0), ..Style::default() },
    /// ).with_id(70);
    /// ```
    pub fn file_tree(
        model: FileTreeModel,
        options: FileTreeOptions<'a>,
        on_event: ChangeCallback<FileTreeEvent, Msg>,
        style: Style,
    ) -> Self {
        Self::FileTree {
            id: AUTO_ID,
            model,
            options,
            on_event,
            style,
        }
    }

    /// Creates a semantic table with controlled sorting and row selection.
    ///
    /// ```rust
    /// use rutter::{TableColumn, TableColumnKey, TableColumnWidth, TableModel, TableOptions, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let columns = vec![TableColumn::new(
    ///     TableColumnKey::new(1), "Name", TableColumnWidth::fixed(160.0).unwrap(),
    /// )];
    /// let model = TableModel::new("People", columns, Vec::new()).unwrap();
    /// let table: Widget<'_, ()> = Widget::table_with_options(
    ///     model, TableOptions::default(), Style::default(),
    /// );
    /// ```
    pub fn table_with_options(
        model: TableModel<'a>,
        options: TableOptions<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::Table {
            id: AUTO_ID,
            model,
            options,
            style,
        }
    }

    pub fn accordion(
        title: &'a str,
        expanded: bool,
        on_toggle: Msg,
        child: Widget<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::Accordion {
            id: AUTO_ID,
            title,
            expanded,
            on_toggle,
            child: Box::new(child),
            style,
        }
    }

    /// Creates a checkbox with owned, shared callback context and native automatic identity.
    pub fn checkbox_with(
        checked: bool,
        on_change: impl Fn(bool) -> Msg + Send + Sync + 'static,
        label: &'a str,
        style: Style,
    ) -> Self {
        Self::CheckboxWith {
            checked,
            on_change: ChangeCallback::new(on_change),
            label,
            style,
        }
    }

    /// Creates a switch with owned, shared callback context and native automatic identity.
    pub fn switch_with(
        checked: bool,
        on_change: impl Fn(bool) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::SwitchWith {
            checked,
            on_change: ChangeCallback::new(on_change),
            style,
        }
    }

    /// Creates a radio with owned context. Selecting calls the zero-argument closure.
    pub fn radio_with(
        selected: bool,
        on_select: impl Fn() -> Msg + Send + Sync + 'static,
        label: &'a str,
        style: Style,
    ) -> Self {
        Self::RadioWith {
            selected,
            on_select: ChangeCallback::new(move |()| on_select()),
            label,
            style,
        }
    }

    /// Creates a tab bar with owned, shared callback context and native tab focus IDs.
    pub fn tab_bar_with(
        tabs: &'a [&'a str],
        active: usize,
        on_change: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::TabBarWith {
            id: AUTO_ID,
            tabs,
            active,
            on_change: ChangeCallback::new(on_change),
            style,
        }
    }

    pub fn tab_bar(
        tabs: &'a [&'a str],
        active: usize,
        on_change: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::TabBar {
            id: AUTO_ID,
            tabs,
            active,
            on_change,
            style,
        }
    }

    /// Creates a controlled tab bar with optional SVG icons, per-item disabled
    /// states and configurable orientation and appearance. `active` and the
    /// callback use the original item indices, including disabled items.
    /// Allocate a bounded width and height via `style`; panels are app-owned.
    pub fn tab_bar_configured(
        tabs: &'a [TabItem<'a>],
        active: usize,
        on_change: impl Fn(usize) -> Msg + Send + Sync + 'static,
        options: TabBarOptions,
        style: Style,
    ) -> Self {
        Self::TabBarConfigured {
            id: AUTO_ID,
            tabs,
            active,
            on_change: ChangeCallback::new(on_change),
            options,
            style,
        }
    }

    /// Adds a zero-flow overlay to its parent. Place it after the parent's
    /// ordinary children; the parent must have a nonzero layout size without it.
    /// A drawer inside the panel body is bounded by its own immediate host.
    /// Provide a [`Widget::ScrollView`] in the body for overflowing content.
    /// `label` is the accessible name. Swipes commit on pointer release.
    pub fn drawer(
        label: &'a str,
        open: bool,
        options: DrawerOptions<'a>,
        child: Widget<'a, Msg>,
        on_event: impl Fn(DrawerEvent) -> Msg + Send + Sync + 'static,
    ) -> Self {
        Self::Drawer {
            id: AUTO_ID,
            label,
            open,
            options,
            child: Box::new(child),
            on_event: ChangeCallback::new(on_event),
        }
    }

    /// Shows a blocking card sized to its laid-out child. The child owns the
    /// form padding; content past the available height scrolls inside the card.
    pub fn modal(
        visible: bool,
        child: Widget<'a, Msg>,
        on_dismiss: Option<Msg>,
        style: Style,
    ) -> Self {
        Self::Modal {
            id: AUTO_ID,
            visible,
            child: Box::new(child),
            on_dismiss,
            style,
        }
    }

    /// Shows a centered confirmation sized to its wrapped title and message.
    /// In short viewports the text scrolls while the action row stays visible.
    #[allow(clippy::too_many_arguments)]
    pub fn dialog(
        title: &'a str,
        message: &'a str,
        confirm_label: &'a str,
        cancel_label: &'a str,
        visible: bool,
        on_confirm: Msg,
        on_cancel: Msg,
        on_dismiss: Option<Msg>,
        style: Style,
        child: Widget<'a, Msg>,
    ) -> Self {
        Self::Dialog {
            id: AUTO_ID,
            title,
            message,
            confirm_label,
            cancel_label,
            visible,
            on_confirm,
            on_cancel,
            on_dismiss,
            position: DialogPosition::Center,
            style,
            child: Box::new(child),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn dialog_positioned(
        title: &'a str,
        message: &'a str,
        confirm_label: &'a str,
        cancel_label: &'a str,
        visible: bool,
        position: DialogPosition,
        on_confirm: Msg,
        on_cancel: Msg,
        on_dismiss: Option<Msg>,
        style: Style,
        child: Widget<'a, Msg>,
    ) -> Self {
        Self::Dialog {
            id: AUTO_ID,
            title,
            message,
            confirm_label,
            cancel_label,
            visible,
            on_confirm,
            on_cancel,
            on_dismiss,
            position,
            style,
            child: Box::new(child),
        }
    }

    pub fn with_dialog_position(mut self, position: DialogPosition) -> Self {
        if let Self::Dialog { position: slot, .. } = &mut self {
            *slot = position;
        }
        self
    }

    /// Shows a compact notification with a built-in status icon and a close button.
    /// The close button and timeout both use `on_dismiss` when provided. After
    /// manual dismissal, set `visible` to `false` before showing this toast again.
    /// Use [`Widget::toast_with`] to supply a custom SVG icon.
    pub fn toast(
        visible: bool,
        message: &'a str,
        kind: ToastKind,
        position: ToastPosition,
        duration_ms: u32,
        on_dismiss: Option<Msg>,
    ) -> Self {
        Self::Toast {
            id: AUTO_ID,
            visible,
            message,
            kind,
            position,
            duration_ms,
            on_dismiss,
        }
    }

    /// Shows a configurable toast with a title, optional description, SVG and
    /// action. Changing `visible` from false to true shows a new notification.
    /// An enabled action emits its message and closes the toast; `on_dismiss`
    /// is reserved for the close button and timeouts.
    pub fn toast_with(
        visible: bool,
        content: ToastContent<'a, Msg>,
        kind: ToastKind,
        options: ToastOptions,
        on_dismiss: Option<Msg>,
    ) -> Self {
        Self::ToastWith {
            id: AUTO_ID,
            spec: Box::new(ToastSpec {
                visible,
                content,
                kind,
                options,
                on_dismiss,
                task: None,
            }),
        }
    }

    /// Shows one toast for the lifetime of a task. Keep the same widget ID
    /// across phases. The timeout starts at completion, and dismissing the
    /// toast does not cancel the task or reopen it when it completes.
    pub fn toast_promise(
        task: &ToastPromise,
        messages: ToastPromiseContent<'a, Msg>,
        options: ToastOptions,
        on_dismiss: Option<Msg>,
    ) -> Self {
        let phase = task.phase();
        let (content, kind) = match phase {
            ToastPhase::Loading => (messages.loading, ToastKind::Info),
            ToastPhase::Success => (messages.success, ToastKind::Success),
            ToastPhase::Error => (messages.error, ToastKind::Error),
        };
        Self::ToastWith {
            id: AUTO_ID,
            spec: Box::new(ToastSpec {
                visible: true,
                content,
                kind,
                options,
                on_dismiss,
                task: Some((task.clone(), phase)),
            }),
        }
    }

    /// Shows a passive tooltip when an enabled child is hovered or gains direct
    /// focus through keyboard tab navigation or an accessibility focus action.
    ///
    /// Text and key labels are added to the child's accessible description where
    /// it exposes accessibility nodes. The tooltip does not take focus, handle
    /// pointer input, or register a shortcut. A pointer press dismisses the
    /// focus-triggered hint without clearing widget focus. Long text may ellipsize
    /// visually, and the popup is hidden when it cannot fit above or below the anchor.
    pub fn tooltip_with_kbd(
        child: Widget<'a, Msg>,
        text: &'a str,
        keys: crate::Kbd<'a>,
        style: Style,
    ) -> Self {
        Self::TooltipWithKbd {
            child: Box::new(child),
            text,
            keys,
            style,
        }
    }

    /// Wraps a child with a right-click menu anchored at the pointer position.
    ///
    /// Entries and labels remain borrowed. Enabled submenus open on hover or
    /// activation; arrow navigation follows the application's layout direction.
    /// Leaf activation emits its message and dismisses the entire menu chain.
    /// Each panel is capped at 320 logical pixels; use [`Self::context_menu_with`]
    /// to change this limit.
    ///
    /// ```
    /// use rutter::{ContextMenuEntry, Widget};
    /// use taffy::prelude::Style;
    /// let entries = [ContextMenuEntry::submenu("Edit", vec![
    ///     ContextMenuEntry::item("Copy", 1_u8),
    ///     ContextMenuEntry::disabled("Paste"),
    /// ])];
    /// let menu = Widget::context_menu(
    ///     Widget::Spacer { style: Style::default() }, &entries, Style::default(),
    /// );
    /// ```
    pub fn context_menu(
        child: Widget<'a, Msg>,
        entries: &'a [ContextMenuEntry<'a, Msg>],
        style: Style,
    ) -> Self {
        Self::ContextMenu {
            id: AUTO_ID,
            child: Box::new(child),
            entries,
            style,
        }
    }

    /// Wraps a child with a right-click menu and custom panel sizing.
    ///
    /// Sizing applies to both the root and submenus, not to the wrapped child.
    /// Interaction and entry ownership match [`Self::context_menu`].
    ///
    /// ```
    /// use rutter::{ContextMenuEntry, ContextMenuOptions, Widget};
    /// use taffy::prelude::Style;
    /// let entries = [ContextMenuEntry::item("Copy", 1_u8)];
    /// let menu = Widget::context_menu_with(
    ///     Widget::Spacer { style: Style::default() },
    ///     &entries,
    ///     ContextMenuOptions { max_height: 480.0 },
    ///     Style::default(),
    /// );
    /// ```
    pub fn context_menu_with(
        child: Widget<'a, Msg>,
        entries: &'a [ContextMenuEntry<'a, Msg>],
        options: ContextMenuOptions,
        style: Style,
    ) -> Self {
        Self::ContextMenuWith {
            id: AUTO_ID,
            child: Box::new(child),
            entries,
            options,
            style,
        }
    }

    pub(crate) fn context_menu_spec(
        &self,
    ) -> Option<(&'a [ContextMenuEntry<'a, Msg>], ContextMenuOptions)> {
        match self {
            Self::ContextMenu { entries, .. } => Some((entries, ContextMenuOptions::default())),
            Self::ContextMenuWith {
                entries, options, ..
            } => Some((entries, *options)),
            _ => None,
        }
    }

    /// Creates an engine-owned menu button whose label is also its accessibility label.
    ///
    /// ```rust
    /// use rutter::{DropdownMenuEntry, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { Save }
    /// let menu = Widget::dropdown_menu(
    ///     "File",
    ///     vec![DropdownMenuEntry::item("Save", Msg::Save)],
    ///     Style::default(),
    /// );
    /// assert!(matches!(menu, Widget::DropdownMenu { label: "File", .. }));
    /// ```
    pub fn dropdown_menu(
        label: &'a str,
        entries: Vec<DropdownMenuEntry<'a, Msg>>,
        style: Style,
    ) -> Self {
        Self::DropdownMenu {
            id: AUTO_ID,
            label,
            entries,
            style,
        }
    }

    pub fn popover(
        open: bool,
        anchor: Widget<'a, Msg>,
        content: Widget<'a, Msg>,
        on_dismiss: Option<Msg>,
        style: Style,
        popup_style: Style,
    ) -> Self {
        Self::Popover {
            id: AUTO_ID,
            open,
            anchor: Box::new(anchor),
            content: Box::new(content),
            on_dismiss,
            style,
            popup_style,
        }
    }

    /// Creates a horizontally virtualized carousel from visual item widgets.
    ///
    /// Item widgets are materialized only for the visible range plus one
    /// overscan item and receive isolated runtime state, matching
    /// [`Widget::virtual_list_content`].
    ///
    /// ```rust
    /// use rutter::{CarouselConfig, Widget};
    /// use taffy::prelude::Style;
    ///
    /// #[derive(Clone)]
    /// enum Msg { Select(usize) }
    /// let cards = |index| Some(Widget::Text {
    ///     content: format!("Card {}", index + 1),
    ///     style: Style::default(),
    ///     color: None,
    ///     size: 14.0,
    /// });
    /// let config = CarouselConfig::weighted([1, 6, 1]).unwrap();
    /// let carousel = Widget::carousel_view(20, cards, Msg::Select, config, Style::default());
    /// ```
    pub fn carousel_view<ItemBuilder>(
        item_count: usize,
        items: ItemBuilder,
        on_select: fn(usize) -> Msg,
        config: CarouselConfig,
        style: Style,
    ) -> Self
    where
        ItemBuilder: Fn(usize) -> Option<Widget<'a, Msg>> + 'a,
    {
        Self::CarouselView {
            id: AUTO_ID,
            item_count,
            items: Box::new(items),
            on_select,
            config,
            style,
        }
    }

    /// Creates a horizontally virtualized carousel with keyed interactive descendants.
    ///
    /// Build a [`KeyedVirtualItems`] source once per view. Its stable keys scope
    /// child IDs, focus, and runtime state while only visible cards are retained.
    ///
    /// ```rust
    /// use rutter::{CarouselConfig, KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let keys = [VirtualItemKey::new(1).unwrap()];
    /// let build = |_| Some(Widget::Button { text: "Launch", on_press: (), style: Style::default(), color: None, variant: Default::default() });
    /// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
    /// let _ = Widget::interactive_carousel_view(
    ///     items, |_| (), CarouselConfig::uncontained(120.0).unwrap(), Style::default(),
    /// );
    /// ```
    pub fn interactive_carousel_view(
        items: KeyedVirtualItems<'a, Msg>,
        on_select: fn(usize) -> Msg,
        config: CarouselConfig,
        style: Style,
    ) -> Self {
        Self::InteractiveCarouselView {
            id: AUTO_ID,
            items,
            on_select,
            config,
            style,
        }
    }

    pub fn virtual_list(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        on_select: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::VirtualList {
            id: AUTO_ID,
            item_height,
            item_count,
            items,
            on_select,
            style,
        }
    }

    /// Creates a virtual list with an explicit typed selection configuration.
    ///
    /// [`VirtualSelection::Single`] keeps the single-index callback. With
    /// [`VirtualSelection::Multiple`], pointer dragging selects list ranges and
    /// the callback receives the full sorted selection.
    ///
    /// ```rust
    /// use rutter::{VirtualSelection, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { SelectionChanged(Vec<usize>) }
    /// let selected: [usize; 0] = [];
    /// let rows = |_| Some(String::from("Row"));
    /// let _ = Widget::virtual_list_with_selection(
    ///     32.0, 10, &rows, VirtualSelection::multiple(&selected, Msg::SelectionChanged), Style::default(),
    /// );
    /// ```
    pub fn virtual_list_with_selection(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualListWithSelection {
            id: AUTO_ID,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    /// Creates a virtualized list whose visible rows are rendered from widgets.
    /// Item widgets are visual-only and receive isolated runtime-state maps so
    /// on-demand IDs cannot alias controls in the application tree. A surrounding
    /// [`Widget::context_menu`] exposes the pressed row through
    /// [`crate::ContextMenuTarget::virtual_item`].
    ///
    /// Example:
    ///
    /// ```rust
    /// use rutter::Widget;
    /// use taffy::prelude::Style;
    ///
    /// #[derive(Clone)]
    /// enum Msg {
    ///     Select(usize),
    /// }
    ///
    /// let rows = |index| Some(Widget::Text {
    ///     content: (if index == 0 { "Inbox" } else { "Archive" }).into(),
    ///     style: Style::default(),
    ///     color: None,
    ///     size: 14.0,
    /// });
    /// let list = Widget::virtual_list_content(40.0, 2, &rows, Msg::Select, Style::default());
    /// ```
    pub fn virtual_list_content(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        on_select: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::VirtualListContent {
            id: AUTO_ID,
            item_height,
            item_count,
            items,
            on_select,
            style,
        }
    }

    /// Creates a virtual list with keyed interactive descendant widgets.
    ///
    /// Nested controls receive pointer, keyboard, and accessibility actions.
    /// A press outside those controls keeps the list's `on_select` behavior.
    ///
    /// ```rust
    /// use rutter::{KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let keys = [VirtualItemKey::new(1).unwrap()];
    /// let build = |_| Some(Widget::Button { text: "Open", on_press: (), style: Style::default(), color: None, variant: Default::default() });
    /// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
    /// let _ = Widget::interactive_virtual_list_content(36.0, items, |_| (), Style::default());
    /// ```
    pub fn interactive_virtual_list_content(
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::InteractiveVirtualListContent {
            id: AUTO_ID,
            item_height,
            items,
            on_select,
            style,
        }
    }

    /// Creates a content-based virtual list with explicit selection configuration.
    ///
    /// Visible item widgets remain visual-only, matching
    /// [`Widget::virtual_list_content`], while selection remains controlled by
    /// [`VirtualSelection`].
    ///
    /// ```rust
    /// use rutter::{VirtualSelection, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { SelectionChanged(Vec<usize>) }
    /// let selected: [usize; 0] = [];
    /// let rows = |_| Some(Widget::Text { content: "Row".into(), color: None, size: 14.0, style: Style::default() });
    /// let _ = Widget::virtual_list_content_with_selection(
    ///     32.0, 10, &rows, VirtualSelection::multiple(&selected, Msg::SelectionChanged), Style::default(),
    /// );
    /// ```
    pub fn virtual_list_content_with_selection(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualListContentWithSelection {
            id: AUTO_ID,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    pub fn virtual_grid(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        on_select: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::VirtualGrid {
            id: AUTO_ID,
            columns,
            item_height,
            item_count,
            items,
            on_select,
            style,
        }
    }

    /// Creates a virtual grid with an explicit typed selection configuration.
    ///
    /// [`VirtualSelection::Single`] keeps the single-index callback. With
    /// [`VirtualSelection::Multiple`], pointer dragging selects grid rectangles
    /// and the callback receives the full sorted selection.
    ///
    /// ```rust
    /// use rutter::{VirtualSelection, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { SelectionChanged(Vec<usize>) }
    /// let selected: [usize; 0] = [];
    /// let cells = |_| Some(String::from("Cell"));
    /// let _ = Widget::virtual_grid_with_selection(
    ///     3, 48.0, 12, &cells, VirtualSelection::multiple(&selected, Msg::SelectionChanged), Style::default(),
    /// );
    /// ```
    pub fn virtual_grid_with_selection(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualGridWithSelection {
            id: AUTO_ID,
            columns,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    /// Creates a virtualized grid whose visible cells are rendered from widgets.
    /// Cell widgets are visual-only and receive isolated runtime-state maps so
    /// on-demand IDs cannot alias controls in the application tree. A surrounding
    /// [`Widget::context_menu`] exposes the pressed cell through
    /// [`crate::ContextMenuTarget::virtual_item`].
    ///
    /// Example:
    ///
    /// ```rust
    /// use rutter::Widget;
    /// use taffy::prelude::Style;
    ///
    /// #[derive(Clone)]
    /// enum Msg {
    ///     Open(usize),
    /// }
    ///
    /// let cells = |index| Some(Widget::Text {
    ///     content: (if index == 0 { "File" } else { "Folder" }).into(),
    ///     style: Style::default(),
    ///     color: None,
    ///     size: 14.0,
    /// });
    /// let grid = Widget::virtual_grid_content(3, 48.0, 6, &cells, Msg::Open, Style::default());
    /// ```
    pub fn virtual_grid_content(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        on_select: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::VirtualGridContent {
            id: AUTO_ID,
            columns,
            item_height,
            item_count,
            items,
            on_select,
            style,
        }
    }

    /// Creates a virtual grid with keyed interactive descendant widgets.
    ///
    /// Stable keys, rather than cell indices, retain descendant focus and state
    /// while visible cells move because of filtering or reordering.
    ///
    /// ```rust
    /// use rutter::{KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let keys = [VirtualItemKey::new(1).unwrap()];
    /// let build = |_| Some(Widget::Switch { checked: false, on_change: |_| (), style: Style::default() });
    /// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
    /// let _ = Widget::interactive_virtual_grid_content(2, 48.0, items, |_| (), Style::default());
    /// ```
    pub fn interactive_virtual_grid_content(
        columns: usize,
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: fn(usize) -> Msg,
        style: Style,
    ) -> Self {
        Self::InteractiveVirtualGridContent {
            id: AUTO_ID,
            columns,
            item_height,
            items,
            on_select,
            style,
        }
    }

    /// Creates a content-based virtual grid with explicit selection configuration.
    ///
    /// Visible item widgets remain visual-only, matching
    /// [`Widget::virtual_grid_content`], while pointer dragging selects a
    /// controlled rectangular cell region.
    ///
    /// ```rust
    /// use rutter::{VirtualSelection, Widget};
    /// use taffy::prelude::Style;
    ///
    /// enum Msg { SelectionChanged(Vec<usize>) }
    /// let selected: [usize; 0] = [];
    /// let cells = |_| Some(Widget::Text { content: "Cell".into(), color: None, size: 14.0, style: Style::default() });
    /// let _ = Widget::virtual_grid_content_with_selection(
    ///     3, 48.0, 12, &cells, VirtualSelection::multiple(&selected, Msg::SelectionChanged), Style::default(),
    /// );
    /// ```
    pub fn virtual_grid_content_with_selection(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelection<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualGridContentWithSelection {
            id: AUTO_ID,
            columns,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    /// Creates a visual carousel with an owned selection callback.
    pub fn carousel_view_with(
        item_count: usize,
        items: impl Fn(usize) -> Option<Widget<'a, Msg>> + 'a,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        config: CarouselConfig,
        style: Style,
    ) -> Self {
        Self::CarouselViewWith {
            id: AUTO_ID,
            item_count,
            items: Box::new(items),
            on_select: ChangeCallback::new(on_select),
            config,
            style,
        }
    }

    /// Creates a keyed interactive carousel with an owned selection callback.
    pub fn interactive_carousel_view_with(
        items: KeyedVirtualItems<'a, Msg>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        config: CarouselConfig,
        style: Style,
    ) -> Self {
        Self::InteractiveCarouselViewWith {
            id: AUTO_ID,
            items,
            on_select: ChangeCallback::new(on_select),
            config,
            style,
        }
    }

    /// Creates a keyed interactive list with an owned selection callback.
    pub fn interactive_virtual_list_content_with(
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::InteractiveVirtualListContentWith {
            id: AUTO_ID,
            item_height,
            items,
            on_select: ChangeCallback::new(on_select),
            style,
        }
    }

    /// Creates a keyed interactive grid with an owned selection callback.
    pub fn interactive_virtual_grid_content_with(
        columns: usize,
        item_height: f32,
        items: KeyedVirtualItems<'a, Msg>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::InteractiveVirtualGridContentWith {
            id: AUTO_ID,
            columns,
            item_height,
            items,
            on_select: ChangeCallback::new(on_select),
            style,
        }
    }

    /// Creates a string list with an owned single-selection callback.
    pub fn virtual_list_with(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::virtual_list_with_selection_with(
            item_height,
            item_count,
            items,
            VirtualSelectionWith::single(on_select),
            style,
        )
    }

    /// Creates a string list with captured single or controlled multiple selection.
    pub fn virtual_list_with_selection_with(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualListWith {
            id: AUTO_ID,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    /// Creates a visual-content list with an owned single-selection callback.
    pub fn virtual_list_content_with(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::virtual_list_content_with_selection_with(
            item_height,
            item_count,
            items,
            VirtualSelectionWith::single(on_select),
            style,
        )
    }

    /// Creates a visual-content list with captured single or multiple selection.
    pub fn virtual_list_content_with_selection_with(
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualListContentWith {
            id: AUTO_ID,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    /// Creates a string grid with an owned single-selection callback.
    pub fn virtual_grid_with(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::virtual_grid_with_selection_with(
            columns,
            item_height,
            item_count,
            items,
            VirtualSelectionWith::single(on_select),
            style,
        )
    }

    /// Creates a string grid with captured single or controlled multiple selection.
    pub fn virtual_grid_with_selection_with(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<String>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualGridWith {
            id: AUTO_ID,
            columns,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    /// Creates a visual-content grid with an owned single-selection callback.
    pub fn virtual_grid_content_with(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        on_select: impl Fn(usize) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::virtual_grid_content_with_selection_with(
            columns,
            item_height,
            item_count,
            items,
            VirtualSelectionWith::single(on_select),
            style,
        )
    }

    /// Creates a visual-content grid with captured single or multiple selection.
    pub fn virtual_grid_content_with_selection_with(
        columns: usize,
        item_height: f32,
        item_count: usize,
        items: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
        selection: VirtualSelectionWith<'a, Msg>,
        style: Style,
    ) -> Self {
        Self::VirtualGridContentWith {
            id: AUTO_ID,
            columns,
            item_height,
            item_count,
            items,
            selection,
            style,
        }
    }

    pub fn with_id(mut self, id: u64) -> Self {
        self.assign_raw_id(id);
        self
    }

    fn assign_raw_id(&mut self, id: u64) -> bool {
        match self {
            Self::DirectionProvider { child, .. } => child.assign_raw_id(id),
            Self::TextInput { id: slot, .. }
            | Self::TextInputWithKbd { id: slot, .. }
            | Self::Badge { id: slot, .. }
            | Self::Avatar { id: slot, .. }
            | Self::AvatarGroup { id: slot, .. }
            | Self::TextInputWith { id: slot, .. }
            | Self::TextArea { id: slot, .. }
            | Self::TextAreaWith { id: slot, .. }
            | Self::SearchBar { id: slot, .. }
            | Self::SearchBarWith { id: slot, .. }
            | Self::ComboBox { id: slot, .. }
            | Self::ComboBoxWith { id: slot, .. }
            | Self::Slider { id: slot, .. }
            | Self::SliderWith { id: slot, .. }
            | Self::Counter { id: slot, .. }
            | Self::Clock { id: slot, .. }
            | Self::Select { id: slot, .. }
            | Self::SelectWith { id: slot, .. }
            | Self::ProgressBar { id: slot, .. }
            | Self::Spinner { id: slot, .. }
            | Self::ScrollView { id: slot, .. }
            | Self::TableOfContents { id: slot, .. }
            | Self::Table { id: slot, .. }
            | Self::FileTree { id: slot, .. }
            | Self::Accordion { id: slot, .. }
            | Self::TabBar { id: slot, .. }
            | Self::TabBarWith { id: slot, .. }
            | Self::TabBarConfigured { id: slot, .. }
            | Self::Modal { id: slot, .. }
            | Self::Drawer { id: slot, .. }
            | Self::Dialog { id: slot, .. }
            | Self::Toast { id: slot, .. }
            | Self::ToastWith { id: slot, .. }
            | Self::ContextMenu { id: slot, .. }
            | Self::ContextMenuWith { id: slot, .. }
            | Self::DropdownMenu { id: slot, .. }
            | Self::Breadcrumb { id: slot, .. }
            | Self::Menubar { id: slot, .. }
            | Self::Popover { id: slot, .. }
            | Self::CarouselViewWith { id: slot, .. }
            | Self::InteractiveCarouselViewWith { id: slot, .. }
            | Self::InteractiveVirtualListContentWith { id: slot, .. }
            | Self::InteractiveVirtualGridContentWith { id: slot, .. }
            | Self::VirtualListWith { id: slot, .. }
            | Self::VirtualListContentWith { id: slot, .. }
            | Self::VirtualGridWith { id: slot, .. }
            | Self::VirtualGridContentWith { id: slot, .. }
            | Self::CarouselView { id: slot, .. }
            | Self::InteractiveCarouselView { id: slot, .. }
            | Self::VirtualList { id: slot, .. }
            | Self::VirtualListContent { id: slot, .. }
            | Self::InteractiveVirtualListContent { id: slot, .. }
            | Self::VirtualListWithSelection { id: slot, .. }
            | Self::VirtualListContentWithSelection { id: slot, .. }
            | Self::VirtualGrid { id: slot, .. }
            | Self::VirtualGridContent { id: slot, .. }
            | Self::InteractiveVirtualGridContent { id: slot, .. }
            | Self::VirtualGridWithSelection { id: slot, .. }
            | Self::VirtualGridContentWithSelection { id: slot, .. } => {
                *slot = id;
                true
            }
            _ => false,
        }
    }

    /// Assigns an already validated manual ID while preserving legacy `u64` fields.
    ///
    /// # Example
    /// ```
    /// use rutter::{Widget, WidgetId};
    /// use taffy::prelude::Style;
    ///
    /// let widget: Widget<'_, ()> = Widget::spinner(Style::default())
    ///     .with_widget_id(WidgetId::manual(42).unwrap()).unwrap();
    /// ```
    pub fn with_widget_id(mut self, id: WidgetId) -> Result<Self, WidgetIdError> {
        if self.assign_raw_id(id.get()) {
            return Ok(self);
        }
        Err(WidgetIdError::UnsupportedWidget { value: id.get() })
    }

    /// Validates and assigns a manual ID, rejecting zero and the automatic namespace.
    ///
    /// # Example
    /// ```
    /// use rutter::Widget;
    /// use taffy::prelude::Style;
    ///
    /// let widget: Widget<'_, ()> = Widget::spinner(Style::default()).try_with_id(42).unwrap();
    /// ```
    pub fn try_with_id(self, raw: u64) -> Result<Self, WidgetIdError> {
        self.with_widget_id(WidgetId::manual(raw)?)
    }

    pub fn with_auto_id(self) -> Self {
        self.with_id(AUTO_ID)
    }

    pub(crate) fn id_owner_metadata(&self) -> Option<(Option<u64>, WidgetIdTag, &'static str)> {
        Some(match self {
            Self::Badge { id, .. } => (Some(*id), WidgetIdTag::Badge, "Badge"),
            Self::Avatar { id, .. } => (Some(*id), WidgetIdTag::Avatar, "Avatar"),
            Self::AvatarGroup { id, .. } => (Some(*id), WidgetIdTag::AvatarGroup, "AvatarGroup"),
            Self::Button { .. } | Self::ButtonContent { .. } => {
                (None, WidgetIdTag::Button, "Button")
            }
            Self::Checkbox { .. } | Self::CheckboxWith { .. } => {
                (None, WidgetIdTag::Checkbox, "Checkbox")
            }
            Self::Switch { .. } | Self::SwitchWith { .. } => (None, WidgetIdTag::Switch, "Switch"),
            Self::Radio { .. } | Self::RadioWith { .. } => (None, WidgetIdTag::Radio, "Radio"),
            Self::TextInput {
                id,
                is_password: true,
                ..
            }
            | Self::TextInputWith {
                id,
                is_password: true,
                ..
            }
            | Self::TextInputWithKbd {
                id,
                is_password: true,
                ..
            } => (Some(*id), WidgetIdTag::TextInput, "PasswordTextInput"),
            Self::TextInput { id, .. }
            | Self::TextInputWith { id, .. }
            | Self::TextInputWithKbd { id, .. } => (Some(*id), WidgetIdTag::TextInput, "TextInput"),
            Self::TextArea { id, .. } | Self::TextAreaWith { id, .. } => {
                (Some(*id), WidgetIdTag::TextArea, "TextArea")
            }
            Self::SearchBar { id, .. } | Self::SearchBarWith { id, .. } => {
                (Some(*id), WidgetIdTag::SearchBar, "SearchBar")
            }
            Self::ComboBox { id, .. } | Self::ComboBoxWith { id, .. } => {
                (Some(*id), WidgetIdTag::ComboBox, "ComboBox")
            }
            Self::Slider { id, .. } | Self::SliderWith { id, .. } => {
                (Some(*id), WidgetIdTag::Slider, "Slider")
            }
            Self::Counter { id, .. } => (Some(*id), WidgetIdTag::Counter, "Counter"),
            Self::Clock { id, .. } => (Some(*id), WidgetIdTag::Clock, "Clock"),
            Self::Select { id, .. } | Self::SelectWith { id, .. } => {
                (Some(*id), WidgetIdTag::Select, "Select")
            }
            Self::ProgressBar { id, .. } => (Some(*id), WidgetIdTag::ProgressBar, "ProgressBar"),
            Self::Spinner { id, .. } => (Some(*id), WidgetIdTag::Spinner, "Spinner"),
            Self::ScrollView { id, .. } => (Some(*id), WidgetIdTag::ScrollView, "ScrollView"),
            Self::TableOfContents { id, .. } => {
                (Some(*id), WidgetIdTag::TableOfContents, "TableOfContents")
            }
            Self::Table { id, .. } => (Some(*id), WidgetIdTag::Table, "Table"),
            Self::FileTree { id, .. } => (Some(*id), WidgetIdTag::FileTree, "FileTree"),
            Self::Accordion { id, .. } => (Some(*id), WidgetIdTag::Accordion, "Accordion"),
            Self::TabBar { id, .. }
            | Self::TabBarWith { id, .. }
            | Self::TabBarConfigured { id, .. } => (Some(*id), WidgetIdTag::TabBar, "TabBar"),
            Self::Modal { id, .. } => (Some(*id), WidgetIdTag::Modal, "Modal"),
            Self::Drawer { id, .. } => (Some(*id), WidgetIdTag::Drawer, "Drawer"),
            Self::Dialog { id, .. } => (Some(*id), WidgetIdTag::Dialog, "Dialog"),
            Self::Toast { id, .. } | Self::ToastWith { id, .. } => {
                (Some(*id), WidgetIdTag::Toast, "Toast")
            }
            Self::ContextMenu { id, .. } | Self::ContextMenuWith { id, .. } => {
                (Some(*id), WidgetIdTag::ContextMenu, "ContextMenu")
            }
            Self::DropdownMenu { id, .. } => (Some(*id), WidgetIdTag::DropdownMenu, "DropdownMenu"),
            Self::Breadcrumb { id, .. } => (Some(*id), WidgetIdTag::Breadcrumb, "Breadcrumb"),
            Self::Menubar { id, .. } => (Some(*id), WidgetIdTag::Menubar, "Menubar"),
            Self::Popover { id, .. } => (Some(*id), WidgetIdTag::Popover, "Popover"),
            Self::CarouselView { id, .. } | Self::CarouselViewWith { id, .. } => {
                (Some(*id), WidgetIdTag::CarouselView, "CarouselView")
            }
            Self::InteractiveCarouselView { id, .. }
            | Self::InteractiveCarouselViewWith { id, .. } => (
                Some(*id),
                WidgetIdTag::CarouselView,
                "InteractiveCarouselView",
            ),
            Self::VirtualList { id, .. }
            | Self::VirtualListWith { id, .. }
            | Self::VirtualListContentWith { id, .. }
            | Self::InteractiveVirtualListContentWith { id, .. }
            | Self::VirtualListContent { id, .. }
            | Self::InteractiveVirtualListContent { id, .. }
            | Self::VirtualListWithSelection { id, .. }
            | Self::VirtualListContentWithSelection { id, .. } => {
                (Some(*id), WidgetIdTag::VirtualList, "VirtualList")
            }
            Self::VirtualGrid { id, .. }
            | Self::VirtualGridWith { id, .. }
            | Self::VirtualGridContentWith { id, .. }
            | Self::InteractiveVirtualGridContentWith { id, .. }
            | Self::VirtualGridContent { id, .. }
            | Self::InteractiveVirtualGridContent { id, .. }
            | Self::VirtualGridWithSelection { id, .. }
            | Self::VirtualGridContentWithSelection { id, .. } => {
                (Some(*id), WidgetIdTag::VirtualGrid, "VirtualGrid")
            }
            Self::Custom { id, .. } => (Some(id.get()), WidgetIdTag::Custom, "Custom"),
            Self::PointerRegion { id, .. } | Self::PointerRegionWith { id, .. } => {
                (Some(id.get()), WidgetIdTag::PointerRegion, "PointerRegion")
            }
            _ => return None,
        })
    }

    pub(crate) fn resolved_id(&self, path: &[usize]) -> Option<u64> {
        let (raw_id, tag, _) = self.without_direction_provider().id_owner_metadata()?;
        Some(resolve_widget_id(raw_id?, tag, path))
    }

    pub(crate) fn keyboard_focus_id(&self, path: &[usize]) -> Option<u64> {
        match self {
            Self::Badge { badge, .. } if badge.is_interactive() => self.resolved_id(path),
            Self::Avatar {
                entries: Some(_), ..
            } => self.resolved_id(path),
            Self::Button { .. } | Self::ButtonContent { .. } => {
                Some(resolve_widget_id(AUTO_ID, WidgetIdTag::Button, path))
            }
            Self::Checkbox { .. } | Self::CheckboxWith { .. } => {
                Some(resolve_widget_id(AUTO_ID, WidgetIdTag::Checkbox, path))
            }
            Self::Switch { .. } | Self::SwitchWith { .. } => {
                Some(resolve_widget_id(AUTO_ID, WidgetIdTag::Switch, path))
            }
            Self::Radio { .. } | Self::RadioWith { .. } => {
                Some(resolve_widget_id(AUTO_ID, WidgetIdTag::Radio, path))
            }
            Self::TextInput { .. }
            | Self::TextInputWith { .. }
            | Self::TextInputWithKbd { .. }
            | Self::TextArea { .. }
            | Self::TextAreaWith { .. }
            | Self::SearchBar { .. }
            | Self::SearchBarWith { .. }
            | Self::ComboBox { .. }
            | Self::ComboBoxWith { .. }
            | Self::Slider { .. }
            | Self::SliderWith { .. }
            | Self::Counter { .. }
            | Self::Select { .. }
            | Self::SelectWith { .. }
            | Self::DropdownMenu { .. }
            | Self::Accordion { .. }
            | Self::TabBar { .. }
            | Self::TabBarWith { .. }
            | Self::TabBarConfigured { .. }
            | Self::CarouselView { .. }
            | Self::CarouselViewWith { .. }
            | Self::InteractiveCarouselViewWith { .. }
            | Self::VirtualListWith { .. }
            | Self::VirtualListContentWith { .. }
            | Self::InteractiveVirtualListContentWith { .. }
            | Self::VirtualGridWith { .. }
            | Self::VirtualGridContentWith { .. }
            | Self::InteractiveVirtualGridContentWith { .. }
            | Self::InteractiveCarouselView { .. }
            | Self::VirtualList { .. }
            | Self::VirtualListContent { .. }
            | Self::InteractiveVirtualListContent { .. }
            | Self::VirtualListWithSelection { .. }
            | Self::VirtualListContentWithSelection { .. }
            | Self::VirtualGrid { .. }
            | Self::VirtualGridContent { .. }
            | Self::InteractiveVirtualGridContent { .. }
            | Self::VirtualGridWithSelection { .. }
            | Self::VirtualGridContentWithSelection { .. } => self.resolved_id(path),
            Self::Custom { widget, .. } if widget.interaction().supports_keyboard() => {
                self.resolved_id(path)
            }
            Self::Table { .. } if self.table_is_interactive() => self.resolved_id(path),
            Self::FileTree { .. } => self.resolved_id(path),
            _ => None,
        }
    }

    pub(crate) fn tab_bar_view(&self) -> Option<TabBarView<'_>> {
        match self {
            Self::TabBar { tabs, active, .. } | Self::TabBarWith { tabs, active, .. } => {
                Some(TabBarView {
                    items: TabItems::Labels(tabs),
                    active: *active,
                    options: TabBarOptions::default(),
                })
            }
            Self::TabBarConfigured {
                tabs,
                active,
                options,
                ..
            } => Some(TabBarView {
                items: TabItems::Items(tabs),
                active: *active,
                options: *options,
            }),
            _ => None,
        }
    }

    pub(crate) fn tab_focus_id(&self, path: &[usize], index: usize) -> Option<u64> {
        match self {
            Self::TabBar { .. } | Self::TabBarWith { .. } | Self::TabBarConfigured { .. } => Some(
                resolve_subwidget_id(self.resolved_id(path)?, WidgetIdTag::Tab, index),
            ),
            _ => None,
        }
    }

    pub(crate) fn table_of_contents_entry_focus_id(
        &self,
        path: &[usize],
        index: usize,
    ) -> Option<u64> {
        match self {
            Self::TableOfContents { .. } => Some(resolve_subwidget_id(
                self.resolved_id(path)?,
                WidgetIdTag::TableOfContentsEntry,
                index,
            )),
            _ => None,
        }
    }

    pub(crate) fn table_of_contents_accordion_focus_id(&self, path: &[usize]) -> Option<u64> {
        let Self::TableOfContents { options, .. } = self else {
            return None;
        };
        let table_id = self.resolved_id(path)?;
        options
            .accordion()
            .map(|_| resolve_table_of_contents_accordion_id(table_id))
    }

    pub(crate) fn table_of_contents_entries_visible(&self) -> bool {
        match self {
            Self::TableOfContents { options, .. } => options.is_expanded(),
            _ => false,
        }
    }

    pub(crate) fn table_of_contents_accordion(&self) -> Option<&TableOfContentsAccordion<Msg>> {
        let Self::TableOfContents { options, .. } = self else {
            return None;
        };
        options.accordion()
    }

    pub(crate) fn table_is_interactive(&self) -> bool {
        let Self::Table { model, options, .. } = self else {
            return false;
        };
        let selectable = !matches!(
            options.effective_selection(),
            crate::TableSelectionWith::None
        );
        let sortable = options.effective_sorting().is_some()
            && model.columns().iter().any(|column| column.is_sortable());
        selectable || sortable
    }

    pub(crate) fn search_popup_id(&self, path: &[usize]) -> Option<u64> {
        self.search_suggestions()?;
        Some(resolve_search_popup_id(self.resolved_id(path)?))
    }

    pub(crate) fn search_suggestion_id(&self, path: &[usize], index: usize) -> Option<u64> {
        let suggestions = self.search_suggestions()?;
        let search_id = self.resolved_id(path)?;
        (index < suggestions.items.len()).then(|| resolve_search_suggestion_id(search_id, index))
    }

    pub(crate) fn search_suggestions(&self) -> Option<SearchSuggestionsWith<'a, Msg>> {
        match self {
            Self::SearchBar {
                suggestions: Some(s),
                ..
            }
            | Self::ComboBox { suggestions: s, .. } => Some(SearchSuggestionsWith {
                items: s.items,
                matcher: s.matcher,
                max_results: s.max_results,
                labels: s.labels,
                on_select: s.on_select.map(ChangeCallback::from_function),
            }),
            Self::SearchBarWith {
                suggestions: Some(s),
                ..
            }
            | Self::ComboBoxWith { suggestions: s, .. } => Some(SearchSuggestionsWith {
                items: s.items,
                matcher: s.matcher,
                max_results: s.max_results,
                labels: s.labels,
                on_select: s.on_select.clone(),
            }),
            _ => None,
        }
    }

    pub(crate) fn dropdown_menu_popup_id(&self, widget_path: &[usize]) -> Option<u64> {
        match self {
            Self::DropdownMenu { .. } => Some(resolve_dropdown_popup_id(
                self.resolved_id(widget_path)?,
                &[],
            )),
            _ => None,
        }
    }

    pub(crate) fn dropdown_menu_submenu_popup_id(
        &self,
        widget_path: &[usize],
        entry_path: &[usize],
    ) -> Option<u64> {
        match self {
            Self::DropdownMenu { .. } => Some(resolve_dropdown_popup_id(
                self.resolved_id(widget_path)?,
                entry_path,
            )),
            _ => None,
        }
    }

    pub(crate) fn dropdown_menu_item_focus_id(
        &self,
        widget_path: &[usize],
        entry_path: &[usize],
    ) -> Option<u64> {
        match self {
            Self::DropdownMenu { .. } => Some(resolve_dropdown_item_id(
                self.resolved_id(widget_path)?,
                entry_path,
            )),
            _ => None,
        }
    }

    pub(crate) fn dropdown_menu_item_paths(&self) -> Vec<Vec<usize>> {
        let Self::DropdownMenu { entries, .. } = self else {
            return Vec::new();
        };
        flatten_entry_paths(entries)
            .into_iter()
            .filter(|path| {
                !matches!(
                    entry_at_path(entries, path),
                    Some(DropdownMenuEntry::Separator)
                )
            })
            .collect()
    }

    pub(crate) fn dialog_action_focus_id(
        &self,
        path: &[usize],
        action: DialogAction,
    ) -> Option<u64> {
        let tag = match action {
            DialogAction::Confirm => WidgetIdTag::DialogConfirm,
            DialogAction::Cancel => WidgetIdTag::DialogCancel,
        };
        match self {
            Self::Dialog { .. } => Some(resolve_subwidget_id(self.resolved_id(path)?, tag, 0)),
            _ => None,
        }
    }
}
