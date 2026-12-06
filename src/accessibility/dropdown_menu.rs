// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use accesskit::{
    Action, HasPopup, Node, NodeId, Orientation as AccessOrientation, Rect, Role, Toggled,
};
use skia_safe::Rect as SkiaRect;

use super::{AccessibilityBuilder, LayoutFrame, access_node_id, access_rect};
use crate::i18n::LayoutDirection;
use crate::widget::Widget;
use crate::widgets::dropdown_menu::{
    DropdownMenuEntry, DropdownMenuEntryKind, DropdownMenuState, DropdownMenuSurface,
    build_open_menu_surfaces, entries_at_level, row_rect,
};

pub(super) fn collect<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    widget: &Widget<'_, Msg>,
    label: &str,
    entries: &[DropdownMenuEntry<'_, Msg>],
    frame: LayoutFrame,
    widget_path: &[usize],
) -> Vec<NodeId> {
    let raw_id = widget.resolved_id(widget_path).unwrap();
    collect_from_trigger(builder, raw_id, label, entries, frame)
}

pub(super) fn collect_from_trigger<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    label: &str,
    entries: &[DropdownMenuEntry<'_, Msg>],
    frame: LayoutFrame,
) -> Vec<NodeId> {
    if !builder.dropdown_geometries.contains_key(&raw_id) {
        return Vec::new();
    }
    let state = dropdown_state(builder, raw_id);
    let surfaces = menu_surfaces(builder, raw_id, frame, entries, &state);
    let menu_id = open_root_menu(builder, raw_id, label, entries, &state, &surfaces);
    let trigger_id = push_trigger(
        builder,
        raw_id,
        label,
        trigger_bounds(builder, raw_id, frame.rect),
        &state,
        menu_id,
    );
    match menu_id {
        Some(menu_id) => vec![trigger_id, menu_id],
        None => vec![trigger_id],
    }
}

fn dropdown_state(builder: &AccessibilityBuilder<'_, '_>, id: u64) -> DropdownMenuState {
    let mut state = builder
        .inputs
        .widget_states
        .get(&id)
        .and_then(|state| state.as_dropdown_menu())
        .cloned()
        .unwrap_or_default();
    if !builder.visible_dropdowns.contains(&id) {
        state.close();
    }
    state
}

