// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::collections::{HashMap, hash_map::Entry};
use std::num::NonZeroU64;

use super::{
    AUTO_ID, DialogAction, Widget, WidgetIdTag, resolve_table_cell_id, resolve_table_empty_id,
    resolve_table_empty_row_id, resolve_table_header_id, resolve_table_header_row_id,
    resolve_table_of_contents_navigation_id, resolve_table_of_contents_viewport_id,
    resolve_table_row_id,
};
use crate::widget::custom::custom_accessibility_is_valid;
use crate::widgets::dropdown_menu::{DropdownMenuEntryKind, entry_at_path};
use crate::widgets::table_of_contents::collect_entries;
pub use error::WidgetIdError;
use structure::{WidgetStructureKind, widget_structure_kind};

mod error;
mod search;
mod structure;

pub(crate) const AUTOMATIC_ID_NAMESPACE_BIT: u64 = 1 << 63;
const ACCESSIBILITY_PATH_HASH_OFFSET: u64 = 0x6a09e667f3bcc909;
const ACCESSIBILITY_PATH_HASH_PRIME: u64 = 0x100000001b3;
const ACCESSIBILITY_PATH_TAG: u64 = 31;

/// A validated, non-zero ID in the namespace reserved for manually keyed widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(NonZeroU64);

impl WidgetId {
    /// Validates a stable manual widget ID before it is assigned to a widget.
    ///
    /// ```
    /// use rutter::WidgetId;
    /// let id = WidgetId::manual(42).unwrap();
    /// assert_eq!(id.get(), 42);
    /// ```
    pub fn manual(raw: u64) -> Result<Self, WidgetIdError> {
        match NonZeroU64::new(raw) {
            Some(value) if raw & AUTOMATIC_ID_NAMESPACE_BIT == 0 => Ok(Self(value)),
            _ => Err(WidgetIdError::ReservedValue { value: raw }),
        }
    }

    /// Returns the validated raw value for a legacy `id: u64` field.
    ///
    /// ```
    /// use rutter::WidgetId;
    /// assert_eq!(WidgetId::manual(7).unwrap().get(), 7);
    /// ```
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

type WidgetIdResult<T = ()> = Result<T, WidgetIdError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WidgetIdOrigin {
    Manual,
    Automatic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WidgetIdOwner {
    value: u64,
    family: WidgetIdTag,
    widget_type: &'static str,
    path: Vec<usize>,
    origin: WidgetIdOrigin,
}

/// Immutable ownership snapshot used to compare widget-tree reconstructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetIdSnapshot {
    owners: HashMap<u64, WidgetIdOwner>,
    structure: Vec<(usize, WidgetStructureKind)>,
}

impl WidgetIdSnapshot {
    /// Validates all resolved IDs in a widget tree and captures their owners.
    /// Hidden declared branches reserve their IDs. Widgets materialized by virtual
    /// item callbacks are excluded because rendering isolates them from runtime state.
    ///
    /// ```
    /// use rutter::{Widget, WidgetIdSnapshot};
    /// use taffy::prelude::Style;
    /// let tree: Widget<'_, ()> = Widget::spinner(Style::default());
    /// WidgetIdSnapshot::capture(&tree).unwrap();
    /// ```
    pub fn capture<Msg>(root: &Widget<'_, Msg>) -> WidgetIdResult<Self> {
        let mut visitor = WidgetIdVisitor::new();
        visitor.visit(root)?;
        Ok(visitor.snapshot)
    }

    /// Rejects incompatible reuse while allowing a manual key to move paths.
    ///
    /// ```
    /// use rutter::{Widget, WidgetIdSnapshot};
    /// use taffy::prelude::Style;
    /// let first: Widget<'_, ()> = Widget::spinner(Style::default()).with_id(7);
    /// let next: Widget<'_, ()> = Widget::spinner(Style::default()).with_id(7);
    /// WidgetIdSnapshot::capture(&first).unwrap()
    ///     .validate_transition_to(&WidgetIdSnapshot::capture(&next).unwrap()).unwrap();
    /// ```
    pub fn validate_transition_to(&self, next: &Self) -> WidgetIdResult {
        for (value, next_owner) in &next.owners {
            if let Some(previous_owner) = self.owners.get(value) {
                validate_owner_transition(*value, previous_owner, next_owner)?;
            }
        }
        Ok(())
    }

