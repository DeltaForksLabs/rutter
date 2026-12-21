// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::collections::{HashMap, HashSet};

use skia_safe::{Point, Rect as SkiaRect};
use taffy::prelude::{NodeId, TaffyTree};

use super::super::hit_test::{modal_card_rect, popover_rect};
use crate::engine::widget_state::{PopoverState, WidgetState};
use crate::i18n::LayoutDirection;
use crate::input_state::InputWidgetState;
use crate::layout::RutterContext;
use crate::widget::Widget;
use crate::widgets::dropdown_menu::{DropdownMenuEntry, DropdownMenuState};
use crate::widgets::table_of_contents::layout_nodes;

mod search;
mod virtual_items;

#[cfg(test)]
pub(crate) use search::collect_open_search_overlays;
pub(crate) use search::{SearchOverlay, collect_open_search_overlays_with_resources};

#[derive(Clone, Copy)]
pub(crate) struct SelectOverlay<'a> {
    pub(crate) id: u64,
    pub(crate) options: &'a [&'a str],
    pub(crate) selected_index: usize,
    pub(crate) hovered_option: Option<usize>,
    pub(crate) anchor: SkiaRect,
    owner: OverlayOwner,
}

pub(crate) struct DropdownOverlay<'a> {
    pub(crate) id: u64,
    pub(crate) direction: LayoutDirection,
    pub(crate) entries: Vec<DropdownMenuEntry<'a, ()>>,
    pub(crate) anchor: SkiaRect,
    pub(crate) visible_anchor: SkiaRect,
    pub(crate) state: DropdownMenuState,
    pub(crate) owner: OverlayOwner,
}

#[derive(Clone, Copy)]
pub(crate) struct DropdownTrigger {
    pub(crate) id: u64,
    pub(crate) direction: LayoutDirection,
    pub(crate) anchor: SkiaRect,
    pub(crate) visible_anchor: SkiaRect,
    owner: OverlayOwner,
}

pub(crate) struct MenuVisibility<'entry> {
    pub(crate) triggers: Vec<DropdownTrigger>,
    pub(crate) dropdowns: Vec<DropdownOverlay<'entry>>,
    pub(crate) menubar_controls: HashSet<u64>,
}

/// Share live clipping and foreground ownership between dispatch and accessibility.
pub(crate) fn collect_menu_visibility_with_resources<'entry, Msg>(
    widget: &Widget<'entry, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
    resources: &crate::render::RichTextResources<'_>,
) -> MenuVisibility<'entry> {
    let mut collector = SelectOverlayCollector::new(taffy, widget_states, viewport);
    collector.search_resources = Some(resources);
    collector.collect_dropdowns = widget_states
        .values()
        .any(|state| state.as_dropdown_menu().is_some());
    collector.visit(widget, root, Point::new(0.0, 0.0));
    let foreground = collector.top_owner;
    MenuVisibility {
        triggers: collector
            .dropdown_triggers
            .into_iter()
            .filter(|trigger| trigger.owner == foreground)
            .collect(),
        dropdowns: collector
            .dropdowns
            .into_iter()
            .filter(|overlay| overlay.owner == foreground)
            .collect(),
        menubar_controls: collector
            .menubar_controls
            .into_iter()
            .filter_map(|(id, owner)| (owner == foreground).then_some(id))
            .collect(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct OverlayOwner {
    phase: u8,
    order: u64,
}

pub(crate) fn collect_open_select_overlays<'a, Msg>(
    widget: &Widget<'a, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
) -> Vec<SelectOverlay<'a>> {
    let mut collector = SelectOverlayCollector::new(taffy, widget_states, viewport);
    collector.visit(widget, root, Point::new(0.0, 0.0));
    collector.finish_selects()
}

#[cfg(test)]
pub(crate) fn collect_open_dropdown_overlays<'widget, 'entry, Msg>(
    widget: &'widget Widget<'entry, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
) -> Vec<DropdownOverlay<'entry>>
where
    'entry: 'widget,
{
    collect_open_dropdown_overlays_with_resources(
        widget,
        taffy,
        root,
        widget_states,
        viewport,
        &crate::render::RichTextResources::new(None),
    )
}

