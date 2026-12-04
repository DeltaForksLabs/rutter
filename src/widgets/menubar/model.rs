// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use crate::DropdownMenuEntry;

/// A keyed top-level menu. Nested submenu triggers and content are represented
/// together by [`DropdownMenuEntry::submenu`].
#[derive(Debug, Clone)]
pub struct MenubarMenu<'a, Msg> {
    key: u64,
    label: &'a str,
    entries: Vec<DropdownMenuEntry<'a, Msg>>,
    enabled: bool,
}

impl<'a, Msg> MenubarMenu<'a, Msg> {
    pub fn new(key: u64, label: &'a str, entries: Vec<DropdownMenuEntry<'a, Msg>>) -> Self {
        Self {
            key,
            label,
            entries,
            enabled: true,
        }
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn key(&self) -> u64 {
        self.key
    }
    pub fn label(&self) -> &'a str {
        self.label
    }
    pub fn entries(&self) -> &[DropdownMenuEntry<'a, Msg>] {
        &self.entries
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Validation failure for a bar, keyed entries, or an exclusive radio group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenubarError {
    Empty,
    InvalidKey(u64),
    DuplicateKey(u64),
    EmptyLabel(u64),
    InvalidSelection(u64),
    InvalidRadioGroup(u64),
}
impl std::fmt::Display for MenubarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str("menubar or radio group requires at least one item"),
            Self::InvalidKey(key) => write!(f, "menubar key {key} must be nonzero"),
            Self::DuplicateKey(key) => write!(f, "duplicate menubar sibling key {key}"),
            Self::EmptyLabel(key) => write!(f, "menubar key {key} requires a nonempty label"),
            Self::InvalidSelection(key) => write!(f, "radio selection {key} is not a group member"),
            Self::InvalidRadioGroup(key) => write!(
                f,
                "radio group {key} requires contiguous members, one label and exactly one selected member"
            ),
        }
    }
}
impl std::error::Error for MenubarError {}

fn validate(
    key: u64,
    label: &str,
    keys: &mut std::collections::HashSet<u64>,
) -> Result<(), MenubarError> {
    if key == 0 {
        return Err(MenubarError::InvalidKey(key));
    }
    if !keys.insert(key) {
        return Err(MenubarError::DuplicateKey(key));
    }
    if label.trim().is_empty() {
        return Err(MenubarError::EmptyLabel(key));
    }
    Ok(())
}

fn validate_entries<Msg>(entries: &[DropdownMenuEntry<'_, Msg>]) -> Result<(), MenubarError> {
    let mut keys = std::collections::HashSet::new();
    let mut groups = std::collections::HashMap::new();
    let mut previous_group = None;
    for entry in entries {
        if let Some(label) = entry.label() {
            if let Some(key) = entry.key() {
                validate(key, label, &mut keys)?;
            } else if label.trim().is_empty() {
                return Err(MenubarError::EmptyLabel(0));
            }
        }
        if let Some(children) = entry.submenu_entries() {
            validate_entries(children)?;
        }
        if let Some((key, label)) = entry.radio_group() {
            if groups.contains_key(&key) && previous_group != Some(key) {
                return Err(MenubarError::InvalidRadioGroup(key));
            }
            let (group_label, selected) = groups.entry(key).or_insert((label, 0));
            if *group_label != label || entry.selected().is_none() {
                return Err(MenubarError::InvalidRadioGroup(key));
            }
            *selected += usize::from(entry.selected() == Some(true));
        }
        previous_group = entry.radio_group().map(|(key, _)| key);
    }
    if let Some((key, _)) = groups.into_iter().find(|(_, (_, selected))| *selected != 1) {
        return Err(MenubarError::InvalidRadioGroup(key));
    }
    Ok(())
}

/// Validated top-level menus in logical start-to-end order.
#[derive(Debug, Clone)]
pub struct MenubarModel<'a, Msg> {
    menus: Vec<MenubarMenu<'a, Msg>>,
}
impl<'a, Msg> MenubarModel<'a, Msg> {
    pub fn new(menus: Vec<MenubarMenu<'a, Msg>>) -> Result<Self, MenubarError> {
        if menus.is_empty() {
            return Err(MenubarError::Empty);
        }
        let mut keys = std::collections::HashSet::new();
        for menu in &menus {
            validate(menu.key, menu.label, &mut keys)?;
            validate_entries(&menu.entries)?;
        }
        Ok(Self { menus })
    }
    pub fn menus(&self) -> &[MenubarMenu<'a, Msg>] {
        &self.menus
    }
}

