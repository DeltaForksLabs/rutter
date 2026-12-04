// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::widgets::menubar::{geometry::plan_for_node, menu_id};

pub(super) fn collect<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    widget: &Widget<'_, Msg>,
    model: &crate::MenubarModel<'_, Msg>,
    options: &crate::MenubarOptions<'_>,
    node: Option<taffy::NodeId>,
    frame: LayoutFrame,
    path: &[usize],
) -> Vec<NodeId> {
    let owner = widget.resolved_id(path).unwrap();
    let Some(plan) = node
        .and_then(|node| plan_for_node(builder.taffy, node, owner, builder.inputs.widget_states))
    else {
        return Vec::new();
    };
    let mut children = Vec::new();
    for slot in &plan.slots {
        let menu = &model.menus()[slot.index];
        let raw_id = menu_id(owner, menu.key());
        let rect = slot
            .visible
            .unwrap_or_else(|| skia_safe::Rect::from_xywh(plan.clip.left, plan.clip.top, 0.0, 0.0))
            .with_offset(frame.origin);
        let bounds = intersect_grid_header_rects(
            builder.grid_header_clip,
            builder.grid_header_window_rect(access_rect(rect)),
        );
        let start = builder.nodes.len();
        let menu_nodes = if menu.is_enabled() {
            super::dropdown_menu::collect_from_trigger(
                builder,
                raw_id,
                menu.label(),
                menu.entries(),
                LayoutFrame {
                    rect: access_rect(rect),
                    ..frame
                },
            )
        } else {
            Vec::new()
        };
        if let Some((_, trigger)) = builder.nodes[start..]
            .iter_mut()
            .find(|(id, _)| id.0 == raw_id)
        {
            trigger.set_role(Role::MenuItem);
        } else {
            let mut trigger = Node::new(Role::MenuItem);
            trigger.set_label(menu.label());
            trigger.set_bounds(bounds);
            trigger.set_has_popup(accesskit::HasPopup::Menu);
            trigger.set_expanded(false);
            if menu.is_enabled() {
                trigger.add_action(Action::Focus);
            } else {
                trigger.set_disabled();
            }
            builder.nodes.push((access_node_id(raw_id), trigger));
        }
        if builder.live_cell_subtree {
            builder.cell_portals.extend(
                builder.nodes[start..]
                    .iter()
                    .map(|(id, _)| *id)
                    .filter(|id| id.0 != raw_id),
            );
        }
        children.push(access_node_id(raw_id));
        children.extend(menu_nodes.into_iter().filter(|id| id.0 != raw_id));
    }
    if let Some(scroll) = plan.scroll {
        for control in scroll.controls {
            let bounds = intersect_grid_header_rects(
                builder.grid_header_clip,
                builder
                    .grid_header_window_rect(access_rect(control.rect.with_offset(frame.origin))),
            );
            if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
                continue;
            }
            let mut button = Node::new(Role::Button);
            button.set_label(if control.forward {
                "Scroll menus forward"
            } else {
                "Scroll menus backward"
            });
            button.set_bounds(bounds);
            let id = access_node_id(crate::widgets::menubar::scroll_id(owner, control.forward));
            if control.enabled && builder.menubar_controls.contains(&id.0) {
                button.add_action(Action::Click);
            } else {
                button.set_disabled();
            }
            builder.nodes.push((id, button));
            if control.forward {
                children.push(id);
            } else {
                children.insert(0, id);
            }
        }
    }
    let mut bar = Node::new(Role::MenuBar);
    bar.set_label(options.label);
    bar.set_bounds(intersect_grid_header_rects(
        builder.grid_header_clip,
        builder.grid_header_window_rect(frame.rect),
    ));
    bar.set_orientation(accesskit::Orientation::Horizontal);
    bar.set_children(children);
    let id = access_node_id(owner);
    builder.nodes.push((id, bar));
    vec![id]
}