pub(crate) fn collect_open_dropdown_overlays_with_resources<'entry, Msg>(
    widget: &Widget<'entry, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
    resources: &crate::render::RichTextResources<'_>,
) -> Vec<DropdownOverlay<'entry>> {
    if !widget_states
        .values()
        .any(|state| state.as_dropdown_menu().is_some_and(|menu| menu.is_open()))
    {
        return Vec::new();
    }
    let mut collector = SelectOverlayCollector::new(taffy, widget_states, viewport);
    collector.search_resources = Some(resources);
    collector.collect_dropdowns = widget_states
        .values()
        .any(|state| state.as_dropdown_menu().is_some());
    collector.visit(widget, root, Point::new(0.0, 0.0));
    collector.finish_dropdowns()
}

#[cfg(test)]
pub(crate) fn collect_dropdown_triggers<'widget, 'entry, Msg>(
    widget: &'widget Widget<'entry, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
) -> Vec<DropdownTrigger>
where
    'entry: 'widget,
{
    collect_dropdown_triggers_with_resources(
        widget,
        taffy,
        root,
        widget_states,
        viewport,
        &crate::render::RichTextResources::new(None),
    )
}

pub(crate) fn collect_dropdown_triggers_with_resources<Msg>(
    widget: &Widget<'_, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
    resources: &crate::render::RichTextResources<'_>,
) -> Vec<DropdownTrigger> {
    let mut collector = SelectOverlayCollector::new(taffy, widget_states, viewport);
    collector.search_resources = Some(resources);
    collector.collect_dropdowns = widget_states
        .values()
        .any(|state| state.as_dropdown_menu().is_some());
    collector.visit(widget, root, Point::new(0.0, 0.0));
    collector.finish_dropdown_triggers()
}

pub(crate) fn collect_context_menu_owners<Msg>(
    widget: &Widget<'_, Msg>,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget_states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
) -> HashMap<u64, OverlayOwner> {
    let mut collector = SelectOverlayCollector::new(taffy, widget_states, viewport);
    collector.visit(widget, root, Point::new(0.0, 0.0));
    collector
        .context_menu_owners
        .retain(|_, owner| *owner == collector.top_owner);
    collector.context_menu_owners
}

struct SelectOverlayCollector<'tree, 'widget, 'entry, Msg> {
    taffy: &'tree TaffyTree<RutterContext>,
    widget_states: &'tree HashMap<u64, WidgetState>,
    viewport: (f32, f32),
    overlays: Vec<SelectOverlay<'entry>>,
    dropdowns: Vec<DropdownOverlay<'entry>>,
    collect_dropdowns: bool,
    widget_type: std::marker::PhantomData<&'widget Msg>,
    dropdown_triggers: Vec<DropdownTrigger>,
    menubar_controls: HashMap<u64, OverlayOwner>,
    context_menu_owners: HashMap<u64, OverlayOwner>,
    searches: Vec<SearchOverlay<'entry>>,
    search_context: Option<(&'tree HashMap<u64, InputWidgetState>, Option<u64>)>,
    search_resources: Option<&'tree crate::render::RichTextResources<'tree>>,
    path: Vec<usize>,
    clip: Option<SkiaRect>,
    active_owner: OverlayOwner,
    top_owner: OverlayOwner,
    next_order: u64,
}

