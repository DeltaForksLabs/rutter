// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroU64;

use super::Widget;
use crate::engine::widget_state::WidgetState;

/// A non-zero, application-owned identity for one interactive virtual item.
///
/// ```rust
/// use rutter::VirtualItemKey;
///
/// assert_eq!(VirtualItemKey::new(42).unwrap().get(), 42);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VirtualItemKey(NonZeroU64);

impl VirtualItemKey {
    /// Validates a key used to retain one virtual item's descendant state.
    ///
    /// ```rust
    /// use rutter::VirtualItemKey;
    ///
    /// assert!(VirtualItemKey::new(7).is_ok());
    /// ```
    pub fn new(value: u64) -> Result<Self, VirtualItemKeyError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(VirtualItemKeyError::Zero { value })
    }

    /// Returns the application-owned numeric key.
    ///
    /// ```rust
    /// use rutter::VirtualItemKey;
    ///
    /// assert_eq!(VirtualItemKey::new(9).unwrap().get(), 9);
    /// ```
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

/// Explains why a virtual item key cannot be used for retained identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtualItemKeyError {
    Zero { value: u64 },
}

impl fmt::Display for VirtualItemKeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zero { value } => write!(
                formatter,
                "invalid virtual item key {value}, expected a non-zero application-owned u64"
            ),
        }
    }
}

impl std::error::Error for VirtualItemKeyError {}

/// Explains why a keyed virtual collection cannot retain item identity safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyedVirtualItemsError {
    DuplicateKey {
        key: VirtualItemKey,
        first_index: usize,
        duplicate_index: usize,
    },
}

impl fmt::Display for KeyedVirtualItemsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateKey {
                key,
                first_index,
                duplicate_index,
            } => write!(
                formatter,
                "duplicate virtual item key {} at index {duplicate_index}, expected unique keys; first seen at index {first_index}",
                key.get()
            ),
        }
    }
}

impl std::error::Error for KeyedVirtualItemsError {}

/// Validated keys and a lazy widget builder for an interactive virtual collection.
///
/// The builder can be evaluated for rendering, hit testing, focus, and
/// accessibility. It must therefore return the same widget structure for a
/// given item until the next application view update.
///
/// ```rust
/// use rutter::{KeyedVirtualItems, VirtualItemKey, Widget};
/// use taffy::prelude::Style;
///
/// let keys = [VirtualItemKey::new(1).unwrap()];
/// let build = |_| Some(Widget::Button { text: "Open", on_press: (), style: Style::default(), color: None, variant: Default::default() });
/// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
/// assert_eq!(items.len(), 1);
/// ```
pub struct KeyedVirtualItems<'a, Msg> {
    keys: &'a [VirtualItemKey],
    build: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
    grid_sections: Option<super::GridSections<'a>>,
    selection: Option<KeyedSelection<'a, Msg>>,
}

// Borrow captures independently of the controlled selection to retain Copy and
// allow a view to return a source borrowing separate fields of its model.
enum KeyedSelection<'a, Msg> {
    Function(super::VirtualSelection<'a, Msg>),
    Captured {
        selected: &'a [usize],
        on_change: &'a super::ChangeCallback<Vec<usize>, Msg>,
    },
}

impl<Msg> Copy for KeyedVirtualItems<'_, Msg> {}
impl<Msg> Clone for KeyedVirtualItems<'_, Msg> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Msg> Copy for KeyedSelection<'_, Msg> {}
impl<Msg> Clone for KeyedSelection<'_, Msg> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, Msg> KeyedVirtualItems<'a, Msg> {
    /// Validates unique item keys before enabling interactive virtualization.
    ///
    /// ```rust
    /// use rutter::{KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let keys = [VirtualItemKey::new(1).unwrap()];
    /// let build = |_| Some(Widget::Button { text: "Run", on_press: (), style: Style::default(), color: None, variant: Default::default() });
    /// assert!(KeyedVirtualItems::try_new(&keys, &build).is_ok());
    /// ```
    pub fn try_new(
        keys: &'a [VirtualItemKey],
        build: &'a dyn Fn(usize) -> Option<Widget<'a, Msg>>,
    ) -> Result<Self, KeyedVirtualItemsError> {
        validate_keyed_virtual_items(keys)?;
        Ok(Self {
            keys,
            build,
            grid_sections: None,
            selection: None,
        })
    }