    /// Requires a rebuilt tree to contain exactly the previously validated owners.
    ///
    /// ```
    /// use rutter::{Widget, WidgetIdSnapshot};
    /// use taffy::prelude::Style;
    /// let tree: Widget<'_, ()> = Widget::spinner(Style::default());
    /// let first = WidgetIdSnapshot::capture(&tree).unwrap();
    /// let rebuilt = WidgetIdSnapshot::capture(&tree).unwrap();
    /// first.validate_reconstruction(&rebuilt).unwrap();
    /// ```
    pub fn validate_reconstruction(&self, rebuilt: &Self) -> WidgetIdResult {
        let changed_value = self
            .owners
            .keys()
            .chain(rebuilt.owners.keys())
            .find(|value| self.owners.get(*value) != rebuilt.owners.get(*value));
        if let Some(value) = changed_value.copied() {
            return Err(inconsistent_tree_error(value, self, rebuilt));
        }
        validate_structure(&self.structure, &rebuilt.structure)
    }

    pub(crate) fn validate_owner_type(
        &self,
        value: u64,
        expected_type: &'static str,
    ) -> WidgetIdResult {
        let actual_type = self.owners.get(&value).map(|owner| owner.widget_type);
        if actual_type == Some(expected_type) {
            return Ok(());
        }
        Err(WidgetIdError::UnexpectedOwner {
            value,
            actual_type,
            expected_type,
        })
    }

    fn insert_owner(&mut self, owner: WidgetIdOwner) -> WidgetIdResult {
        match self.owners.entry(owner.value) {
            Entry::Occupied(entry) => Err(duplicate_owner_error(entry.get(), &owner)),
            Entry::Vacant(entry) => {
                entry.insert(owner);
                Ok(())
            }
        }
    }
}

struct WidgetIdVisitor {
    snapshot: WidgetIdSnapshot,
    path: Vec<usize>,
}

impl WidgetIdVisitor {
    fn new() -> Self {
        Self {
            snapshot: WidgetIdSnapshot {
                owners: HashMap::new(),
                structure: Vec::new(),
            },
            path: Vec::new(),
        }
    }

    fn visit<Msg>(&mut self, widget: &Widget<'_, Msg>) -> WidgetIdResult {
        let widget = widget.without_direction_provider();
        if let Widget::Disabled { child } = widget {
            return self.visit(child);
        }
        self.snapshot
            .structure
            .push((self.path.len(), widget_structure_kind(widget)));
        self.validate_custom_accessibility(widget)?;
        let origin = self.register_primary(widget)?;
        self.register_subwidgets(widget, origin)?;
        self.visit_children(widget)
    }

    fn visit_children<Msg>(&mut self, widget: &Widget<'_, Msg>) -> WidgetIdResult {
        match widget {
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                self.visit_indexed(children)
            }
            Widget::Container { child, .. }
            | Widget::PointerRegion { child, .. }
            | Widget::PointerRegionWith { child, .. }
            | Widget::ButtonContent { child, .. }
            | Widget::ScrollView { child, .. }
            | Widget::TableOfContents { child, .. }
            | Widget::Tooltip { child, .. }
            | Widget::TooltipWithKbd { child, .. }
            | Widget::Accordion { child, .. }
            | Widget::Modal { child, .. }
            | Widget::Drawer { child, .. }
            | Widget::Dialog { child, .. }
            | Widget::ContextMenu { child, .. }
            | Widget::ContextMenuWith { child, .. } => self.visit_single(child, 0),
            Widget::Popover {
                anchor, content, ..
            } => self.visit_popover(anchor, content),
            _ => Ok(()),
        }
    }

    fn validate_custom_accessibility<Msg>(&self, widget: &Widget<'_, Msg>) -> WidgetIdResult {
        let Widget::Custom { id, widget, .. } = widget else {
            return Ok(());
        };
        if custom_accessibility_is_valid(widget.as_ref()) {
            return Ok(());
        }
        Err(WidgetIdError::InvalidCustomAccessibility { value: id.get() })
    }