fn menu_surfaces<Msg>(
    builder: &AccessibilityBuilder<'_, '_>,
    id: u64,
    frame: LayoutFrame,
    entries: &[DropdownMenuEntry<'_, Msg>],
    state: &DropdownMenuState,
) -> Vec<DropdownMenuSurface> {
    if let Some((crate::render::NativeMenuKind::Dropdown(native_id), surfaces)) =
        &builder.native_menu_layout
        && *native_id == id
    {
        return surfaces.clone();
    }
    let (anchor, direction) = builder
        .dropdown_geometries
        .get(&id)
        .map(|geometry| (geometry.anchor, geometry.direction))
        .unwrap_or_else(|| (skia_rect(frame.rect), builder.inputs.direction));
    let viewport = SkiaRect::from_xywh(
        0.0,
        0.0,
        builder.inputs.viewport.0,
        builder.inputs.viewport.1,
    );
    build_open_menu_surfaces(anchor, entries, state, viewport, direction)
}

fn trigger_bounds(builder: &AccessibilityBuilder<'_, '_>, id: u64, fallback: Rect) -> Rect {
    builder
        .dropdown_geometries
        .get(&id)
        .map(|geometry| geometry.visible_anchor)
        .map(access_rect)
        .unwrap_or(fallback)
}

fn set_menu_text_direction(builder: &AccessibilityBuilder<'_, '_>, raw_id: u64, node: &mut Node) {
    if let Some(geometry) = builder.dropdown_geometries.get(&raw_id) {
        node.set_text_direction(match geometry.direction {
            LayoutDirection::Ltr => accesskit::TextDirection::LeftToRight,
            LayoutDirection::Rtl => accesskit::TextDirection::RightToLeft,
        });
    }
}

fn open_root_menu<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    label: &str,
    entries: &[DropdownMenuEntry<'_, Msg>],
    state: &DropdownMenuState,
    surfaces: &[DropdownMenuSurface],
) -> Option<NodeId> {
    if !state.is_open() {
        return None;
    }
    collect_level(builder, raw_id, label, entries, state, surfaces, &[])
}

fn push_trigger(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    label: &str,
    bounds: Rect,
    state: &DropdownMenuState,
    menu_id: Option<NodeId>,
) -> NodeId {
    let id = access_node_id(raw_id);
    let mut node = Node::new(Role::Button);
    node.set_bounds(bounds);
    node.set_label(label);
    set_menu_text_direction(builder, raw_id, &mut node);
    node.set_has_popup(HasPopup::Menu);
    node.set_expanded(state.is_open());
    node.add_action(Action::Focus);
    node.add_action(Action::Click);
    node.add_action(expansion_action(state.is_open()));
    if let Some(menu_id) = menu_id {
        node.set_controls(vec![menu_id]);
    }
    builder.nodes.push((id, node));
    id
}

#[allow(clippy::too_many_arguments)]
fn collect_level<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    label: &str,
    root_entries: &[DropdownMenuEntry<'_, Msg>],
    state: &DropdownMenuState,
    surfaces: &[DropdownMenuSurface],
    level_path: &[usize],
) -> Option<NodeId> {
    let surface = surfaces
        .iter()
        .find(|surface| surface.level_path == level_path)?;
    let entries = entries_at_level(root_entries, level_path)?;
    let children = collect_items(
        builder,
        raw_id,
        root_entries,
        entries,
        state,
        surfaces,
        surface,
    );
    let id = menu_node_id(raw_id, level_path);
    let mut node = Node::new(Role::Menu);
    node.set_bounds(access_rect(surface.rect));
    node.set_label(label);
    set_menu_text_direction(builder, raw_id, &mut node);
    node.set_orientation(AccessOrientation::Vertical);
    node.set_children(children);
    builder.nodes.push((id, node));
    Some(id)
}

#[allow(clippy::too_many_arguments)]
fn collect_items<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    root_entries: &[DropdownMenuEntry<'_, Msg>],
    entries: &[DropdownMenuEntry<'_, Msg>],
    state: &DropdownMenuState,
    surfaces: &[DropdownMenuSurface],
    surface: &DropdownMenuSurface,
) -> Vec<NodeId> {
    let items: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            collect_item(
                builder,
                raw_id,
                root_entries,
                entries,
                entry,
                index,
                state,
                surfaces,
                surface,
            )
        })
        .collect();
    let mut children = Vec::new();
    let mut groups = std::collections::HashSet::new();
    for (index, entry) in entries.iter().enumerate() {
        if !entry.is_focusable() {
            continue;
        }
        let id = access_node_id(crate::widget::resolve_dropdown_item_id(
            raw_id,
            &appended_path(&surface.level_path, index),
        ));
        if let Some((key, label)) = entry.radio_group() {
            if !groups.insert(key) {
                continue;
            }
            let members: Vec<_> = entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    entry
                        .radio_group()
                        .is_some_and(|(candidate, _)| candidate == key)
                })
                .map(|(index, _)| {
                    access_node_id(crate::widget::resolve_dropdown_item_id(
                        raw_id,
                        &appended_path(&surface.level_path, index),
                    ))
                })
                .filter(|id| items.contains(id))
                .collect();
            if members.is_empty() {
                continue;
            }
            let mut group = Node::new(Role::Group);
            group.set_label(label);
            set_menu_text_direction(builder, raw_id, &mut group);
            if let Some(bounds) = members
                .iter()
                .filter_map(|member| {
                    builder
                        .nodes
                        .iter()
                        .find(|(id, _)| id == member)
                        .and_then(|(_, node)| node.bounds())
                })
                .reduce(|bounds, next| {
                    Rect::new(
                        bounds.x0.min(next.x0),
                        bounds.y0.min(next.y0),
                        bounds.x1.max(next.x1),
                        bounds.y1.max(next.y1),
                    )
                })
            {
                group.set_bounds(bounds);
            }
            group.set_children(members);
            let group_id = access_node_id(crate::widgets::menubar::radio_group_id(
                raw_id,
                &surface.level_path,
                key,
            ));
            builder.nodes.push((group_id, group));
            children.push(group_id);
        } else if items.contains(&id) {
            children.push(id);
        }
    }
    children
}