    /// Opts keyed grids into an explicit selection policy. Lists and carousels
    /// ignore this metadata. Multiple selection is controlled: store the sorted,
    /// unique source indices returned by the callback and supply them next view.
    /// Item keys retain descendant identity; applications remap selected indices
    /// when reordering the source. Headers are never selectable.
    ///
    /// Click replaces, Ctrl/Command-click toggles, Shift-click/keys extend a
    /// source-order range, and dragging selects a visual rectangle across sections.
    /// The policy replaces the grid's `on_select` callback; it is not called twice.
    /// Top-level `Widget::Disabled` items cannot be selected by gestures. Their
    /// configured selected state is preserved on reconciliation; the next
    /// selection gesture emits a set excluding disabled items. Active-only
    /// movement does not rewrite that controlled selection. Eligibility is
    /// queried lazily for candidates, ranges and rectangles; Select All may
    /// inspect the complete source.
    ///
    /// ```
    /// use rutter::{KeyedVirtualItems, VirtualItemKey, VirtualSelection, Widget};
    /// let keys = [VirtualItemKey::new(1).unwrap()];
    /// let build = |_| None::<Widget<'_, ()>>;
    /// let policy = VirtualSelection::multiple(&[0], |_| ());
    /// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap()
    ///     .with_selection(policy);
    /// ```
    pub fn with_selection(mut self, selection: super::VirtualSelection<'a, Msg>) -> Self {
        self.selection = Some(KeyedSelection::Function(selection));
        self
    }

    /// Enables controlled multiple selection by borrowing selected indices and
    /// a stored callback independently. Retained runtime callbacks clone the
    /// callback handle and keep its owned captures alive; the keyed source remains
    /// Copy. It supports multiple selection only; captured single selection uses
    /// the grid's existing `interactive_virtual_grid_content_with` callback.
    ///
    /// The returned widget can borrow an application's owned model directly,
    /// without borrowing a temporary policy constructed inside `view`:
    ///
    /// ```
    /// use rutter::{ChangeCallback, KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    /// #[derive(Debug, PartialEq)]
    /// enum Msg { Selection(String, Vec<usize>) }
    /// struct Model {
    ///     keys: Vec<VirtualItemKey>,
    ///     selected: Vec<usize>,
    ///     on_change: ChangeCallback<Vec<usize>, Msg>,
    /// }
    /// fn item<'a>(index: usize) -> Option<Widget<'a, Msg>> {
    ///     Some(Widget::Text { content: format!("File {index}"), size: 14.0,
    ///         color: None, style: Style::default() })
    /// }
    /// fn view(model: &mut Model) -> Widget<'_, Msg> {
    ///     let items = KeyedVirtualItems::try_new(&model.keys, &item).unwrap()
    ///         .with_selection_with(&model.selected, &model.on_change);
    ///     Widget::interactive_virtual_grid_content(3, 40.0, items,
    ///         |index| Msg::Selection("single".into(), vec![index]), Style::default())
    /// }
    /// let context = String::from("owned explorer context");
    /// let mut model = Model {
    ///     keys: vec![VirtualItemKey::new(1).unwrap()], selected: vec![0],
    ///     on_change: ChangeCallback::new(move |indices| Msg::Selection(context.clone(), indices)),
    /// };
    /// let widget = view(&mut model);
    /// drop(widget);
    /// assert_eq!(model.on_change.call(vec![0]),
    ///     Msg::Selection("owned explorer context".into(), vec![0]));
    /// ```
    pub fn with_selection_with(
        mut self,
        selected: &'a [usize],
        on_change: &'a super::ChangeCallback<Vec<usize>, Msg>,
    ) -> Self {
        self.selection = Some(KeyedSelection::Captured {
            selected,
            on_change,
        });
        self
    }