impl<'tree, 'widget, 'entry: 'widget, Msg> SelectOverlayCollector<'tree, 'widget, 'entry, Msg> {
    fn new(
        taffy: &'tree TaffyTree<RutterContext>,
        widget_states: &'tree HashMap<u64, WidgetState>,
        viewport: (f32, f32),
    ) -> Self {
        Self {
            taffy,
            widget_states,
            viewport,
            overlays: Vec::new(),
            dropdowns: Vec::new(),
            collect_dropdowns: false,
            widget_type: std::marker::PhantomData,
            dropdown_triggers: Vec::new(),
            menubar_controls: HashMap::new(),
            context_menu_owners: HashMap::new(),
            searches: Vec::new(),
            search_context: None,
            search_resources: None,
            path: Vec::new(),
            clip: Some(SkiaRect::from_xywh(0.0, 0.0, viewport.0, viewport.1)),
            active_owner: OverlayOwner::default(),
            top_owner: OverlayOwner::default(),
            next_order: 0,
        }
    }

    fn finish_selects(mut self) -> Vec<SelectOverlay<'entry>> {
        self.overlays
            .retain(|overlay| overlay.owner == self.top_owner);
        self.overlays
    }

    fn finish_dropdowns(mut self) -> Vec<DropdownOverlay<'entry>> {
        self.dropdowns
            .retain(|overlay| overlay.owner == self.top_owner);
        self.dropdowns
    }

    fn finish_dropdown_triggers(mut self) -> Vec<DropdownTrigger> {
        self.dropdown_triggers
            .retain(|trigger| trigger.owner == self.top_owner);
        self.dropdown_triggers
    }

    fn visit(&mut self, widget: &'widget Widget<'entry, Msg>, node: NodeId, parent: Point) {
        let widget = widget.without_direction_provider();
        let Some((absolute, size)) = self.node_frame(node, parent) else {
            return;
        };
        match widget {
            Widget::Select {
                options,
                selected_index,
                ..
            }
            | Widget::SelectWith {
                options,
                selected_index,
                ..
            } => self.capture_select(widget, options, *selected_index, absolute, size),
            Widget::SearchBar {
                suggestions: Some(_),
                ..
            }
            | Widget::SearchBarWith {
                suggestions: Some(_),
                ..
            }
            | Widget::ComboBox { .. }
            | Widget::ComboBoxWith { .. } => self.capture_search(
                widget,
                &widget.search_suggestions().unwrap(),
                absolute,
                size,
                node,
            ),
            Widget::DropdownMenu { entries, .. } => self.capture_dropdown_at(
                widget.resolved_id(&self.path).unwrap(),
                entries,
                SkiaRect::from_xywh(absolute.x, absolute.y, size.0, size.1),
                node,
            ),
            Widget::Avatar {
                avatar,
                entries: Some(entries),
                ..
            } => {
                let bounds = crate::render::avatar::content_rect(self.taffy.layout(node).unwrap());
                let anchor = crate::widgets::avatar::face_rect(bounds, avatar.diameter())
                    .with_offset(absolute);
                self.capture_dropdown_at(
                    widget.resolved_id(&self.path).unwrap(),
                    entries,
                    anchor,
                    node,
                );
            }
            Widget::Menubar { model, .. } => {
                let owner = widget.resolved_id(&self.path).unwrap();
                if let Some(plan) = crate::widgets::menubar::geometry::plan_for_node(
                    self.taffy,
                    node,
                    owner,
                    self.widget_states,
                ) {
                    if let Some(scroll) = plan.scroll {
                        for control in scroll.controls {
                            // Disabled ends still consume pointer hits; action
                            // exposure separately checks the control's enabled flag.
                            if self.clip.is_none_or(|clip| {
                                rects_overlap(control.rect.with_offset(absolute), clip)
                            }) {
                                self.menubar_controls.insert(
                                    crate::widgets::menubar::scroll_id(owner, control.forward),
                                    self.active_owner,
                                );
                            }
                        }
                    }
                    for slot in &plan.slots {
                        let menu = &model.menus()[slot.index];
                        if menu.is_enabled()
                            && let Some(anchor) = slot.visible
                        {
                            self.capture_dropdown_at(
                                crate::widgets::menubar::menu_id(owner, menu.key()),
                                menu.entries(),
                                anchor.with_offset(absolute),
                                node,
                            );
                        }
                    }
                }
            }
            Widget::Breadcrumb { model, .. } => {
                use crate::widgets::breadcrumb::geometry::{
                    plan_for_node, target_entries, target_id,
                };
                if let Some(plan) = plan_for_node(self.taffy, node) {
                    let owner = widget.resolved_id(&self.path).unwrap();
                    for slot in &plan.slots {
                        if let Some(entries) = target_entries(model, &plan, slot.target) {
                            let mut anchor = slot.rect;
                            anchor.offset(absolute);
                            self.capture_dropdown_at(
                                target_id(owner, model, slot.target),
                                entries,
                                anchor,
                                node,
                            );
                        }
                    }
                }
            }
            Widget::ContextMenu { child, .. } | Widget::ContextMenuWith { child, .. } => {
                // A context menu has no visible trigger: ownership is independent
                // of its retained open flag and of the child's trigger geometry.
                self.context_menu_owners
                    .insert(widget.resolved_id(&self.path).unwrap(), self.active_owner);
                self.visit_first(child, node, absolute, 0);
            }
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                self.visit_children(children, node, absolute)
            }
            Widget::InteractiveVirtualListContent { .. }
            | Widget::InteractiveVirtualListContentWith { .. }
            | Widget::InteractiveVirtualGridContentWith { .. }
            | Widget::InteractiveCarouselViewWith { .. }
            | Widget::InteractiveVirtualGridContent { .. }
            | Widget::InteractiveCarouselView { .. }
                if self.search_context.is_some() || self.collect_dropdowns =>
            {
                self.visit_virtual_popups(widget, node, absolute, size)
            }
            Widget::ScrollView { child, .. } => {
                self.visit_scroll(widget, child, node, absolute, size)
            }
            Widget::TableOfContents { child, .. } => {
                self.visit_table_of_contents(widget, child, node, absolute)
            }
            Widget::Accordion {
                expanded, child, ..
            } => self.visit_accordion(*expanded, child, node, absolute),
            Widget::Modal { visible, child, .. } => {
                self.visit_modal(*visible, child, node, absolute, size)
            }
            Widget::Drawer {
                open: true,
                options,
                child,
                ..
            } => {
                if let Some(panel) =
                    crate::widget::drawer::DrawerPanel::get(self.taffy, node, absolute)
                {
                    let previous_clip = self.clip;
                    self.clip = intersect_optional(previous_clip, panel.body);
                    if self.clip.is_some_and(|clip| !clip.is_empty()) {
                        if options.modal {
                            self.visit_overlay_child(
                                child,
                                panel.content_node,
                                panel.body_origin(),
                                0,
                                1,
                            );
                        } else {
                            self.visit_child(child, panel.content_node, panel.body_origin(), 0);
                        }
                    }
                    self.clip = previous_clip;
                }
            }
            Widget::Dialog { visible, .. } => self.register_blocking_overlay(*visible, 1),
            Widget::Popover {
                anchor, content, ..
            } => self.visit_popover(widget, anchor, content, node, absolute),
            Widget::Container { child, .. }
            | Widget::PointerRegion { child, .. }
            | Widget::PointerRegionWith { child, .. }
            | Widget::Tooltip { child, .. }
            | Widget::TooltipWithKbd { child, .. }
            | Widget::ButtonContent { child, .. } => self.visit_first(child, node, absolute, 0),
            _ => {}
        }
    }

    fn node_frame(&self, node: NodeId, parent: Point) -> Option<(Point, (f32, f32))> {
        let layout = self.taffy.layout(node).ok()?;
        let absolute = Point::new(parent.x + layout.location.x, parent.y + layout.location.y);
        Some((absolute, (layout.size.width, layout.size.height)))
    }

    fn capture_select(
        &mut self,
        widget: &Widget<'entry, Msg>,
        options: &'entry [&'entry str],
        selected_index: usize,
        absolute: Point,
        size: (f32, f32),
    ) {
        let id = widget.resolved_id(&self.path).unwrap();
        let Some(state) = self.widget_states.get(&id).and_then(WidgetState::as_select) else {
            return;
        };
        let body = crate::layout::field::FieldInsets::for_widget(widget).body(size);
        let anchor = SkiaRect::from_xywh(
            absolute.x + body.left,
            absolute.y + body.top,
            body.width(),
            body.height(),
        );
        if !state.is_open || self.clip.is_some_and(|clip| !rects_overlap(anchor, clip)) {
            return;
        }
        self.overlays.push(SelectOverlay {
            id,
            options,
            selected_index,
            hovered_option: state.hovered_option,
            anchor,
            owner: self.active_owner,
        });
    }

    fn capture_dropdown_at(
        &mut self,
        id: u64,
        entries: &[DropdownMenuEntry<'entry, Msg>],
        anchor: SkiaRect,
        node: NodeId,
    ) {
        if self.clip.is_some_and(|clip| !rects_overlap(anchor, clip)) {
            return;
        }
        let visible_anchor = self
            .clip
            .map_or(anchor, |clip| intersect_rect(anchor, clip));
        let direction = crate::render::node_layout_direction(self.taffy, node);
        self.dropdown_triggers.push(DropdownTrigger {
            id,
            direction,
            anchor,
            visible_anchor,
            owner: self.active_owner,
        });
        let Some(WidgetState::DropdownMenu(state)) = self.widget_states.get(&id) else {
            return;
        };
        if !state.is_open() {
            return;
        }
        self.dropdowns.push(DropdownOverlay {
            id,
            direction,
            entries: crate::widgets::dropdown_menu::display_entries(entries),
            anchor,
            visible_anchor,
            state: state.clone(),
            owner: self.active_owner,
        });
    }

    fn visit_children(
        &mut self,
        children: &'widget [Widget<'entry, Msg>],
        node: NodeId,
        absolute: Point,
    ) {
        let Ok(nodes) = self.taffy.children(node) else {
            return;
        };
        for (index, child) in children.iter().enumerate() {
            if let Some(child_node) = nodes.get(index).copied() {
                self.visit_child(child, child_node, absolute, index);
            }
        }
    }

    fn visit_child(
        &mut self,
        child: &'widget Widget<'entry, Msg>,
        child_node: NodeId,
        parent: Point,
        path_index: usize,
    ) {
        self.path.push(path_index);
        self.visit(child, child_node, parent);
        self.path.pop();
    }

    fn visit_first(
        &mut self,
        child: &'widget Widget<'entry, Msg>,
        node: NodeId,
        parent: Point,
        path_index: usize,
    ) {
        let child_node = self
            .taffy
            .children(node)
            .ok()
            .and_then(|ids| ids.first().copied());
        if let Some(child_node) = child_node {
            self.visit_child(child, child_node, parent, path_index);
        }
    }

    fn visit_scroll(
        &mut self,
        widget: &Widget<'entry, Msg>,
        child: &'widget Widget<'entry, Msg>,
        node: NodeId,
        absolute: Point,
        size: (f32, f32),
    ) {
        let id = widget.resolved_id(&self.path).unwrap();
        let offset = self
            .widget_states
            .get(&id)
            .and_then(WidgetState::as_scroll)
            .map(|state| state.offset_y)
            .unwrap_or(0.0);
        let previous_clip = self.clip;
        let viewport = SkiaRect::from_xywh(absolute.x, absolute.y, size.0, size.1);
        self.clip = intersect_optional(previous_clip, viewport);
        self.visit_first(child, node, Point::new(absolute.x, absolute.y - offset), 0);
        self.clip = previous_clip;
    }

    fn visit_table_of_contents(
        &mut self,
        table: &Widget<'entry, Msg>,
        document: &'widget Widget<'entry, Msg>,
        node: NodeId,
        table_absolute: Point,
    ) {
        let Some(nodes) = layout_nodes(self.taffy, node) else {
            return;
        };
        let Ok(viewport) = self.taffy.layout(nodes.viewport) else {
            return;
        };
        let table_id = table.resolved_id(&self.path).unwrap();
        let offset_y = self
            .widget_states
            .get(&table_id)
            .and_then(WidgetState::as_scroll)
            .map(|state| state.offset_y)
            .unwrap_or(0.0);
        let viewport_absolute = Point::new(
            table_absolute.x + viewport.location.x,
            table_absolute.y + viewport.location.y,
        );
        let previous_clip = self.clip;
        self.clip = intersect_optional(
            previous_clip,
            SkiaRect::from_xywh(
                viewport_absolute.x,
                viewport_absolute.y,
                viewport.size.width,
                viewport.size.height,
            ),
        );
        self.visit_child(
            document,
            nodes.content,
            Point::new(viewport_absolute.x, viewport_absolute.y - offset_y),
            0,
        );
        self.clip = previous_clip;
    }

    fn visit_accordion(
        &mut self,
        expanded: bool,
        child: &'widget Widget<'entry, Msg>,
        node: NodeId,
        absolute: Point,
    ) {
        if !expanded {
            return;
        }
        // The child node's layout location already accounts for the Accordion header padding.
        self.visit_first(child, node, absolute, 0);
    }

    fn visit_modal(
        &mut self,
        visible: bool,
        child: &'widget Widget<'entry, Msg>,
        node: NodeId,
        absolute: Point,
        size: (f32, f32),
    ) {
        if !visible {
            return;
        }
        let child_node = self
            .taffy
            .children(node)
            .ok()
            .and_then(|ids| ids.first().copied());
        let Some(child_node) = child_node else {
            return;
        };
        let Ok(child_layout) = self.taffy.layout(child_node) else {
            return;
        };
        let card = modal_card_rect(child_layout.size.height, size);
        let parent = Point::new(absolute.x + card.left, absolute.y + card.top);
        self.visit_overlay_child(child, child_node, parent, 0, 1);
    }

    fn visit_popover(
        &mut self,
        widget: &Widget<'entry, Msg>,
        anchor: &'widget Widget<'entry, Msg>,
        content: &'widget Widget<'entry, Msg>,
        node: NodeId,
        absolute: Point,
    ) {
        let Ok(nodes) = self.taffy.children(node) else {
            return;
        };
        if let Some(anchor_node) = nodes.first().copied() {
            self.visit_child(anchor, anchor_node, absolute, 0);
        }
        let id = widget.resolved_id(&self.path).unwrap();
        let state = self
            .widget_states
            .get(&id)
            .and_then(WidgetState::as_popover)
            .cloned();
        if let Some(state) = state.filter(|state| state.is_open) {
            self.visit_popover_content(content, &nodes, &state);
        }
    }

    fn visit_popover_content(
        &mut self,
        content: &'widget Widget<'entry, Msg>,
        nodes: &[NodeId],
        state: &PopoverState,
    ) {
        let Some((popup_node, content_node)) = self.popover_nodes(nodes) else {
            return;
        };
        let Ok(layout) = self.taffy.layout(popup_node) else {
            return;
        };
        let anchor = SkiaRect::from_xywh(
            state.anchor_x,
            state.anchor_y,
            state.anchor_w,
            state.anchor_h,
        );
        let popup = popover_rect(
            anchor,
            (layout.size.width, layout.size.height),
            self.viewport,
        );
        let previous_clip = self.clip;
        self.clip = intersect_optional(previous_clip, popup);
        self.visit_overlay_child(
            content,
            content_node,
            Point::new(popup.left, popup.top),
            1,
            2,
        );
        self.clip = previous_clip;
    }

    fn popover_nodes(&self, nodes: &[NodeId]) -> Option<(NodeId, NodeId)> {
        let popup_node = nodes.get(1).copied()?;
        let content_node = self.taffy.children(popup_node).ok()?.first().copied()?;
        Some((popup_node, content_node))
    }

    fn visit_overlay_child(
        &mut self,
        child: &'widget Widget<'entry, Msg>,
        child_node: NodeId,
        parent: Point,
        path_index: usize,
        minimum_phase: u8,
    ) {
        let previous_owner = self.active_owner;
        self.active_owner = self.register_overlay(minimum_phase);
        self.visit_child(child, child_node, parent, path_index);
        self.active_owner = previous_owner;
    }

    fn register_blocking_overlay(&mut self, visible: bool, minimum_phase: u8) {
        if visible {
            self.register_overlay(minimum_phase);
        }
    }

    fn register_overlay(&mut self, minimum_phase: u8) -> OverlayOwner {
        self.next_order = self.next_order.saturating_add(1);
        let owner = OverlayOwner {
            phase: self.active_owner.phase.max(minimum_phase),
            order: self.next_order,
        };
        self.top_owner = self.top_owner.max(owner);
        owner
    }
}

fn rects_overlap(left: SkiaRect, right: SkiaRect) -> bool {
    left.left < right.right
        && left.right > right.left
        && left.top < right.bottom
        && left.bottom > right.top
}

fn intersect_optional(existing: Option<SkiaRect>, next: SkiaRect) -> Option<SkiaRect> {
    let Some(existing) = existing else {
        return Some(next);
    };
    Some(intersect_rect(existing, next))
}

fn intersect_rect(existing: SkiaRect, next: SkiaRect) -> SkiaRect {
    SkiaRect::new(
        existing.left.max(next.left),
        existing.top.max(next.top),
        existing.right.min(next.right),
        existing.bottom.min(next.bottom),
    )
}