#[allow(clippy::too_many_arguments)]
fn collect_item<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    root_entries: &[DropdownMenuEntry<'_, Msg>],
    level_entries: &[DropdownMenuEntry<'_, Msg>],
    entry: &DropdownMenuEntry<'_, Msg>,
    index: usize,
    state: &DropdownMenuState,
    surfaces: &[DropdownMenuSurface],
    surface: &DropdownMenuSurface,
) -> Option<NodeId> {
    let role = entry_role(entry.kind())?;
    let bounds = clipped_row_rect(surface, level_entries, index)?;
    if entry.radio_group().is_some() && bounds.is_empty() {
        return None;
    }
    let path = appended_path(&surface.level_path, index);
    let id = access_node_id(crate::widget::resolve_dropdown_item_id(raw_id, &path));
    let mut node = menu_item_node(entry, role, access_rect(bounds));
    set_menu_text_direction(builder, raw_id, &mut node);
    apply_submenu_expansion(&mut node, entry, state, &path);
    if let Some(submenu_id) =
        collect_submenu(builder, raw_id, root_entries, entry, state, surfaces, &path)
    {
        node.set_children(vec![submenu_id]);
    }
    builder.nodes.push((id, node));
    Some(id)
}

fn clipped_row_rect<Msg>(
    surface: &DropdownMenuSurface,
    entries: &[DropdownMenuEntry<'_, Msg>],
    index: usize,
) -> Option<SkiaRect> {
    let row = row_rect(surface, entries, index)?;
    if row.bottom <= surface.rect.top {
        return Some(SkiaRect::from_xywh(
            surface.rect.left,
            surface.rect.top,
            0.0,
            0.0,
        ));
    }
    if row.top >= surface.rect.bottom {
        return Some(SkiaRect::from_xywh(
            surface.rect.left,
            surface.rect.bottom,
            0.0,
            0.0,
        ));
    }
    Some(SkiaRect::new(
        row.left.max(surface.rect.left),
        row.top.max(surface.rect.top),
        row.right.min(surface.rect.right),
        row.bottom.min(surface.rect.bottom),
    ))
}

#[allow(clippy::too_many_arguments)]
fn collect_submenu<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    raw_id: u64,
    root_entries: &[DropdownMenuEntry<'_, Msg>],
    entry: &DropdownMenuEntry<'_, Msg>,
    state: &DropdownMenuState,
    surfaces: &[DropdownMenuSurface],
    path: &[usize],
) -> Option<NodeId> {
    if entry.kind() != DropdownMenuEntryKind::Submenu
        || entry.is_disabled()
        || !submenu_is_open(state, path)
    {
        return None;
    }
    collect_level(
        builder,
        raw_id,
        entry.label()?,
        root_entries,
        state,
        surfaces,
        path,
    )
}

fn menu_item_node<Msg>(entry: &DropdownMenuEntry<'_, Msg>, role: Role, bounds: Rect) -> Node {
    let mut node = Node::new(role);
    node.set_bounds(bounds);
    node.set_label(entry.label().unwrap_or_default());
    node.add_action(Action::Focus);
    apply_item_state(&mut node, entry);
    apply_item_actions(&mut node, entry);
    node
}

fn apply_item_state<Msg>(node: &mut Node, entry: &DropdownMenuEntry<'_, Msg>) {
    if entry.is_disabled() {
        node.set_disabled();
    }
    if let Some(checked) = entry.checked() {
        node.set_toggled(Toggled::from(checked));
    }
    if let Some(selected) = entry.selected() {
        node.set_toggled(Toggled::from(selected));
    }
    if entry.kind() == DropdownMenuEntryKind::Submenu {
        node.set_has_popup(HasPopup::Menu);
    }
}

fn apply_item_actions<Msg>(node: &mut Node, entry: &DropdownMenuEntry<'_, Msg>) {
    if entry.is_disabled() {
        return;
    }
    node.add_action(Action::Click);
}

fn apply_submenu_expansion<Msg>(
    node: &mut Node,
    entry: &DropdownMenuEntry<'_, Msg>,
    state: &DropdownMenuState,
    path: &[usize],
) {
    if entry.kind() != DropdownMenuEntryKind::Submenu {
        return;
    }
    let expanded = !entry.is_disabled() && submenu_is_open(state, path);
    node.set_expanded(expanded);
    if !entry.is_disabled() {
        node.add_action(expansion_action(expanded));
    }
}

fn menu_node_id(raw_id: u64, level_path: &[usize]) -> NodeId {
    access_node_id(crate::widget::resolve_dropdown_popup_id(raw_id, level_path))
}

fn entry_role(kind: DropdownMenuEntryKind) -> Option<Role> {
    match kind {
        DropdownMenuEntryKind::Item | DropdownMenuEntryKind::Submenu => Some(Role::MenuItem),
        DropdownMenuEntryKind::Checkbox => Some(Role::MenuItemCheckBox),
        DropdownMenuEntryKind::Radio => Some(Role::MenuItemRadio),
        DropdownMenuEntryKind::Separator => None,
    }
}

fn submenu_is_open(state: &DropdownMenuState, path: &[usize]) -> bool {
    state.open_submenu_path().starts_with(path)
}

fn expansion_action(expanded: bool) -> Action {
    if expanded {
        Action::Collapse
    } else {
        Action::Expand
    }
}

fn appended_path(path: &[usize], index: usize) -> Vec<usize> {
    let mut result = path.to_vec();
    result.push(index);
    result
}

fn skia_rect(rect: Rect) -> SkiaRect {
    SkiaRect::new(
        rect.x0 as f32,
        rect.y0 as f32,
        rect.x1 as f32,
        rect.y1 as f32,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/dropdown_menu_accessibility_unit_tests.rs"]
mod tests;