    fn visit_indexed<Msg>(&mut self, children: &[Widget<'_, Msg>]) -> WidgetIdResult {
        for (index, child) in children.iter().enumerate() {
            self.visit_single(child, index)?;
        }
        Ok(())
    }

    fn visit_popover<Msg>(
        &mut self,
        anchor: &Widget<'_, Msg>,
        content: &Widget<'_, Msg>,
    ) -> WidgetIdResult {
        self.visit_single(anchor, 0)?;
        self.visit_single(content, 1)
    }

    fn visit_single<Msg>(&mut self, child: &Widget<'_, Msg>, index: usize) -> WidgetIdResult {
        self.path.push(index);
        let result = self.visit(child);
        self.path.pop();
        result
    }

    fn register_primary<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
    ) -> WidgetIdResult<Option<WidgetIdOrigin>> {
        let Some((raw_id, family, widget_type)) = widget.id_owner_metadata() else {
            self.register_accessibility_leaf(widget)?;
            return Ok(None);
        };
        let origin = validate_owner_origin(raw_id)?;
        let value = widget
            .resolved_id(&self.path)
            .or_else(|| widget.keyboard_focus_id(&self.path));
        let Some(value) = value else { return Ok(None) };
        self.snapshot.insert_owner(WidgetIdOwner {
            value,
            family,
            widget_type,
            path: self.path.clone(),
            origin,
        })?;
        Ok(Some(origin))
    }

    fn register_accessibility_leaf<Msg>(&mut self, widget: &Widget<'_, Msg>) -> WidgetIdResult {
        let widget_type = match widget {
            Widget::Text { .. } | Widget::RichText { .. } | Widget::Heading { .. } => {
                "AccessibilityText"
            }
            Widget::Kbd { .. } => "AccessibilityKbd",
            Widget::Image { .. } => "AccessibilityImage",
            _ => return Ok(()),
        };
        self.snapshot.insert_owner(WidgetIdOwner {
            value: resolve_accessibility_path_id(&self.path),
            family: WidgetIdTag::AccessibilityLeaf,
            widget_type,
            path: self.path.clone(),
            origin: WidgetIdOrigin::Automatic,
        })
    }

