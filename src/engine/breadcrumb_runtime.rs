// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Responsive focus follows the same keyed navigation owner across reflow.
use super::{WidgetRuntimeCaches, runtime_focus_is_live};
use crate::widgets::breadcrumb::overflow_id;
use std::collections::HashSet;

pub(super) fn needs_item_layout<Msg>(widget: &crate::Widget<'_, Msg>) -> bool {
    // Only geometry-dependent Breadcrumbs and nested collections need an extra
    // metadata layout. Ordinary cells retain the existing lightweight traversal.
    use crate::Widget;
    match widget.without_direction_provider() {
        Widget::Breadcrumb { .. }
        | Widget::Menubar { .. }
        | Widget::Avatar { .. }
        | Widget::AvatarGroup { .. }
        | Widget::InteractiveVirtualListContent { .. }
        | Widget::InteractiveVirtualListContentWith { .. }
        | Widget::InteractiveVirtualGridContent { .. }
        | Widget::InteractiveVirtualGridContentWith { .. }
        | Widget::InteractiveCarouselView { .. }
        | Widget::InteractiveCarouselViewWith { .. } => true,
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            children.iter().any(needs_item_layout)
        }
        Widget::Disabled { child }
        | Widget::Container { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::Accordion { child, .. }
        | Widget::TableOfContents { child, .. }
        | Widget::Modal { child, .. }
        | Widget::Drawer {
            open: true, child, ..
        }
        | Widget::Dialog { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. } => needs_item_layout(child),
        Widget::Popover {
            anchor, content, ..
        } => needs_item_layout(anchor) || needs_item_layout(content),
        _ => false,
    }
}

#[derive(Debug)]
pub(super) struct BreadcrumbRuntime {
    pub(super) levels: Vec<u64>,
    pub(super) hidden: Vec<u64>,
}

pub(super) fn replacement_focus<Msg: Clone>(
    previous: &WidgetRuntimeCaches<Msg>,
    next: &WidgetRuntimeCaches<Msg>,
    focus: Option<u64>,
    closed: &HashSet<u64>,
) -> Option<u64> {
    let focus = focus?;
    let menu_item = previous.dropdown_menu_items.get(&focus);
    let trigger = menu_item.map_or(focus, |item| item.parent_id);
    if runtime_focus_is_live(next, focus) && !closed.contains(&trigger) {
        return None;
    }
    let (&owner, old) = previous
        .breadcrumb_owners
        .iter()
        .find(|(owner, breadcrumb)| {
            trigger == overflow_id(**owner) || breadcrumb.levels.contains(&trigger)
        })?;
    let current = next.breadcrumb_owners.get(&owner)?;
    let visible = next.breadcrumb_focus.get(&owner)?;
    let live = |id: &u64| visible.contains(id) && runtime_focus_is_live(next, *id);
    let target = if trigger == overflow_id(owner) {
        menu_item
            .and_then(|item| item.path.first())
            .and_then(|index| old.hidden.get(*index))
            .or_else(|| old.hidden.last())
            .copied()
    } else {
        Some(trigger)
    };
    if let Some(target) = target {
        if live(&target) {
            return Some(target);
        }
        let overflow = overflow_id(owner);
        if current.hidden.contains(&target) && live(&overflow) {
            return Some(overflow);
        }
        if let Some(index) = old.levels.iter().position(|id| *id == target)
            && let Some(ancestor) = old.levels[..index].iter().rev().find(|id| live(id))
        {
            return Some(*ancestor);
        }
    }
    visible.iter().copied().find(live)
}
