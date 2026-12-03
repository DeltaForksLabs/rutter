// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{
    AccessibilityBuilder, LayoutFrame, access_node_id, access_rect, intersect_grid_header_rects,
};
use crate::widgets::breadcrumb::geometry::{
    BreadcrumbTarget, plan_for_node, target_entries, target_id,
};
use crate::{BreadcrumbModel, BreadcrumbOptions, Widget};
use accesskit::{Action, AriaCurrent, Node, NodeId, Role};

pub(super) fn collect<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    widget: &Widget<'_, Msg>,
    model: &BreadcrumbModel<'_, Msg>,
    options: &BreadcrumbOptions<'_>,
    node: Option<taffy::prelude::NodeId>,
    frame: LayoutFrame,
    path: &[usize],
) -> Vec<NodeId> {
    let Some(plan) = node.and_then(|node| plan_for_node(builder.taffy, node)) else {
        return Vec::new();
    };
    let owner = widget.resolved_id(path).unwrap();
    let mut children = Vec::new();
    for slot in &plan.slots {
        let raw_id = target_id(owner, model, slot.target);
        let bounds = slot.rect.with_offset(frame.origin);
        let visible_bounds = intersect_grid_header_rects(
            builder.grid_header_clip,
            builder.grid_header_window_rect(access_rect(bounds)),
        );
        if let Some(entries) = target_entries(model, &plan, slot.target) {
            let label = match slot.target {
                BreadcrumbTarget::Item(index) => model.items()[index].label(),
                BreadcrumbTarget::Overflow => options.overflow_label,
            };
            let start = builder.nodes.len();
            let menu_nodes = super::dropdown_menu::collect_from_trigger(
                builder,
                raw_id,
                label,
                entries,
                LayoutFrame {
                    rect: access_rect(bounds),
                    ..frame
                },
            );
            if builder.live_cell_subtree {
                builder.cell_portals.extend(
                    builder.nodes[start..]
                        .iter()
                        .map(|(id, _)| *id)
                        .filter(|id| id.0 != raw_id),
                );
            }
            if menu_nodes.is_empty() {
                // Disabled wrappers intentionally omit live dropdown geometry,
                // but their labels must remain in the navigation subtree.
                let mut trigger = Node::new(Role::Button);
                trigger.set_label(label);
                trigger.set_bounds(visible_bounds);
                trigger.set_has_popup(accesskit::HasPopup::Menu);
                trigger.set_expanded(false);
                let id = access_node_id(raw_id);
                builder.nodes.push((id, trigger));
                children.push(id);
            } else {
                children.extend(menu_nodes);
            }
            continue;
        }
        let BreadcrumbTarget::Item(index) = slot.target else {
            continue;
        };
        let item = &model.items()[index];
        let mut leaf = Node::new(if item.is_current() {
            Role::Label
        } else {
            Role::Link
        });
        leaf.set_label(item.label());
        leaf.set_bounds(visible_bounds);
        if item.is_current() {
            leaf.set_aria_current(AriaCurrent::Page);
        } else if item.interactive() {
            leaf.add_action(Action::Focus);
            leaf.add_action(Action::Click);
        } else {
            leaf.set_disabled();
        }
        let id = access_node_id(raw_id);
        builder.nodes.push((id, leaf));
        children.push(id);
    }
    let id = access_node_id(owner);
    let mut navigation = Node::new(Role::Navigation);
    navigation.set_label(options.label);
    navigation.set_bounds(intersect_grid_header_rects(
        builder.grid_header_clip,
        builder.grid_header_window_rect(frame.rect),
    ));
    navigation.set_children(children);
    builder.nodes.push((id, navigation));
    vec![id]
}