    fn register_subwidgets<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        origin: Option<WidgetIdOrigin>,
    ) -> WidgetIdResult {
        let Some(origin) = origin else { return Ok(()) };
        match widget {
            Widget::Toast { .. } | Widget::ToastWith { .. } => {
                let owner = widget.resolved_id(&self.path).unwrap();
                for (control, name) in [
                    (WidgetIdTag::ToastAction, "ToastAction"),
                    (WidgetIdTag::ToastClose, "ToastClose"),
                ] {
                    if control == WidgetIdTag::ToastAction && matches!(widget, Widget::Toast { .. })
                    {
                        continue;
                    }
                    let id = super::resolve_subwidget_path_id(owner, control, &[]);
                    self.insert_subwidget(id, control, name, &[], origin)?;
                }
                Ok(())
            }
            Widget::TabBar { .. } | Widget::TabBarWith { .. } | Widget::TabBarConfigured { .. } => {
                self.register_tabs(widget, widget.tab_bar_view().unwrap().items.len(), origin)
            }
            Widget::Dialog { .. } => {
                self.register_dialog(widget, DialogAction::Confirm, origin)?;
                self.register_dialog(widget, DialogAction::Cancel, origin)
            }
            Widget::Modal { .. } => self.insert_subwidget(
                crate::layout::overlay_card::modal_scroll_id(
                    widget.resolved_id(&self.path).unwrap(),
                ),
                WidgetIdTag::ModalViewport,
                "ModalViewport",
                &[],
                origin,
            ),
            Widget::DropdownMenu { .. } => self.register_dropdown_menu(widget, origin),
            Widget::Avatar {
                entries: Some(entries),
                ..
            } => self.register_breadcrumb_menu(
                widget.resolved_id(&self.path).unwrap(),
                entries,
                origin,
            ),
            Widget::AvatarGroup { group, .. } => {
                let owner = widget.resolved_id(&self.path).unwrap();
                for member in group.members() {
                    let key = member.key();
                    self.insert_subwidget(
                        crate::widgets::avatar::member_id(owner, key),
                        WidgetIdTag::AvatarMember,
                        "AvatarMember",
                        &[
                            (key & 0xffff) as usize,
                            ((key >> 16) & 0xffff) as usize,
                            ((key >> 32) & 0xffff) as usize,
                            ((key >> 48) & 0xffff) as usize,
                        ],
                        origin,
                    )?;
                }
                self.insert_subwidget(
                    crate::widgets::avatar::counter_id(owner),
                    WidgetIdTag::AvatarCounter,
                    "AvatarCounter",
                    &[],
                    origin,
                )
            }
            Widget::Menubar { model, .. } => {
                let owner = widget.resolved_id(&self.path).unwrap();
                for forward in [false, true] {
                    self.insert_subwidget(
                        crate::widgets::menubar::scroll_id(owner, forward),
                        WidgetIdTag::MenubarScroll,
                        "MenubarScroll",
                        &[usize::from(forward)],
                        origin,
                    )?;
                }
                for menu in model.menus() {
                    let key = menu.key();
                    let id = crate::widgets::menubar::menu_id(owner, key);
                    self.insert_subwidget(
                        id,
                        WidgetIdTag::MenubarMenu,
                        "MenubarMenu",
                        &[
                            (key & 0xffff) as usize,
                            ((key >> 16) & 0xffff) as usize,
                            ((key >> 32) & 0xffff) as usize,
                            ((key >> 48) & 0xffff) as usize,
                        ],
                        origin,
                    )?;
                    self.register_breadcrumb_menu(id, menu.entries(), origin)?;
                }
                Ok(())
            }
            Widget::Breadcrumb { model, .. } => {
                let owner = widget.resolved_id(&self.path).unwrap();
                for item in model.items() {
                    // Keep the ancestor widget path, but identify the level by
                    // key: inserting siblings must not look like owner relocation.
                    let key = item.key();
                    let id = crate::widgets::breadcrumb::item_id(owner, item.key());
                    self.insert_subwidget(
                        id,
                        WidgetIdTag::BreadcrumbItem,
                        "BreadcrumbItem",
                        &[
                            (key & 0xffff) as usize,
                            ((key >> 16) & 0xffff) as usize,
                            ((key >> 32) & 0xffff) as usize,
                            ((key >> 48) & 0xffff) as usize,
                        ],
                        origin,
                    )?;
                    if let Some(entries) = item.entries() {
                        self.register_breadcrumb_menu(id, entries, origin)?;
                    }
                }
                let id = crate::widgets::breadcrumb::overflow_id(owner);
                self.insert_subwidget(
                    id,
                    WidgetIdTag::BreadcrumbOverflow,
                    "BreadcrumbOverflow",
                    &[],
                    origin,
                )?;
                self.register_breadcrumb_menu(
                    id,
                    model.ancestors().get(1..).unwrap_or_default(),
                    origin,
                )
            }
            Widget::SearchBar {
                suggestions: Some(_),
                ..
            }
            | Widget::SearchBarWith {
                suggestions: Some(_),
                ..
            }
            | Widget::ComboBox { .. }
            | Widget::ComboBoxWith { .. } => self.register_search_suggestions(
                widget,
                widget.search_suggestions().unwrap().items.len(),
                origin,
            ),
            Widget::TableOfContents { child, .. } => self.register_table_of_contents_entries(
                widget,
                collect_entries(child).len(),
                origin,
            ),
            Widget::Table { model, .. } => self.register_table(model, widget, origin),
            Widget::FileTree { model, .. } => {
                let owner = widget.resolved_id(&self.path).unwrap();
                for (index, item) in model.items().iter().enumerate() {
                    self.insert_subwidget(
                        super::resolve_file_tree_row_id(owner, item.key()),
                        WidgetIdTag::FileTreeRow,
                        "FileTreeRow",
                        &[index],
                        origin,
                    )?;
                }
                Ok(())
            }
            Widget::InteractiveVirtualGridContent { items, .. }
            | Widget::InteractiveVirtualGridContentWith { items, .. } => {
                let collection = widget.resolved_id(&self.path).unwrap();
                if let Some(sections) = items.grid_sections() {
                    for section in sections.sections() {
                        let key = section.key.get();
                        self.insert_subwidget(
                            super::grid_section_id(collection, section.key),
                            WidgetIdTag::GridSection,
                            "GridSection",
                            &[
                                (key & 0xffff) as usize,
                                ((key >> 16) & 0xffff) as usize,
                                ((key >> 32) & 0xffff) as usize,
                                ((key >> 48) & 0xffff) as usize,
                            ],
                            origin,
                        )?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn register_tabs<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        count: usize,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let viewport =
            crate::widgets::tab_bar::viewport_id(widget.resolved_id(&self.path).unwrap());
        self.insert_subwidget(
            viewport,
            WidgetIdTag::TabViewport,
            "TabViewport",
            &[],
            origin,
        )?;
        for index in 0..count {
            if let Some(value) = widget.tab_focus_id(&self.path, index) {
                self.insert_subwidget(value, WidgetIdTag::Tab, "Tab", &[index], origin)?;
            }
        }
        Ok(())
    }

    fn register_breadcrumb_menu<Msg>(
        &mut self,
        trigger: u64,
        entries: &[crate::DropdownMenuEntry<'_, Msg>],
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        use crate::widgets::{breadcrumb, dropdown_menu::flatten_entry_paths};
        self.register_menu_radio_groups(trigger, entries, origin)?;
        self.insert_subwidget(
            breadcrumb::menu_popup_id(trigger, &[]),
            WidgetIdTag::DropdownMenuPopup,
            "BreadcrumbMenuPopup",
            &[],
            origin,
        )?;
        for path in flatten_entry_paths(entries) {
            let entry = entry_at_path(entries, &path).unwrap();
            if !entry.is_focusable() {
                continue;
            }
            self.insert_subwidget(
                breadcrumb::menu_item_id(trigger, &path),
                WidgetIdTag::DropdownMenuItem,
                "BreadcrumbMenuItem",
                &path,
                origin,
            )?;
            if entry.kind() == DropdownMenuEntryKind::Submenu {
                self.insert_subwidget(
                    breadcrumb::menu_popup_id(trigger, &path),
                    WidgetIdTag::DropdownMenuPopup,
                    "BreadcrumbMenuPopup",
                    &path,
                    origin,
                )?;
            }
        }
        Ok(())
    }

    fn register_menu_radio_groups<Msg>(
        &mut self,
        trigger: u64,
        entries: &[crate::DropdownMenuEntry<'_, Msg>],
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let mut groups = std::collections::HashSet::new();
        for path in crate::widgets::dropdown_menu::flatten_entry_paths(entries) {
            let Some((key, _)) =
                entry_at_path(entries, &path).and_then(|entry| entry.radio_group())
            else {
                continue;
            };
            let level = &path[..path.len() - 1];
            let id = crate::widgets::menubar::radio_group_id(trigger, level, key);
            if groups.insert(id) {
                let mut identity = level.to_vec();
                identity.extend([
                    (key & 0xffff) as usize,
                    ((key >> 16) & 0xffff) as usize,
                    ((key >> 32) & 0xffff) as usize,
                    ((key >> 48) & 0xffff) as usize,
                ]);
                self.insert_subwidget(
                    id,
                    WidgetIdTag::MenubarRadioGroup,
                    "MenuRadioGroup",
                    &identity,
                    origin,
                )?;
            }
        }
        Ok(())
    }

    fn register_table_of_contents_entries<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        count: usize,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let table_id = widget.resolved_id(&self.path).unwrap();
        self.insert_subwidget(
            resolve_table_of_contents_navigation_id(table_id),
            WidgetIdTag::TableOfContentsNavigation,
            "TableOfContentsNavigation",
            &[0],
            origin,
        )?;
        self.insert_subwidget(
            resolve_table_of_contents_viewport_id(table_id),
            WidgetIdTag::TableOfContentsViewport,
            "TableOfContentsViewport",
            &[0],
            origin,
        )?;
        if let Some(value) = widget.table_of_contents_accordion_focus_id(&self.path) {
            self.insert_subwidget(
                value,
                WidgetIdTag::TableOfContentsAccordion,
                "TableOfContentsAccordion",
                &[0],
                origin,
            )?;
        }
        for index in 0..count {
            let Some(value) = widget.table_of_contents_entry_focus_id(&self.path, index) else {
                continue;
            };
            self.insert_subwidget(
                value,
                WidgetIdTag::TableOfContentsEntry,
                "TableOfContentsEntry",
                &[index],
                origin,
            )?;
        }
        Ok(())
    }

    fn register_table<Msg>(
        &mut self,
        model: &crate::widgets::table::TableModel<'_>,
        widget: &Widget<'_, Msg>,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let table_id = widget.resolved_id(&self.path).unwrap();
        self.register_table_headers(model, table_id, origin)?;
        if model.rows().is_empty() {
            self.insert_subwidget(
                resolve_table_empty_row_id(table_id),
                WidgetIdTag::TableEmptyRow,
                "TableEmptyRow",
                &[1],
                origin,
            )?;
            return self.insert_subwidget(
                resolve_table_empty_id(table_id),
                WidgetIdTag::TableEmpty,
                "TableEmpty",
                &[1, 0],
                origin,
            );
        }
        self.register_table_rows(model, table_id, origin)
    }

    fn register_table_headers(
        &mut self,
        model: &crate::widgets::table::TableModel<'_>,
        table_id: u64,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        self.insert_subwidget(
            resolve_table_header_row_id(table_id),
            WidgetIdTag::TableHeaderRow,
            "TableHeaderRow",
            &[0],
            origin,
        )?;
        for (column_index, column) in model.columns().iter().enumerate() {
            self.insert_subwidget(
                resolve_table_header_id(table_id, column.key()),
                WidgetIdTag::TableHeader,
                "TableHeader",
                &[0, column_index],
                origin,
            )?;
        }
        Ok(())
    }

    fn register_table_rows(
        &mut self,
        model: &crate::widgets::table::TableModel<'_>,
        table_id: u64,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        for (row_index, row) in model.rows().iter().enumerate() {
            self.insert_subwidget(
                resolve_table_row_id(table_id, row.key()),
                WidgetIdTag::TableRow,
                "TableRow",
                &[row_index + 1],
                origin,
            )?;
            self.register_table_cells(model, table_id, row_index, origin)?;
        }
        Ok(())
    }

    fn register_table_cells(
        &mut self,
        model: &crate::widgets::table::TableModel<'_>,
        table_id: u64,
        row_index: usize,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let row = &model.rows()[row_index];
        for (column_index, column) in model.columns().iter().enumerate() {
            self.insert_subwidget(
                resolve_table_cell_id(table_id, row.key(), column.key()),
                WidgetIdTag::TableCell,
                "TableCell",
                &[row_index + 1, column_index],
                origin,
            )?;
        }
        Ok(())
    }

    fn register_dialog<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        action: DialogAction,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let Some(value) = widget.dialog_action_focus_id(&self.path, action) else {
            return Ok(());
        };
        let (family, widget_type, slot) = match action {
            DialogAction::Confirm => (WidgetIdTag::DialogConfirm, "DialogConfirm", 0),
            DialogAction::Cancel => (WidgetIdTag::DialogCancel, "DialogCancel", 1),
        };
        self.insert_subwidget(value, family, widget_type, &[slot], origin)
    }

    fn register_dropdown_menu<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        if let Widget::DropdownMenu { entries, .. } = widget {
            self.register_menu_radio_groups(
                widget.resolved_id(&self.path).unwrap(),
                entries,
                origin,
            )?;
        }
        let value = widget.dropdown_menu_popup_id(&self.path).unwrap();
        self.insert_subwidget(
            value,
            WidgetIdTag::DropdownMenuPopup,
            "DropdownMenuPopup",
            &[],
            origin,
        )?;
        self.register_dropdown_items(widget, origin)
    }

    fn register_dropdown_items<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        for entry_path in widget.dropdown_menu_item_paths() {
            self.register_submenu_popup(widget, &entry_path, origin)?;
            let value = widget
                .dropdown_menu_item_focus_id(&self.path, &entry_path)
                .unwrap();
            self.insert_subwidget(
                value,
                WidgetIdTag::DropdownMenuItem,
                "DropdownMenuItem",
                &entry_path,
                origin,
            )?;
        }
        Ok(())
    }

    fn register_submenu_popup<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        entry_path: &[usize],
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let Widget::DropdownMenu { entries, .. } = widget else {
            return Ok(());
        };
        if entry_at_path(entries, entry_path).map(|entry| entry.kind())
            != Some(DropdownMenuEntryKind::Submenu)
        {
            return Ok(());
        }
        let value = widget
            .dropdown_menu_submenu_popup_id(&self.path, entry_path)
            .unwrap();
        self.insert_subwidget(
            value,
            WidgetIdTag::DropdownMenuPopup,
            "DropdownMenuPopup",
            entry_path,
            origin,
        )
    }

    fn insert_subwidget(
        &mut self,
        value: u64,
        family: WidgetIdTag,
        widget_type: &'static str,
        subwidget_path: &[usize],
        origin: WidgetIdOrigin,
    ) -> WidgetIdResult {
        let mut path = self.path.clone();
        path.extend_from_slice(subwidget_path);
        self.snapshot.insert_owner(WidgetIdOwner {
            value,
            family,
            widget_type,
            path,
            origin,
        })
    }
}

