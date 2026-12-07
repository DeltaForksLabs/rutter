// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use accesskit::{Action, Node, NodeId, Orientation, Rect, Role};

use super::{AccessibilityBuilder, LayoutFrame, access_node_id, frame_height, frame_width};
use crate::TabOrientation;
use crate::widget::Widget;
use crate::widgets::tab_bar::{TabBarGeometry, viewport_offset};

pub(super) fn collect<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    widget: &Widget<'_, Msg>,
    frame: LayoutFrame,
    path: &[usize],
) -> Vec<NodeId> {
    let owner = widget.resolved_id(path).unwrap();
    let id = access_node_id(owner);
    let view = widget.tab_bar_view().unwrap();
    let mut children = Vec::with_capacity(view.items.len());
    // Use the same ancestor viewport and window-space offset tracked for
    // other clipped controls, including tabs nested inside ScrollViews.
    let strip = builder.grid_header_window_rect(frame.rect);
    let clip = clip_to(strip, builder.grid_header_clip);
    let geometry = TabBarGeometry::new(
        (frame_width(frame.rect), frame_height(frame.rect)),
        view.items.len(),
        view.options.orientation,
        builder.inputs.direction,
    );
    let offset = viewport_offset(builder.inputs.widget_states, owner);
    for (index, item) in view.items.iter().enumerate() {
        let tab_id = access_node_id(widget.tab_focus_id(path, index).unwrap());
        let mut tab = Node::new(Role::Tab);
        tab.set_label(item.label);
        tab.set_selected(index == view.active);
        // Retain offscreen nodes for navigation, but never expose bounds in
        // neighboring controls. Focusing an offscreen node reveals it.
        let rect = geometry.rect(index, offset);
        let bounds = Rect::new(
            strip.x0 + f64::from(rect.left),
            strip.y0 + f64::from(rect.top),
            strip.x0 + f64::from(rect.right),
            strip.y0 + f64::from(rect.bottom),
        );
        tab.set_bounds(clip_to(bounds, clip));
        if item.disabled {
            tab.set_disabled();
        } else {
            tab.add_action(Action::Focus);
            tab.add_action(Action::Click);
        }
        children.push(tab_id);
        builder.nodes.push((tab_id, tab));
    }
    let mut list = Node::new(Role::TabList);
    list.set_bounds(clip);
    list.set_orientation(match view.options.orientation {
        TabOrientation::Horizontal => Orientation::Horizontal,
        TabOrientation::Vertical => Orientation::Vertical,
    });
    list.set_children(children);
    builder.nodes.push((id, list));
    vec![id]
}

fn clip_to(rect: Rect, clip: Rect) -> Rect {
    Rect::new(
        rect.x0.clamp(clip.x0, clip.x1),
        rect.y0.clamp(clip.y0, clip.y1),
        rect.x1.clamp(clip.x0, clip.x1),
        rect.y1.clamp(clip.y0, clip.y1),
    )
}