    pub(crate) fn selection(&self) -> Option<super::VirtualSelectionWith<'a, Msg>> {
        self.selection.map(|selection| match selection {
            KeyedSelection::Function(policy) => match policy {
                super::VirtualSelection::Single(callback) => super::VirtualSelectionWith::Single(
                    super::ChangeCallback::from_function(callback),
                ),
                super::VirtualSelection::Multiple {
                    selected,
                    on_change,
                } => super::VirtualSelectionWith::Multiple {
                    selected,
                    on_change: super::ChangeCallback::from_function(on_change),
                },
            },
            KeyedSelection::Captured {
                selected,
                on_change,
            } => super::VirtualSelectionWith::Multiple {
                selected,
                on_change: on_change.clone(),
            },
        })
    }

    /// Attaches validated section headers to keyed interactive grids only.
    /// Lists and carousels ignore this metadata. Item identities do not include section keys.
    /// With nonempty sections, the grid's `item_height` is clamped to a minimum
    /// 20 logical pixels of row pitch: a 12px usable body plus the 8px grid gutter.
    /// Painting, scrolling and hit testing use that clamped pitch. Empty section
    /// metadata preserves the flat grid's original row pitch.
    ///
    /// ```rust
    /// use rutter::{GridSection, GridSections, KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::{Size, Style};
    ///
    /// let keys: Vec<_> = (1..=8).map(|n| VirtualItemKey::new(n).unwrap()).collect();
    /// let sections = [
    ///     GridSection { key: keys[0], first_index: 0, label: "Folders" },
    ///     GridSection { key: keys[1], first_index: 3, label: "Files" },
    /// ];
    /// let build = |index| Some(Widget::Text {
    ///     content: format!("Entry {index}"), size: 14.0, color: None, style: Style::default(),
    /// });
    /// let metadata = GridSections::try_new(&sections, keys.len(), Default::default()).unwrap();
    /// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap()
    ///     .with_grid_sections(metadata).unwrap();
    /// let grid = Widget::interactive_virtual_grid_content(3, 72.0, items, |index| index,
    ///     Style { size: Size::from_lengths(320.0, 180.0), ..Style::default() }).with_id(70);
    /// ```
    pub fn with_grid_sections(
        mut self,
        sections: super::GridSections<'a>,
    ) -> Result<Self, super::GridSectionsError> {
        if sections.item_count() != self.len() {
            return Err(super::GridSectionsError::ItemCountMismatch {
                expected: sections.item_count(),
                actual: self.len(),
            });
        }
        self.grid_sections = Some(sections);
        Ok(self)
    }
    pub(crate) fn grid_sections(&self) -> Option<super::GridSections<'a>> {
        self.grid_sections
    }
    pub(crate) fn grid_geometry(
        &self,
        columns: usize,
        item_height: f32,
    ) -> crate::engine::grid_geometry::GridGeometry {
        crate::engine::grid_geometry::GridGeometry::new(
            self.len(),
            columns,
            item_height,
            self.grid_sections,
        )
    }

    /// Returns the number of keyed items without materializing child widgets.
    ///
    /// ```rust
    /// use rutter::{KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let keys = [VirtualItemKey::new(1).unwrap()];
    /// let build = |_| Some(Widget::Button { text: "Run", on_press: (), style: Style::default(), color: None, variant: Default::default() });
    /// let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
    /// assert_eq!(items.len(), 1);
    /// ```
    pub const fn len(&self) -> usize {
        self.keys.len()
    }

    /// Reports whether the collection has no keyed items.
    ///
    /// ```rust
    /// use rutter::{KeyedVirtualItems, VirtualItemKey, Widget};
    /// use taffy::prelude::Style;
    ///
    /// let keys: [VirtualItemKey; 0] = [];
    /// let build = |_| Some(Widget::Button { text: "Run", on_press: (), style: Style::default(), color: None, variant: Default::default() });
    /// assert!(KeyedVirtualItems::try_new(&keys, &build).unwrap().is_empty());
    /// ```
    pub const fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub(crate) fn key_at(&self, index: usize) -> Option<VirtualItemKey> {
        self.keys.get(index).copied()
    }

    pub(crate) fn build_item(&self, index: usize) -> Option<Widget<'a, Msg>> {
        self.key_at(index)?;
        (self.build)(index)
    }
}

fn validate_keyed_virtual_items(keys: &[VirtualItemKey]) -> Result<(), KeyedVirtualItemsError> {
    let mut first_indices = HashMap::with_capacity(keys.len());
    for (index, key) in keys.iter().copied().enumerate() {
        if let Some(first_index) = first_indices.insert(key, index) {
            return Err(KeyedVirtualItemsError::DuplicateKey {
                key,
                first_index,
                duplicate_index: index,
            });
        }
    }
    Ok(())
}

/// Checks one keyed item on demand, without materializing the rest of a
/// virtual collection during keyboard or accessibility activation.
/// Nested collections require the state-aware `Widget::interactive_item_disabled`.
pub(crate) fn interactive_item_disabled<Msg>(
    widget: &Widget<'_, Msg>,
    collection_id: u64,
    index: usize,
) -> bool {
    widget.interactive_item_disabled(collection_id, index, &HashMap::new())
}