pub(crate) fn validate_widget_id_snapshot<Msg>(
    root: &Widget<'_, Msg>,
) -> WidgetIdResult<WidgetIdSnapshot> {
    WidgetIdSnapshot::capture(root)
}

pub(crate) fn resolve_accessibility_path_id(path: &[usize]) -> u64 {
    let mut hash = ACCESSIBILITY_PATH_HASH_OFFSET ^ ACCESSIBILITY_PATH_TAG;
    for &segment in path {
        hash = hash.wrapping_mul(ACCESSIBILITY_PATH_HASH_PRIME);
        hash ^= (segment as u64).wrapping_add(1);
    }
    if hash == 0 {
        AUTOMATIC_ID_NAMESPACE_BIT
    } else {
        hash
    }
}

fn validate_owner_origin(raw: Option<u64>) -> WidgetIdResult<WidgetIdOrigin> {
    match raw {
        None | Some(AUTO_ID) => Ok(WidgetIdOrigin::Automatic),
        Some(raw) => {
            WidgetId::manual(raw)?;
            Ok(WidgetIdOrigin::Manual)
        }
    }
}

fn validate_owner_transition(
    value: u64,
    previous: &WidgetIdOwner,
    next: &WidgetIdOwner,
) -> WidgetIdResult {
    let automatic_moved =
        previous.origin == WidgetIdOrigin::Automatic && previous.path != next.path;
    if previous.family == next.family
        && previous.widget_type == next.widget_type
        && previous.origin == next.origin
        && !automatic_moved
    {
        return Ok(());
    }
    Err(WidgetIdError::IncompatibleReuse {
        value,
        previous_type: previous.widget_type,
        previous_path: previous.path.clone(),
        next_type: next.widget_type,
        next_path: next.path.clone(),
    })
}

