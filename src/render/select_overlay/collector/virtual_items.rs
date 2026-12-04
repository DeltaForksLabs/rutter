//! Popups portal out of visible keyed items into the actual window viewport.
use super::{SelectOverlayCollector, intersect_optional, rects_overlap};
use crate::layout::{build_layout_tree, compute_layout_with_renderer};
use crate::render::RichTextRenderer;
use crate::render::hit_test::virtual_item_physical_size;
use crate::widget::{KeyedVirtualItems, Widget, push_interactive_virtual_item_path};
use skia_safe::{Point, Rect};
use taffy::prelude::{NodeId, TaffyTree};

impl<'tree, 'widget, 'entry: 'widget, Msg> SelectOverlayCollector<'tree, 'widget, 'entry, Msg> {
    pub(super) fn visit_virtual_popups(
        &mut self,
        widget: &Widget<'entry, Msg>,
        node: NodeId,
        absolute: Point,
        size: (f32, f32),
    ) {
        let id = widget.resolved_id(&self.path).unwrap();
        let direction = crate::render::node_layout_direction(self.taffy, node);
        let frame = Rect::from_xywh(absolute.x, absolute.y, size.0, size.1);
        let clip = intersect_optional(self.clip, frame);
        if clip.is_some_and(|clip| clip.is_empty()) {
            return;
        }
        let Some((items, frames)) = crate::render::virtual_items::visible_item_frames(
            widget,
            id,
            size,
            self.widget_states,
            direction,
        ) else {
            return;
        };
        let resources = self
            .search_resources
            .expect("virtual popup traversal has operation resources");
        for (index, frame) in frames {
            let frame = frame.with_offset(absolute);
            if clip.is_none_or(|clip| rects_overlap(frame, clip)) {
                self.visit_virtual_popup_item(
                    items,
                    index,
                    frame,
                    clip,
                    direction,
                    resources.renderer(),
                );
            }
        }
    }

    fn visit_virtual_popup_item(
        &mut self,
        items: &KeyedVirtualItems<'entry, Msg>,
        index: usize,
        frame: Rect,
        clip: Option<Rect>,
        direction: crate::LayoutDirection,
        renderer: &RichTextRenderer,
    ) {
        let Some(key) = items.key_at(index) else {
            return;
        };
        let Some(item) = items.build_item(index) else {
            return;
        };
        let mut tree = TaffyTree::new();
        let root = build_layout_tree(&mut tree, &item, direction);
        compute_layout_with_renderer(
            &mut tree,
            root,
            virtual_item_physical_size((frame.width(), frame.height())),
            renderer,
        );
        // Reconstructed widgets/trees are temporary. Popup display structure owns
        // its entries and borrows only application strings, never item callbacks.
        // Keep global ownership/order so a local blocker cannot expose a popup
        // behind a later full-tree modal/popover (or create a second root owner).
        let mut child = SelectOverlayCollector::new(&tree, self.widget_states, self.viewport);
        child.search_context = self.search_context;
        child.search_resources = self.search_resources;
        child.collect_dropdowns = self.collect_dropdowns;
        child.path = self.path.clone();
        push_interactive_virtual_item_path(&mut child.path, key);
        child.clip = intersect_optional(clip, frame);
        child.active_owner = self.active_owner;
        child.top_owner = self.top_owner;
        child.next_order = self.next_order;
        child.visit(&item, root, Point::new(frame.left, frame.top));
        self.top_owner = child.top_owner;
        self.next_order = child.next_order;
        self.searches.append(&mut child.searches);
        self.dropdowns.append(&mut child.dropdowns);
        self.dropdown_triggers.append(&mut child.dropdown_triggers);
        self.menubar_controls.extend(child.menubar_controls);
    }
}
