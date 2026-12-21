// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Pointer-anchored context menus share dropdown surface geometry and navigation.

use std::collections::HashMap;

use skia_safe::{Contains, Font, Point, Rect};

use super::dropdown_menu_overlay::{DropdownMenuOverlayHit, DropdownMenuScrollTarget};
use crate::engine::widget_state::WidgetState;
use crate::i18n::LayoutDirection;
use crate::widget::{ContextMenuEntry, ContextMenuOptions, Widget};
use crate::widgets::dropdown_menu::{
    DropdownMenuEntryAccess, DropdownMenuState, DropdownMenuSurface, build_context_menu_surfaces,
    build_native_menu_surfaces_with_max_height, entries_at_level, point_to_entry,
};

pub(crate) struct ContextMenuOverlay<'a, Msg> {
    pub(crate) id: u64,
    pub(crate) entries: &'a [ContextMenuEntry<'a, Msg>],
    pub(crate) options: ContextMenuOptions,
    pub(crate) anchor: Point,
    pub(crate) state: DropdownMenuState,
    pub(crate) direction: LayoutDirection,
}

pub(crate) fn collect_open_context_menus<'w, Msg>(
    widget: &Widget<'w, Msg>,
    widget_states: &HashMap<u64, WidgetState>,
    direction: LayoutDirection,
) -> Vec<ContextMenuOverlay<'w, Msg>> {
    let mut menus = Vec::new();
    collect(
        widget,
        widget_states,
        direction,
        &mut Vec::new(),
        &mut menus,
    );
    menus
}

fn collect<'w, Msg>(
    mut widget: &Widget<'w, Msg>,
    widget_states: &HashMap<u64, WidgetState>,
    mut direction: LayoutDirection,
    path: &mut Vec<usize>,
    out: &mut Vec<ContextMenuOverlay<'w, Msg>>,
) {
    // A provider changes inheritance but must not contribute a widget ID path segment.
    while let Widget::DirectionProvider {
        direction: local,
        child,
    } = widget
    {
        direction = *local;
        widget = child;
    }
    if let Some((entries, options)) = widget.context_menu_spec() {
        let id = widget.resolved_id(path).unwrap();
        if let Some(menu) = widget_states
            .get(&id)
            .and_then(WidgetState::as_context_menu)
            && menu.is_open
        {
            let mut state = menu.navigation.clone();
            if !state.is_open() {
                state.open_at_index(None);
            }
            out.push(ContextMenuOverlay {
                id,
                entries,
                options,
                anchor: Point::new(menu.anchor_x, menu.anchor_y),
                state,
                direction,
            });
        }
    }

    let mut visit = |index, child: &Widget<'w, Msg>| {
        path.push(index);
        collect(child, widget_states, direction, path, out);
        path.pop();
    };
    match widget {
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                visit(index, child);
            }
        }
        Widget::Container { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. }
        | Widget::Accordion {
            expanded: true,
            child,
            ..
        }
        | Widget::Modal {
            visible: true,
            child,
            ..
        }
        | Widget::Dialog {
            visible: true,
            child,
            ..
        }
        | Widget::Drawer {
            open: true, child, ..
        } => visit(0, child),
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            visit(0, anchor);
            if *open {
                visit(1, content);
            }
        }
        _ => {}
    }
}

pub(crate) fn context_surfaces<Msg>(
    menu: &ContextMenuOverlay<'_, Msg>,
    viewport: (f32, f32),
    font: &Font,
) -> Vec<DropdownMenuSurface> {
    build_context_menu_surfaces(
        menu.anchor,
        menu.entries,
        &menu.state,
        Rect::from_xywh(0.0, 0.0, viewport.0, viewport.1),
        menu.direction,
        font,
        menu.options.effective_max_height(),
    )
}

pub(crate) fn native_context_surfaces<Msg>(
    menu: &ContextMenuOverlay<'_, Msg>,
    font: &Font,
) -> Vec<DropdownMenuSurface> {
    build_native_menu_surfaces_with_max_height(
        menu.anchor,
        menu.entries,
        &menu.state,
        menu.direction,
        &|entries| crate::widget::estimate_context_menu_width(entries, font),
        menu.options.effective_max_height(),
    )
}

pub(crate) fn context_entry_hit<Msg>(
    menu: &ContextMenuOverlay<'_, Msg>,
    surface: &DropdownMenuSurface,
    point: Point,
) -> Option<DropdownMenuOverlayHit> {
    let entries = entries_at_level(menu.entries, &surface.level_path)?;
    let index = point_to_entry(surface, entries, point)?;
    let entry = &entries[index];
    let mut path = surface.level_path.clone();
    path.push(index);
    Some(DropdownMenuOverlayHit::Entry {
        id: menu.id,
        path,
        kind: entry.entry_kind(),
        disabled: entry.entry_is_disabled(),
    })
}

pub(crate) fn context_cursor_targets<Msg>(
    menus: &[ContextMenuOverlay<'_, Msg>],
    point: Point,
    viewport: (f32, f32),
    font: &Font,
) -> (
    Option<DropdownMenuOverlayHit>,
    Option<DropdownMenuScrollTarget>,
) {
    for menu in menus.iter().rev() {
        let surfaces = context_surfaces(menu, viewport, font);
        if let Some(surface) = surfaces
            .iter()
            .rev()
            .find(|surface| surface.rect.contains(point))
        {
            return (
                context_entry_hit(menu, surface, point),
                Some(DropdownMenuScrollTarget {
                    id: menu.id,
                    level: surface.level_path.len(),
                    current_scroll: surface.scroll_y,
                    max_scroll: surface.max_scroll,
                }),
            );
        }
    }
    (None, None)
}

#[cfg(test)]
#[path = "../../tests/unit/context_menu_overlay_unit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/context_menu_height_unit_tests.rs"]
mod height_tests;