impl<Msg> Widget<'_, Msg> {
    pub(crate) fn is_virtual_item_activatable(&self, index: usize) -> bool {
        match self {
            Widget::VirtualListWith {
                items, item_count, ..
            }
            | Widget::VirtualGridWith {
                items, item_count, ..
            } => index < *item_count && items(index).is_some(),
            Widget::VirtualListContentWith {
                items, item_count, ..
            }
            | Widget::VirtualGridContentWith {
                items, item_count, ..
            } => index < *item_count && items(index).is_some_and(|item| !item.is_disabled()),
            _ => false,
        }
    }

    /// Resolves nested keyed collections through their live runtime windows.
    /// Only the target collection may build an arbitrary requested source index.
    pub(crate) fn interactive_item_disabled(
        &self,
        collection_id: u64,
        index: usize,
        states: &HashMap<u64, WidgetState>,
    ) -> bool {
        InteractiveItemEligibility {
            collection_id,
            index,
            states,
            activation: false,
        }
        .visit(self, &mut Vec::new())
        .unwrap_or(false)
    }

    pub(crate) fn virtual_item_can_activate(
        &self,
        collection_id: u64,
        index: usize,
        states: &HashMap<u64, WidgetState>,
    ) -> bool {
        InteractiveItemEligibility {
            collection_id,
            index,
            states,
            activation: true,
        }
        .visit(self, &mut Vec::new())
            == Some(false)
    }
}

struct InteractiveItemEligibility<'a> {
    collection_id: u64,
    index: usize,
    states: &'a HashMap<u64, WidgetState>,
    activation: bool,
}

