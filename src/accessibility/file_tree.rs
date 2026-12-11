// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use accesskit::{Action, CustomAction, Node, NodeId, Role};

use super::{
    AccessibilityBuilder, LayoutFrame, access_node_id, access_rect, intersect_grid_header_rects,
};
use crate::engine::widget_state::WidgetState;
use crate::file_tree::{OPEN_ACTION_ID, geometry::Viewport};
use crate::widget::resolve_file_tree_row_id;
use crate::{FileTreeKind, FileTreeModel, FileTreeOptions};

pub(super) fn collect(
    builder: &mut AccessibilityBuilder<'_, '_>,
    owner: u64,
    model: &FileTreeModel,
    options: FileTreeOptions<'_>,
    frame: LayoutFrame,
) -> Vec<NodeId> {
    let state = builder
        .inputs
        .widget_states
        .get(&owner)
        .and_then(WidgetState::as_file_tree);
    let viewport = Viewport::new(
        (frame.rect.width() as f32, frame.rect.height() as f32),
        state.map_or(0.0, |state| state.scroll.offset_y),
        builder.inputs.direction,
        model.rows().len(),
    );
    let clip = intersect_grid_header_rects(
        builder.grid_header_clip,
        builder.grid_header_window_rect(frame.rect),
    );
    let mut children = vec![Vec::new(); model.rows().len()];
    let mut roots = Vec::new();
    for (index, &row) in model.rows().iter().enumerate() {
        let id = access_node_id(resolve_file_tree_row_id(owner, model.row_item(row).key()));
        if let Some(parent) = row.parent {
            children[parent].push(id);
        } else {
            roots.push(id);
        }
        let bounds = access_rect(viewport.row(index).with_offset(frame.origin));
        let bounds = intersect_grid_header_rects(clip, builder.grid_header_window_rect(bounds));
        let node = row_node(model, row, options, bounds);
        builder.nodes.push((id, node));
    }
    let row_start = builder.nodes.len() - children.len();
    for ((_, row), children) in builder.nodes[row_start..].iter_mut().zip(children) {
        if !children.is_empty() {
            row.set_children(children);
        }
    }
    let mut tree = Node::new(Role::Tree);
    tree.set_label(options.label);
    if roots.is_empty() {
        tree.set_description(options.empty_label);
    }
    tree.set_bounds(clip);
    tree.set_children(roots);
    tree.add_action(Action::Focus);
    if let Some(key) = state
        .and_then(|state| state.active)
        .filter(|&key| model.enabled_index(key).is_some())
    {
        tree.set_active_descendant(access_node_id(resolve_file_tree_row_id(owner, key)));
    }
    let id = access_node_id(owner);
    builder.nodes.push((id, tree));
    vec![id]
}

fn row_node(
    model: &FileTreeModel,
    row: crate::file_tree::FileTreeRow,
    options: FileTreeOptions<'_>,
    bounds: accesskit::Rect,
) -> Node {
    let item = model.row_item(row);
    let mut node = Node::new(Role::TreeItem);
    node.set_label(item.name());
    node.set_level(row.depth + 1);
    node.set_position_in_set(row.position);
    node.set_size_of_set(row.siblings);
    node.set_selected(options.selected == Some(item.key()));
    node.set_bounds(bounds);
    if item.kind() == FileTreeKind::Folder {
        node.set_expanded(item.is_expanded());
    }
    if !row.enabled {
        node.set_disabled();
        return node;
    }
    node.add_action(Action::Focus);
    node.add_action(Action::Click);
    node.add_action(Action::ScrollIntoView);
    if item.kind() == FileTreeKind::Folder {
        node.add_action(if item.is_expanded() {
            Action::Collapse
        } else {
            Action::Expand
        });
    } else {
        node.set_custom_actions(vec![CustomAction {
            id: OPEN_ACTION_ID,
            description: "Open".into(),
        }]);
    }
    node
}
