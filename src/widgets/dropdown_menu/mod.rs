// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

mod geometry;
mod model;
mod runtime;
mod state;

pub use model::{DropdownMenuDecoration, DropdownMenuEntry, DropdownMenuEntryKind};
pub use state::DropdownMenuState;

/// Own only presentation structure so portals can outlive reconstructed items.
/// Application messages remain exclusively in the current engine runtime.
pub(crate) fn display_entries<'a, Msg>(
    entries: &[DropdownMenuEntry<'a, Msg>],
) -> Vec<DropdownMenuEntry<'a, ()>> {
    entries
        .iter()
        .map(|entry| match entry {
            DropdownMenuEntry::Item {
                label,
                message,
                key,
            } => DropdownMenuEntry::Item {
                label,
                message: message.as_ref().map(|_| ()),
                key: *key,
            },
            DropdownMenuEntry::Checkbox {
                label,
                checked,
                message,
                key,
            } => DropdownMenuEntry::Checkbox {
                label,
                checked: *checked,
                message: message.as_ref().map(|_| ()),
                key: *key,
            },
            DropdownMenuEntry::Radio {
                label,
                selected,
                message,
                key,
            } => DropdownMenuEntry::Radio {
                label,
                selected: *selected,
                message: message.as_ref().map(|_| ()),
                key: *key,
            },
            DropdownMenuEntry::Submenu {
                label,
                entries,
                enabled,
                key,
            } => DropdownMenuEntry::Submenu {
                label,
                entries: display_entries(entries),
                enabled: *enabled,
                key: *key,
            },
            DropdownMenuEntry::Separator => DropdownMenuEntry::Separator,
            DropdownMenuEntry::Decorated { entry, decoration } => DropdownMenuEntry::Decorated {
                entry: Box::new(display_entries(std::slice::from_ref(entry.as_ref())).remove(0)),
                decoration: decoration.clone(),
            },
        })
        .collect()
}

#[allow(unused_imports)]
pub(crate) use geometry::{
    DropdownMenuSurface, ITEM_ROW_HEIGHT, MAX_HEIGHT, MENU_PADDING, MIN_WIDTH, ROOT_GAP,
    SEPARATOR_HEIGHT, SUBMENU_OVERLAP, VIEWPORT_MARGIN, build_context_menu_surfaces,
    build_native_menu_surfaces, build_native_menu_surfaces_with_max_height,
    build_open_menu_surfaces, clamp_scroll, estimate_content_height, estimate_level_width,
    maximum_scroll, place_root_surface, place_submenu_surface, point_to_entry,
    resolve_native_menu_surfaces, row_rect, scroll_to_reveal,
};
#[allow(unused_imports)]
pub(crate) use runtime::{
    DropdownMenuEntryAccess, OwnedDropdownMenuEntry, entries_at_level, entry_at_path,
    first_focusable_index, flatten_entry_paths, last_focusable_index, next_focusable_index,
    previous_focusable_index, to_owned_context_entries, to_owned_entries, typeahead_prefix_match,
};