/// Accessible bar name. Direction follows the application locale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenubarOptions<'a> {
    pub label: &'a str,
}
impl Default for MenubarOptions<'_> {
    fn default() -> Self {
        Self {
            label: "Application menu",
        }
    }
}
impl<'a> MenubarOptions<'a> {
    pub fn with_label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }
}

/// One controlled radio choice with a stable key and optional activation message.
#[derive(Debug, Clone)]
pub struct MenubarRadioItem<'a, Msg> {
    key: u64,
    label: &'a str,
    message: Option<Msg>,
}
impl<'a, Msg> MenubarRadioItem<'a, Msg> {
    pub fn new(key: u64, label: &'a str, message: Msg) -> Self {
        Self {
            key,
            label,
            message: Some(message),
        }
    }
    pub fn disabled(key: u64, label: &'a str) -> Self {
        Self {
            key,
            label,
            message: None,
        }
    }
}

/// Exclusive radio group: one selected member key, never independent booleans.
#[derive(Debug, Clone)]
pub struct MenubarRadioGroup<'a, Msg> {
    key: u64,
    label: &'a str,
    selected: u64,
    items: Vec<MenubarRadioItem<'a, Msg>>,
}
impl<'a, Msg> MenubarRadioGroup<'a, Msg> {
    pub fn new(
        key: u64,
        label: &'a str,
        selected: u64,
        items: Vec<MenubarRadioItem<'a, Msg>>,
    ) -> Result<Self, MenubarError> {
        validate(key, label, &mut Default::default())?;
        if items.is_empty() {
            return Err(MenubarError::Empty);
        }
        let mut keys = std::collections::HashSet::new();
        for item in &items {
            validate(item.key, item.label, &mut keys)?;
        }
        if !keys.contains(&selected) {
            return Err(MenubarError::InvalidSelection(selected));
        }
        Ok(Self {
            key,
            label,
            selected,
            items,
        })
    }
    /// Flattens into the shared menu level, retaining an accessible group identity.
    /// Keep these entries contiguous; do not interleave commands, separators or groups.
    pub fn into_entries(self) -> Vec<DropdownMenuEntry<'a, Msg>> {
        self.items
            .into_iter()
            .map(|item| {
                DropdownMenuEntry::Radio {
                    label: item.label,
                    selected: item.key == self.selected,
                    message: item.message,
                    key: Some(item.key),
                }
                .with_radio_group(self.key, self.label)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menubar_rejects_empty_duplicate_zero_keys_and_blank_labels() {
        assert_eq!(
            MenubarModel::<()>::new(vec![]).unwrap_err(),
            MenubarError::Empty
        );
        for (key, label, error) in [
            (0, "File", MenubarError::InvalidKey(0)),
            (1, "  ", MenubarError::EmptyLabel(1)),
        ] {
            assert_eq!(
                MenubarModel::<()>::new(vec![MenubarMenu::new(key, label, vec![])]).unwrap_err(),
                error
            );
        }
        assert_eq!(
            MenubarModel::<()>::new(vec![
                MenubarMenu::new(1, "File", vec![]),
                MenubarMenu::new(1, "Edit", vec![])
            ])
            .unwrap_err(),
            MenubarError::DuplicateKey(1)
        );
        assert_eq!(
            MenubarModel::new(vec![MenubarMenu::new(
                1,
                "File",
                vec![
                    DropdownMenuEntry::item("A", ()).with_key(7),
                    DropdownMenuEntry::item("B", ()).with_key(7)
                ]
            )])
            .unwrap_err(),
            MenubarError::DuplicateKey(7)
        );
    }

    #[test]
    fn menubar_radio_group_validates_and_exposes_exactly_one_controlled_selection() {
        let entries = MenubarRadioGroup::new(
            9,
            "Density",
            2,
            vec![
                MenubarRadioItem::new(1, "Normal", 10),
                MenubarRadioItem::disabled(2, "Compact"),
            ],
        )
        .unwrap()
        .into_entries();
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.selected() == Some(true))
                .count(),
            1
        );
        assert_eq!(entries[0].action_message(), Some(&10));
        assert!(entries[1].is_disabled());
        assert_eq!(entries[0].radio_group(), Some((9, "Density")));
        assert_eq!(
            MenubarRadioGroup::new(
                9,
                "Density",
                3,
                vec![MenubarRadioItem::new(1, "Normal", ())]
            )
            .unwrap_err(),
            MenubarError::InvalidSelection(3)
        );
        assert_eq!(
            MenubarRadioGroup::new(
                9,
                "Density",
                1,
                vec![
                    MenubarRadioItem::new(1, "Normal", ()),
                    MenubarRadioItem::new(1, "Compact", ())
                ]
            )
            .unwrap_err(),
            MenubarError::DuplicateKey(1)
        );
    }