fn validate_structure(
    validated: &[(usize, WidgetStructureKind)],
    rebuilt: &[(usize, WidgetStructureKind)],
) -> WidgetIdResult {
    let mismatch = (0..validated.len().max(rebuilt.len()))
        .find(|index| validated.get(*index) != rebuilt.get(*index));
    let Some(index) = mismatch else { return Ok(()) };
    Err(WidgetIdError::InconsistentStructure {
        index,
        validated_type: validated.get(index).map(|(_, kind)| kind.label()),
        rebuilt_type: rebuilt.get(index).map(|(_, kind)| kind.label()),
    })
}

fn duplicate_owner_error(first: &WidgetIdOwner, second: &WidgetIdOwner) -> WidgetIdError {
    WidgetIdError::Duplicate {
        value: first.value,
        first_type: first.widget_type,
        first_path: first.path.clone(),
        second_type: second.widget_type,
        second_path: second.path.clone(),
    }
}

fn inconsistent_tree_error(
    value: u64,
    validated: &WidgetIdSnapshot,
    rebuilt: &WidgetIdSnapshot,
) -> WidgetIdError {
    WidgetIdError::InconsistentTree {
        value,
        validated_owner: validated
            .owners
            .get(&value)
            .map(|owner| format!("{owner:?}")),
        rebuilt_owner: rebuilt.owners.get(&value).map(|owner| format!("{owner:?}")),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/dropdown_menu_id_unit_tests.rs"]
mod dropdown_menu_tests;
