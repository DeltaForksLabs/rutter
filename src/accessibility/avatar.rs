// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::widgets::avatar::{counter_id, face_rect, member_id};

pub(super) fn collect<Msg>(
    builder: &mut AccessibilityBuilder<'_, '_>,
    widget: &Widget<'_, Msg>,
    node: Option<TaffyNodeId>,
    frame: LayoutFrame,
    path: &[usize],
) -> Vec<NodeId> {
    let owner = widget.resolved_id(path).unwrap();
    let Some(layout) = node.and_then(|node| builder.taffy.layout(node).ok()) else {
        return Vec::new();
    };
    let content = crate::render::avatar::content_rect(layout).with_offset(frame.origin);
    let direction = if node
        .and_then(|node| builder.taffy.style(node).ok())
        .is_some_and(|style| style.direction == taffy::Direction::Rtl)
    {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    };
    match widget {
        Widget::Avatar {
            avatar, entries, ..
        } => {
            let label = avatar.accessible_label();
            let bounds = face_rect(content, avatar.diameter());
            if let Some(entries) = entries {
                let start = builder.nodes.len();
                let children = super::dropdown_menu::collect_from_trigger(
                    builder,
                    owner,
                    &label,
                    entries,
                    LayoutFrame {
                        rect: access_rect(bounds),
                        ..frame
                    },
                );
                if !children.is_empty() {
                    if builder.live_cell_subtree {
                        builder.cell_portals.extend(
                            builder.nodes[start..]
                                .iter()
                                .map(|(id, _)| *id)
                                .filter(|id| id.0 != owner),
                        );
                    }
                    return children;
                }
                // Disabled/clipped triggers have no exposed runtime geometry,
                // but retain their user metadata without executable actions.
                push(builder, owner, Role::Button, &label, bounds, Vec::new());
                let trigger = &mut builder.nodes.last_mut().unwrap().1;
                trigger.set_has_popup(accesskit::HasPopup::Menu);
                trigger.set_expanded(false);
            } else {
                push(builder, owner, Role::Image, &label, bounds, Vec::new());
            }
        }
        Widget::AvatarGroup { group, .. } => {
            let context = group.context();
            let mut children = Vec::new();
            for (index, member) in group
                .members()
                .iter()
                .take(group.visible_count())
                .enumerate()
            {
                let id = member_id(owner, member.key());
                push(
                    builder,
                    id,
                    Role::Image,
                    &member.avatar().accessible_label(),
                    context.rect(index, content, direction),
                    Vec::new(),
                );
                children.push(access_node_id(id));
            }
            if group.shows_counter() {
                let id = counter_id(owner);
                push(
                    builder,
                    id,
                    Role::Label,
                    &format!("+{}", group.omitted_count()),
                    context.rect(group.visible_count(), content, direction),
                    Vec::new(),
                );
                children.push(access_node_id(id));
            }
            // Omitted names remain available even when the visual counter is off.
            let omitted = group
                .members()
                .iter()
                .skip(group.visible_count())
                .map(|member| member.avatar().accessible_label())
                .collect::<Vec<_>>()
                .join("; ");
            let mut label = group.label().to_owned();
            if !omitted.is_empty() {
                label.push_str(&format!(", +{}: {omitted}", group.omitted_count()));
            }
            push(builder, owner, Role::Group, &label, content, children);
        }
        _ => unreachable!(),
    }
    vec![access_node_id(owner)]
}

fn push(
    builder: &mut AccessibilityBuilder<'_, '_>,
    id: u64,
    role: Role,
    label: &str,
    bounds: SkiaRect,
    children: Vec<NodeId>,
) {
    let mut node = Node::new(role);
    node.set_label(label);
    node.set_bounds(access_rect(bounds));
    node.set_children(children);
    builder.nodes.push((access_node_id(id), node));
}