    #[test]
    fn menubar_rejects_merged_groups_with_multiple_selections_and_reserves_keyed_ids() {
        let group = |key| {
            MenubarRadioGroup::new(
                10,
                "Density",
                key,
                vec![MenubarRadioItem::new(key, "Choice", ())],
            )
            .unwrap()
            .into_entries()
        };
        let mut entries = group(1);
        entries.extend(group(2));
        assert_eq!(
            MenubarModel::new(vec![MenubarMenu::new(1, "View", entries)]).unwrap_err(),
            MenubarError::InvalidRadioGroup(10)
        );

        let widget = crate::Widget::menubar(
            MenubarModel::new(vec![MenubarMenu::new(
                1,
                "File",
                vec![DropdownMenuEntry::item("Open", ())],
            )])
            .unwrap(),
            Default::default(),
            Default::default(),
        )
        .with_id(42);
        let snapshot = crate::widget::id::WidgetIdSnapshot::capture(&widget).unwrap();
        let trigger = super::super::menu_id(42, 1);
        snapshot
            .validate_owner_type(trigger, "MenubarMenu")
            .unwrap();
        snapshot
            .validate_owner_type(
                crate::widget::resolve_dropdown_item_id(trigger, &[0]),
                "BreadcrumbMenuItem",
            )
            .unwrap();
        let collision = crate::Widget::Row {
            children: vec![
                crate::Widget::dropdown_menu("Collision", vec![], Default::default())
                    .with_id(trigger),
                widget,
            ],
            style: Default::default(),
        };
        assert!(crate::widget::id::WidgetIdSnapshot::capture(&collision).is_err());
    }

    #[test]
    fn menubar_decoration_preserves_legacy_literals_semantics_and_paths() {
        let literal = DropdownMenuEntry::Checkbox {
            label: "Grid",
            checked: true,
            message: Some(10),
            key: Some(1),
        };
        let decorated = literal
            .clone()
            .with_svg_icon(b"svg")
            .with_shortcut("Ctrl+G")
            .with_key(2);
        assert_eq!(decorated.checked(), literal.checked());
        assert_eq!(decorated.kind(), literal.kind());
        assert_eq!(decorated.action_message(), Some(&10));
        assert_eq!(decorated.key(), Some(2));
        assert_eq!(decorated.svg_icon(), Some(b"svg".as_slice()));
        let display = crate::widgets::dropdown_menu::display_entries(&[decorated]);
        assert_eq!(display[0].svg_icon(), Some(b"svg".as_slice()));
        assert_eq!(display[0].action_message(), Some(&()));
        let submenu = DropdownMenuEntry::submenu("More", vec![literal]).with_svg_icon(b"svg");
        assert_eq!(
            crate::widgets::dropdown_menu::flatten_entry_paths(&[submenu]),
            [vec![0], vec![0, 0]]
        );
    }

    #[test]
    fn menubar_radio_groups_reject_members_split_by_command_separator_or_another_group() {
        for intervening in [
            DropdownMenuEntry::item("Command", ()),
            DropdownMenuEntry::separator(),
            DropdownMenuEntry::radio("Other", true, ())
                .with_key(3)
                .with_radio_group(11, "Other group"),
        ] {
            let mut entries = MenubarRadioGroup::new(
                10,
                "Density",
                1,
                vec![
                    MenubarRadioItem::new(1, "Normal", ()),
                    MenubarRadioItem::new(2, "Compact", ()),
                ],
            )
            .unwrap()
            .into_entries();
            entries.insert(1, intervening);
            assert_eq!(
                MenubarModel::new(vec![MenubarMenu::new(1, "View", entries)]).unwrap_err(),
                MenubarError::InvalidRadioGroup(10)
            );
        }
    }

    #[test]
    fn menubar_radio_groups_accept_adjacent_groups_and_independent_nested_keys() {
        let group = |key, first| {
            MenubarRadioGroup::new(
                key,
                "Choices",
                first,
                vec![
                    MenubarRadioItem::new(first, "First", ()),
                    MenubarRadioItem::new(first + 1, "Second", ()),
                ],
            )
            .unwrap()
            .into_entries()
        };
        let mut entries = group(10, 1);
        entries.extend(group(20, 3));
        entries.push(DropdownMenuEntry::submenu("Nested", group(10, 1)));
        assert!(MenubarModel::new(vec![MenubarMenu::new(1, "View", entries)]).is_ok());
    }
}