impl InteractiveItemEligibility<'_> {
    fn visit<Msg>(&self, widget: &Widget<'_, Msg>, path: &mut Vec<usize>) -> Option<bool> {
        let widget = widget.without_direction_provider();
        match widget {
            Widget::Disabled { child } => self.visit(child, path).map(|_| true),
            _ if self.activation && widget.resolved_id(path) == Some(self.collection_id) => {
                Some(!widget.is_virtual_item_activatable(self.index))
            }
            Widget::InteractiveVirtualListContent { items, .. }
            | Widget::InteractiveVirtualListContentWith { items, .. }
            | Widget::InteractiveVirtualGridContentWith { items, .. }
            | Widget::InteractiveCarouselViewWith { items, .. }
            | Widget::InteractiveVirtualGridContent { items, .. }
            | Widget::InteractiveCarouselView { items, .. }
                if widget.resolved_id(path) == Some(self.collection_id) =>
            {
                Some(
                    items
                        .build_item(self.index)
                        .is_some_and(|item| item.is_disabled()),
                )
            }
            Widget::InteractiveVirtualListContent {
                items, item_height, ..
            }
            | Widget::InteractiveVirtualListContentWith {
                items, item_height, ..
            } => {
                let state = self.states.get(&widget.resolved_id(path)?)?.as_vlist()?;
                let (first, last) = state.visible_range(*item_height, items.len());
                self.visit_items(items, first..last, path)
            }
            Widget::InteractiveVirtualGridContent {
                items,
                columns,
                item_height,
                ..
            }
            | Widget::InteractiveVirtualGridContentWith {
                items,
                columns,
                item_height,
                ..
            } => {
                let state = self.states.get(&widget.resolved_id(path)?)?.as_vgrid()?;
                let indices = items
                    .grid_geometry(*columns, *item_height)
                    .visible_items(state.scroll_y, state.viewport_h);
                self.visit_items(items, indices, path)
            }
            Widget::InteractiveCarouselView { items, config, .. }
            | Widget::InteractiveCarouselViewWith { items, config, .. } => {
                let state = self.states.get(&widget.resolved_id(path)?)?.as_carousel()?;
                // Mirroring changes positions, not the set of visible source indices.
                let frames = crate::widgets::carousel::geometry::carousel_item_frames(
                    config,
                    state.position,
                    state.viewport_width,
                    items.len(),
                    crate::LayoutDirection::Ltr,
                );
                self.visit_items(items, frames.into_iter().map(|frame| frame.index), path)
            }
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                for (slot, child) in children.iter().enumerate() {
                    path.push(slot);
                    let result = self.visit(child, path);
                    path.pop();
                    if result.is_some() {
                        return result;
                    }
                }
                None
            }
            Widget::Container { child, .. }
            | Widget::ScrollView { child, .. }
            | Widget::TableOfContents { child, .. }
            | Widget::Tooltip { child, .. }
            | Widget::TooltipWithKbd { child, .. }
            | Widget::PointerRegion { child, .. }
            | Widget::PointerRegionWith { child, .. }
            | Widget::ButtonContent { child, .. }
            | Widget::Accordion { child, .. }
            | Widget::Modal { child, .. }
            | Widget::Drawer { child, .. }
            | Widget::Dialog { child, .. }
            | Widget::ContextMenu { child, .. }
            | Widget::ContextMenuWith { child, .. } => {
                path.push(0);
                let result = self.visit(child, path);
                path.pop();
                result
            }
            Widget::Popover {
                anchor, content, ..
            } => {
                path.push(0);
                let result = self.visit(anchor, path);
                path.pop();
                if result.is_some() {
                    return result;
                }
                path.push(1);
                let result = self.visit(content, path);
                path.pop();
                result
            }
            _ => None,
        }
    }

    fn visit_items<Msg>(
        &self,
        items: &KeyedVirtualItems<'_, Msg>,
        indices: impl IntoIterator<Item = usize>,
        path: &mut Vec<usize>,
    ) -> Option<bool> {
        for index in indices {
            let Some(key) = items.key_at(index) else {
                continue;
            };
            let Some(item) = items.build_item(index) else {
                continue;
            };
            super::push_interactive_virtual_item_path(path, key);
            let result = self.visit(&item, path);
            super::pop_interactive_virtual_item_path(path);
            if result.is_some() {
                return result;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taffy::prelude::Style;

    #[test]
    fn keyed_virtual_item_availability_is_queried_lazily_by_collection_id() {
        let keys = [
            VirtualItemKey::new(1).unwrap(),
            VirtualItemKey::new(2).unwrap(),
        ];
        let build = |index| {
            Some(
                Widget::Button {
                    text: "Run",
                    on_press: (),
                    style: Style::default(),
                    color: None,
                    variant: Default::default(),
                }
                .enabled(index != 0),
            )
        };
        let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
        let list = Widget::Column {
            style: Style::default(),
            children: vec![
                Widget::interactive_virtual_list_content(40.0, items, |_| (), Style::default())
                    .with_id(80),
            ],
        };
        assert!(interactive_item_disabled(&list, 80, 0));
        assert!(!interactive_item_disabled(&list, 80, 1));
        assert!(!interactive_item_disabled(&list, 81, 0));
    }

    #[test]
    fn zero_key_is_rejected_with_the_offending_value() {
        assert_eq!(
            VirtualItemKey::new(0),
            Err(VirtualItemKeyError::Zero { value: 0 })
        );
    }

    #[test]
    fn keyed_selection_borrows_stored_callbacks_without_requiring_copy_messages() {
        let keys = [VirtualItemKey::new(1).unwrap()];
        let build = |_| None::<Widget<'_, String>>;
        let context = String::from("files");
        let selected = [0];
        let callback =
            super::super::ChangeCallback::new(move |indices| format!("{context}:{indices:?}"));
        let items = KeyedVirtualItems::try_new(&keys, &build)
            .unwrap()
            .with_selection_with(&selected, &callback);
        let copy = items;
        let super::super::VirtualSelectionWith::Multiple {
            selected,
            on_change,
        } = items.selection().unwrap()
        else {
            panic!("expected captured multiselection");
        };
        assert_eq!(selected, [0]);
        assert_eq!(on_change.call(vec![0]), "files:[0]");
        assert_eq!(copy.len(), items.len());
        let single = copy.with_selection(super::super::VirtualSelection::single(|index| {
            index.to_string()
        }));
        assert!(matches!(
            single.selection(),
            Some(super::super::VirtualSelectionWith::Single(_))
        ));
    }

    #[test]
    fn duplicate_key_reports_both_item_indices() {
        let key = VirtualItemKey::new(8).unwrap();
        let keys = [key, key];
        let build = |_| {
            Some(Widget::Button {
                text: "Open",
                on_press: (),
                style: Style::default(),
                color: None,
                variant: Default::default(),
            })
        };
        let result = KeyedVirtualItems::try_new(&keys, &build);

        assert!(matches!(
            result,
            Err(KeyedVirtualItemsError::DuplicateKey {
                key: duplicate_key,
                first_index: 0,
                duplicate_index: 1,
            }) if duplicate_key == key
        ));
    }
}
