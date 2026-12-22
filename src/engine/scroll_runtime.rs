//! Viewport geometry shared by retained popovers and focus reveal. Layout nodes
//! stay in document coordinates; this pass applies live scroll offsets without
//! rebuilding layout or changing widget paths.

use std::collections::{HashMap, HashSet};

use skia_safe::{Point, Rect};
use taffy::prelude::{NodeId, TaffyTree};

use super::widget_state::WidgetState;
use crate::i18n::LayoutDirection;
use crate::layout::overlay_card::{CardViewport, DialogCard, modal_scroll_id, modal_viewport};
use crate::layout::{RutterContext, SCROLLBAR_W, build_layout_tree, compute_layout_with_renderer};
use crate::render::RichTextRenderer;
use crate::render::hit_test::{
    interactive_carousel_card_rect, popover_rect, virtual_item_physical_size,
};
use crate::widget::{
    DialogAction, KeyedVirtualItems, Widget, pop_interactive_virtual_item_path,
    push_interactive_virtual_item_path,
};
use crate::widgets::carousel::geometry::carousel_item_frames;
use crate::widgets::tab_bar::{TabBarGeometry, viewport_id};
use crate::widgets::table_of_contents::layout_nodes;

#[cfg(test)]
thread_local! {
    static GEOMETRY_WORK: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

#[cfg(test)]
pub(super) fn geometry_work() -> (usize, usize) {
    GEOMETRY_WORK.with(std::cell::Cell::get)
}

#[derive(Debug, Default)]
pub(super) struct ViewportGeometry {
    pub pointer_regions: HashMap<u64, Rect>,
    pub drawers: Vec<DrawerFrame>,
    pub card_thumb_extents: HashMap<u64, f32>,
    pub sliders: HashMap<u64, Rect>,
    pub menubar_controls: HashMap<u64, Rect>,
    pub visible_menubars: HashSet<u64>,
    // Painting uses is_open. Keep logically open, clipped popovers separately so
    // they can reappear on scroll and still absorb outside clicks/Escape.
    pub hidden_popovers: HashSet<u64>,
    pub hidden_focus: HashSet<u64>,
    pub focused_input_rect: Option<Rect>,
    // Nearest live scroll ancestor; portaled branches do not bubble to the page.
    pub focused_scroll: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DrawerFrame {
    pub id: u64,
    pub host_node: NodeId,
    pub host: Rect,
    pub visible_host: Rect,
    pub panel: Rect,
    pub handle: Option<Rect>,
    pub modal: bool,
}

pub(super) fn reconcile<Msg>(
    widget: &Widget<'_, Msg>,
    layout: (&TaffyTree<RutterContext>, NodeId, &RichTextRenderer),
    states: &mut HashMap<u64, WidgetState>,
    geometry: &mut ViewportGeometry,
    viewport: (f32, f32),
    focus: Option<u64>,
    reveal: bool,
) -> Vec<u64> {
    #[cfg(test)]
    GEOMETRY_WORK.with(|work| {
        let (passes, layouts) = work.get();
        work.set((passes + 1, layouts));
    });
    let (taffy, root, renderer) = layout;
    // Collapsed/hidden layout branches may have no child nodes at all. Start
    // suppressed, then restore only popovers reached through visible geometry.
    for (&id, state) in states.iter_mut() {
        if let Some(popover) = state.as_popover_mut()
            && popover.is_open
        {
            geometry.hidden_popovers.insert(id);
            popover.set_open(false);
        }
    }
    let mut pass = GeometryPass {
        taffy,
        renderer,
        states,
        geometry,
        viewport,
        focus,
        reveal,
        disabled: false,
        path: Vec::new(),
        changed_scrolls: Vec::new(),
    };
    pass.geometry.hidden_focus.clear();
    pass.geometry.drawers.clear();
    pass.geometry.card_thumb_extents.clear();
    pass.geometry.pointer_regions.clear();
    pass.geometry.sliders.clear();
    pass.geometry.menubar_controls.clear();
    pass.geometry.visible_menubars.clear();
    pass.geometry.focused_input_rect = None;
    pass.geometry.focused_scroll = None;
    pass.visit(
        widget,
        root,
        Point::new(0.0, 0.0),
        Rect::from_xywh(0.0, 0.0, viewport.0, viewport.1),
        true,
    );
    let changed = pass.changed_scrolls;
    // Reveal is inside-out. Reconcile every anchor and input frame again after
    // the outermost ancestor moved, including siblings visited before the target.
    if !changed.is_empty() {
        reconcile(
            widget,
            (taffy, root, renderer),
            states,
            geometry,
            viewport,
            focus,
            false,
        );
    }
    changed
}

struct GeometryPass<'a> {
    taffy: &'a TaffyTree<RutterContext>,
    renderer: &'a RichTextRenderer,
    states: &'a mut HashMap<u64, WidgetState>,
    geometry: &'a mut ViewportGeometry,
    viewport: (f32, f32),
    focus: Option<u64>,
    reveal: bool,
    disabled: bool,
    path: Vec<usize>,
    changed_scrolls: Vec<u64>,
}

impl GeometryPass<'_> {
    fn tab_bar<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        node: NodeId,
        frame: Rect,
        visible: bool,
    ) -> Option<Rect> {
        let view = widget.tab_bar_view()?;
        let owner = widget.resolved_id(&self.path)?;
        let geometry = TabBarGeometry::new(
            (frame.width(), frame.height()),
            view.items.len(),
            view.options.orientation,
            crate::render::node_layout_direction(self.taffy, node),
        );
        let focused = view.items.iter().enumerate().find_map(|(index, item)| {
            let id = widget.tab_focus_id(&self.path, index)?;
            if !visible || item.disabled {
                self.geometry.hidden_focus.insert(id);
                return None;
            }
            (Some(id) == self.focus).then_some(index)
        });
        let active_changed = self
            .states
            .get_mut(&owner)
            .and_then(WidgetState::as_tab_mut)
            .is_some_and(|state| {
                let changed = state.active != view.active;
                state.set_active(view.active, geometry.item_extent());
                changed
            });
        if let Some(state) = self
            .states
            .get_mut(&viewport_id(owner))
            .and_then(WidgetState::as_scroll_mut)
        {
            let reveal = focused
                .filter(|_| self.reveal)
                .or_else(|| active_changed.then_some(view.active));
            geometry.sync_viewport(state, reveal);
        }
        // Reveal this bar through its scroll ancestors, independent of its
        // internally clipped items. All enabled tabs stay keyboard reachable.
        focused.map(|_| frame)
    }

    fn visit<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        node: NodeId,
        parent: Point,
        clip: Rect,
        visible: bool,
    ) -> Option<Rect> {
        let widget = widget.without_direction_provider();
        let layout = *self.taffy.layout(node).ok()?;
        let absolute = Point::new(parent.x + layout.location.x, parent.y + layout.location.y);
        let frame = Rect::from_xywh(
            absolute.x,
            absolute.y,
            layout.size.width,
            layout.size.height,
        );
        let mut target = self.capture_focus(widget, frame, clip, visible);
        match widget {
            Widget::Disabled { child } => {
                let disabled = std::mem::replace(&mut self.disabled, true);
                self.visit(child, node, parent, clip, false);
                self.disabled = disabled;
            }
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                let nodes = self.taffy.children(node).ok()?;
                for (index, (child, node)) in children.iter().zip(nodes).enumerate() {
                    target = self
                        .child(child, node, absolute, clip, visible, index)
                        .or(target);
                }
            }
            Widget::InteractiveVirtualListContent { .. }
            | Widget::InteractiveVirtualListContentWith { .. }
            | Widget::InteractiveVirtualGridContentWith { .. }
            | Widget::InteractiveCarouselViewWith { .. }
            | Widget::InteractiveVirtualGridContent { .. }
            | Widget::InteractiveCarouselView { .. } => {
                target = self
                    .virtual_collection(widget, node, frame, clip, visible)
                    .or(target);
            }
            Widget::ScrollView { child, .. } => {
                let id = widget.resolved_id(&self.path)?;
                let offset = self.offset(id);
                let child_node = self.first(node)?;
                let child_target = self.child(
                    child,
                    child_node,
                    Point::new(absolute.x, absolute.y - offset),
                    intersection(clip, frame),
                    visible,
                    0,
                );
                target = self.reveal_scroll(id, frame, child_target).or(target);
            }
            Widget::TableOfContents { child, .. } => {
                let nodes = layout_nodes(self.taffy, node)?;
                let viewport = self.taffy.layout(nodes.viewport).ok()?;
                let frame = Rect::from_xywh(
                    absolute.x + viewport.location.x,
                    absolute.y + viewport.location.y,
                    viewport.size.width,
                    viewport.size.height,
                );
                let id = widget.resolved_id(&self.path)?;
                let child_target = self.child(
                    child,
                    nodes.content,
                    Point::new(frame.left, frame.top - self.offset(id)),
                    intersection(clip, frame),
                    visible,
                    0,
                );
                target = self.reveal_scroll(id, frame, child_target).or(target);
            }
            Widget::Popover {
                anchor, content, ..
            } => {
                let nodes = self.taffy.children(node).ok()?;
                let anchor_node = *nodes.first()?;
                let anchor_layout = self.taffy.layout(anchor_node).ok()?;
                let anchor_frame = Rect::from_xywh(
                    absolute.x + anchor_layout.location.x,
                    absolute.y + anchor_layout.location.y,
                    anchor_layout.size.width,
                    anchor_layout.size.height,
                );
                let id = widget.resolved_id(&self.path)?;
                let was_hidden = self.geometry.hidden_popovers.remove(&id);
                let state = self
                    .states
                    .get_mut(&id)
                    .and_then(WidgetState::as_popover_mut)?;
                let open = !self.disabled && (state.is_open || was_hidden);
                state.set_anchor_rect(
                    anchor_frame.left,
                    anchor_frame.top,
                    anchor_frame.width(),
                    anchor_frame.height(),
                );
                let shown = open && visible && !intersection(clip, anchor_frame).is_empty();
                state.set_open(shown);
                if open && !shown {
                    self.geometry.hidden_popovers.insert(id);
                }
                target = self
                    .child(anchor, anchor_node, absolute, clip, visible, 0)
                    .or(target);
                if let Some(popup_node) = nodes.get(1).copied() {
                    let popup = self.taffy.layout(popup_node).ok()?;
                    let rect = popover_rect(
                        anchor_frame,
                        (popup.size.width, popup.size.height),
                        self.viewport,
                    );
                    if let Some(content_node) = self.first(popup_node) {
                        // Portaled content owns a new coordinate/scroll scope.
                        self.child(
                            content,
                            content_node,
                            Point::new(rect.left, rect.top),
                            rect,
                            shown,
                            1,
                        );
                    }
                }
            }
            Widget::Drawer {
                open: true,
                child,
                options,
                ..
            } => {
                use crate::widget::drawer::{DrawerPanel, handle_rect};
                let panel = DrawerPanel::get(self.taffy, node, absolute)?;
                let visible_host = intersection(clip, frame);
                let clipped_panel = intersection(visible_host, panel.rect);
                if visible && !visible_host.is_empty() {
                    self.geometry.drawers.push(DrawerFrame {
                        id: widget.resolved_id(&self.path)?,
                        host_node: node,
                        host: frame,
                        visible_host,
                        panel: clipped_panel,
                        handle: options.swipe_handle.then(|| {
                            intersection(clipped_panel, handle_rect(options.side, panel.rect))
                        }),
                        modal: options.modal,
                    });
                }
                let body_clip = intersection(clipped_panel, panel.body);
                self.child(
                    child,
                    panel.content_node,
                    panel.body_origin(),
                    body_clip,
                    visible && !body_clip.is_empty(),
                    0,
                );
            }
            Widget::Modal {
                visible: true,
                child,
                ..
            } => {
                let panel = modal_viewport(self.taffy, node, absolute)?;
                let owner = widget.resolved_id(&self.path)?;
                let id = modal_scroll_id(owner);
                self.sync_card_scroll(panel, id);
                let child_target = self.child(
                    child,
                    panel.document,
                    panel.document_origin(self.offset(id)),
                    intersection(clip, panel.rect),
                    visible,
                    0,
                );
                self.reveal_scroll(id, panel.rect, child_target);
                if visible && self.focus == Some(owner) {
                    self.geometry.focused_scroll = Some(id);
                }
                // Focus in a blocking card must not scroll the document below.
                return None;
            }
            Widget::Dialog { visible: true, .. } => {
                let card = DialogCard::get(self.taffy, node, absolute)?;
                let id = widget.resolved_id(&self.path)?;
                self.sync_card_scroll(card.body, id);
                if visible
                    && [DialogAction::Cancel, DialogAction::Confirm]
                        .iter()
                        .any(|action| {
                            widget.dialog_action_focus_id(&self.path, *action) == self.focus
                                && self.focus.is_some()
                        })
                {
                    self.geometry.focused_scroll = Some(id);
                }
                return None;
            }
            Widget::Accordion {
                child, expanded, ..
            } => {
                target = self
                    .child(
                        child,
                        self.first(node)?,
                        absolute,
                        clip,
                        visible && *expanded,
                        0,
                    )
                    .or(target);
            }
            Widget::Container { child, radius, .. } => {
                let clip = if *radius > 0.0 {
                    intersection(clip, frame)
                } else {
                    clip
                };
                target = self
                    .child(child, self.first(node)?, absolute, clip, visible, 0)
                    .or(target);
            }
            Widget::PointerRegion { child, .. } | Widget::PointerRegionWith { child, .. } => {
                if visible && widget.pointer_region_has_hover() {
                    self.geometry
                        .pointer_regions
                        .insert(widget.resolved_id(&self.path)?, intersection(clip, frame));
                }
                target = self
                    .child(child, self.first(node)?, absolute, clip, visible, 0)
                    .or(target);
            }
            Widget::Tooltip { child, .. }
            | Widget::TooltipWithKbd { child, .. }
            | Widget::ContextMenu { child, .. }
            | Widget::ContextMenuWith { child, .. } => {
                target = self
                    .child(child, self.first(node)?, absolute, clip, visible, 0)
                    .or(target);
            }
            Widget::TabBar { .. } | Widget::TabBarWith { .. } | Widget::TabBarConfigured { .. } => {
                target = self.tab_bar(widget, node, frame, visible).or(target);
            }
            Widget::Menubar { model, .. } => {
                let owner = widget.resolved_id(&self.path)?;
                let plan = crate::widgets::menubar::geometry::plan_for_node(
                    self.taffy,
                    node,
                    owner,
                    self.states,
                )?;
                if visible && let Some(scroll) = plan.scroll {
                    for control in scroll.controls {
                        let mut rect = control.rect.with_offset(absolute);
                        if rect.intersect(clip) && !rect.is_empty() {
                            self.geometry.menubar_controls.insert(
                                crate::widgets::menubar::scroll_id(owner, control.forward),
                                rect,
                            );
                        }
                    }
                }
                let bar_visible = visible && !intersection(frame, clip).is_empty();
                if bar_visible {
                    self.geometry.visible_menubars.insert(owner);
                }
                for slot in &plan.slots {
                    let id =
                        crate::widgets::menubar::menu_id(owner, model.menus()[slot.index].key());
                    if !visible {
                        self.geometry.hidden_focus.insert(id);
                    }
                    if visible && Some(id) == self.focus {
                        target = slot.visible.map(|rect| rect.with_offset(absolute));
                    }
                }
            }
            Widget::Breadcrumb { model, .. } => {
                use crate::widgets::breadcrumb::geometry::{plan_for_node, target_id};
                let owner = widget.resolved_id(&self.path)?;
                let plan = plan_for_node(self.taffy, node)?;
                for slot in &plan.slots {
                    let id = target_id(owner, model, slot.target);
                    if !visible {
                        self.geometry.hidden_focus.insert(id);
                    }
                    if visible && Some(id) == self.focus {
                        target = Some(slot.rect.with_offset(absolute));
                    }
                }
            }
            _ => {}
        }
        target
    }

    fn virtual_collection<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        node: NodeId,
        frame: Rect,
        clip: Rect,
        visible: bool,
    ) -> Option<Rect> {
        let id = widget.resolved_id(&self.path)?;
        let direction = match self.taffy.style(node).ok()?.direction {
            taffy::Direction::Ltr => LayoutDirection::Ltr,
            taffy::Direction::Rtl => LayoutDirection::Rtl,
        };
        let (items, frames): (_, Vec<_>) = match widget {
            Widget::InteractiveVirtualListContent {
                items, item_height, ..
            }
            | Widget::InteractiveVirtualListContentWith {
                items, item_height, ..
            } => {
                let state = self.states.get(&id)?.as_vlist()?;
                let (first, last) = state.visible_range(*item_height, items.len());
                let frames = (first..last)
                    .map(|index| {
                        (
                            index,
                            Rect::from_xywh(
                                frame.left,
                                frame.top + index as f32 * item_height - state.scroll_y,
                                (frame.width() - SCROLLBAR_W - 4.0).max(0.0),
                                *item_height,
                            ),
                        )
                    })
                    .collect();
                (items, frames)
            }
            Widget::InteractiveVirtualGridContent {
                items,
                item_height,
                columns,
                ..
            }
            | Widget::InteractiveVirtualGridContentWith {
                items,
                item_height,
                columns,
                ..
            } => {
                let state = self.states.get(&id)?.as_vgrid()?;
                let geometry = items.grid_geometry(*columns, *item_height);
                let frames = geometry
                    .visible_items(state.scroll_y, state.viewport_h)
                    .into_iter()
                    .map(|index| {
                        (
                            index,
                            geometry
                                .item_rect(index, frame.width(), state.scroll_y)
                                .with_offset((frame.left, frame.top)),
                        )
                    })
                    .collect();
                (items, frames)
            }
            Widget::InteractiveCarouselView { items, config, .. }
            | Widget::InteractiveCarouselViewWith { items, config, .. } => {
                let state = self.states.get(&id)?.as_carousel()?;
                let frames = carousel_item_frames(
                    config,
                    state.position,
                    frame.width(),
                    items.len(),
                    direction,
                )
                .into_iter()
                .map(|item| {
                    (
                        item.index,
                        interactive_carousel_card_rect(item, frame.height())
                            .with_offset((frame.left, frame.top)),
                    )
                })
                .collect();
                (items, frames)
            }
            _ => return None,
        };
        let clip = intersection(clip, frame);
        let mut target = None;
        for (index, frame) in frames {
            target = self
                .virtual_item(items, index, frame, clip, visible, direction)
                .or(target);
        }
        target
    }

    #[allow(clippy::too_many_arguments)]
    fn virtual_item<Msg>(
        &mut self,
        items: &KeyedVirtualItems<'_, Msg>,
        index: usize,
        frame: Rect,
        clip: Rect,
        visible: bool,
        direction: LayoutDirection,
    ) -> Option<Rect> {
        let key = items.key_at(index)?;
        let item = items.build_item(index)?;
        // Decorative leaves have no focus, live anchor, slider or pointer-region
        // geometry. Their text measurement belongs to layout/paint, not this pass.
        if matches!(
            item.without_direction_provider(),
            Widget::Text { .. } | Widget::RichText { .. } | Widget::Kbd { .. }
        ) {
            return None;
        }
        // Virtual children have no nodes in the retained tree. Rebuild the same
        // item-local layout used by painting, then apply its live viewport origin
        // and keyed identity scope; press-time track geometry is never reused.
        let mut taffy = TaffyTree::new();
        #[cfg(test)]
        GEOMETRY_WORK.with(|work| {
            let (passes, layouts) = work.get();
            work.set((passes, layouts + 1));
        });
        let root = build_layout_tree(&mut taffy, &item, direction);
        compute_layout_with_renderer(
            &mut taffy,
            root,
            virtual_item_physical_size((frame.width(), frame.height())),
            self.renderer,
        );
        push_interactive_virtual_item_path(&mut self.path, key);
        let mut pass = GeometryPass {
            taffy: &taffy,
            renderer: self.renderer,
            states: self.states,
            geometry: self.geometry,
            viewport: self.viewport,
            focus: self.focus,
            reveal: self.reveal,
            disabled: self.disabled,
            path: self.path.clone(),
            changed_scrolls: Vec::new(),
        };
        let clip = intersection(clip, frame);
        let target = pass.visit(
            &item,
            root,
            Point::new(frame.left, frame.top),
            clip,
            visible && !clip.is_empty(),
        );
        self.changed_scrolls.extend(pass.changed_scrolls);
        pop_interactive_virtual_item_path(&mut self.path);
        target.map(|target| intersection(target, clip))
    }

    fn capture_focus<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        frame: Rect,
        clip: Rect,
        visible: bool,
    ) -> Option<Rect> {
        let id = widget.keyboard_focus_id(&self.path)?;
        if visible
            && matches!(widget, Widget::Slider { .. } | Widget::SliderWith { .. })
            && !intersection(frame, clip).is_empty()
        {
            // Clipping gates capture, but must not shorten the value-mapping track.
            self.geometry.sliders.insert(id, frame);
        }
        if !visible {
            self.geometry.hidden_focus.insert(id);
            return None;
        }
        if Some(id) != self.focus {
            return None;
        }
        if matches!(widget, Widget::FileTree { .. })
            && let Some(state) = self.states.get(&id).and_then(WidgetState::as_file_tree)
            && let Some(index) = state.active_index
        {
            let top = frame.top + index as f32 * crate::file_tree::geometry::ROW_HEIGHT
                - state.scroll.offset_y;
            let row = Rect::from_xywh(
                frame.left,
                top,
                frame.width(),
                crate::file_tree::geometry::ROW_HEIGHT,
            );
            let visible_part = intersection(frame, row);
            if !visible_part.is_empty() {
                return Some(visible_part);
            }
        }
        if matches!(
            widget,
            Widget::TextInput { .. }
                | Widget::TextInputWith { .. }
                | Widget::TextInputWithKbd { .. }
                | Widget::TextArea { .. }
                | Widget::TextAreaWith { .. }
                | Widget::SearchBar { .. }
                | Widget::SearchBarWith { .. }
                | Widget::ComboBox { .. }
                | Widget::ComboBoxWith { .. }
        ) {
            let body = crate::layout::field::FieldInsets::for_widget(widget)
                .body((frame.width(), frame.height()));
            self.geometry.focused_input_rect = Some(body.with_offset((frame.left, frame.top)));
        }
        Some(frame)
    }

    fn first(&self, node: NodeId) -> Option<NodeId> {
        self.taffy.children(node).ok()?.first().copied()
    }

    fn child<Msg>(
        &mut self,
        widget: &Widget<'_, Msg>,
        node: NodeId,
        parent: Point,
        clip: Rect,
        visible: bool,
        index: usize,
    ) -> Option<Rect> {
        self.path.push(index);
        let target = self.visit(widget, node, parent, clip, visible);
        self.path.pop();
        target
    }

    fn offset(&self, id: u64) -> f32 {
        self.states
            .get(&id)
            .and_then(WidgetState::as_scroll)
            .map_or(0.0, |state| state.offset_y)
    }

    fn sync_card_scroll(&mut self, panel: CardViewport, id: u64) {
        if let Some(state) = self
            .states
            .get_mut(&id)
            .and_then(WidgetState::as_scroll_mut)
        {
            panel.sync_scroll(state);
            if let Some((_, height)) = panel.thumb(state) {
                self.geometry.card_thumb_extents.insert(id, height);
            }
        }
    }

    fn reveal_scroll(&mut self, id: u64, viewport: Rect, target: Option<Rect>) -> Option<Rect> {
        let mut target = target?;
        self.geometry.focused_scroll.get_or_insert(id);
        if self.reveal {
            let state = self
                .states
                .get_mut(&id)
                .and_then(WidgetState::as_scroll_mut)?;
            let delta = if target.top < viewport.top || target.height() > viewport.height() {
                target.top - viewport.top
            } else {
                (target.bottom - viewport.bottom).max(0.0)
            };
            let previous = state.offset_y;
            state.scroll_by(delta);
            let moved = state.offset_y - previous;
            if moved != 0.0 {
                self.changed_scrolls.push(id);
            }
            target.offset((0.0, -moved));
        }
        // Only the visible portion inside the inner viewport needs revealing
        // in an outer scroll ancestor (also handles oversized controls).
        Some(intersection(target, viewport))
    }
}

fn intersection(left: Rect, right: Rect) -> Rect {
    Rect::new(
        left.left.max(right.left),
        left.top.max(right.top),
        left.right.min(right.right),
        left.bottom.min(right.bottom),
    )
}
