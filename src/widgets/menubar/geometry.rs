// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::MenubarState;
use crate::{
    MenubarModel, engine::widget_state::WidgetState, i18n::LayoutDirection, layout::RutterContext,
    render::RichTextRenderer, spacing,
};
use skia_safe::Rect;
use std::collections::HashMap;
use taffy::prelude::{NodeId, TaffyTree};

/// Intrinsic metrics shared by layout, painting, hit testing and popup anchors.
#[derive(Debug, Clone)]
pub struct MenubarContext {
    labels: Vec<(u64, String, bool)>,
    widths: Vec<f32>,
    pub(crate) height: f32,
    direction: LayoutDirection,
}
impl PartialEq for MenubarContext {
    fn eq(&self, other: &Self) -> bool {
        // Intrinsic metrics are derived. Retain them across unchanged publications.
        self.labels == other.labels
    }
}
pub(crate) struct MenubarSlot {
    pub index: usize,
    pub start: f32,
    pub end: f32,
    pub rect: Rect,
    pub visible: Option<Rect>,
}
pub(crate) struct MenubarPlan {
    pub slots: Vec<MenubarSlot>,
    pub clip: Rect,
    pub active: Option<u64>,
    pub offset: f32,
    pub scroll: Option<MenubarScroll>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MenubarScrollControl {
    pub rect: Rect,
    pub forward: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MenubarScroll {
    pub controls: [MenubarScrollControl; 2],
    pub max_offset: f32,
    pub page_width: f32,
}

impl MenubarContext {
    pub(crate) fn new<Msg>(model: &MenubarModel<'_, Msg>) -> Self {
        Self {
            labels: model
                .menus()
                .iter()
                .map(|menu| (menu.key(), menu.label().to_owned(), menu.is_enabled()))
                .collect(),
            widths: Vec::new(),
            height: 32.0,
            direction: LayoutDirection::Ltr,
        }
    }
    pub(crate) fn measure(&mut self, renderer: &RichTextRenderer, direction: LayoutDirection) {
        if self.widths.len() == self.labels.len() && self.direction == direction {
            return;
        }
        self.direction = direction;
        self.height = 32.0;
        self.widths = self
            .labels
            .iter()
            .map(|(_, label, _)| {
                let metrics = renderer.measure_single_line(label, 14.0, direction);
                self.height = self.height.max(metrics.height + 2.0 * spacing::XS);
                (metrics.width + 2.0 * spacing::SM).max(32.0)
            })
            .collect();
    }
    pub(crate) fn preferred_width(&self) -> f32 {
        self.widths.iter().sum()
    }
    fn geometry(&self) -> Vec<(u64, f32, bool)> {
        self.labels
            .iter()
            .zip(&self.widths)
            .map(|((key, _, enabled), width)| (*key, *width, *enabled))
            .collect()
    }

    fn plan(&self, width: f32, height: f32, state: &MenubarState) -> MenubarPlan {
        let width = width.max(0.0);
        let height = height.min(self.height).max(0.0);
        let overflowing = self.preferred_width() > width;
        // Compact 24px controls reserve real row space; even an 80px bar retains
        // a 32px trigger viewport. Smaller allocations divide the available row.
        let inset = if overflowing {
            24.0_f32.min(width / 3.0)
        } else {
            0.0
        };
        let page_width = (width - 2.0 * inset).max(0.0);
        let clip = Rect::from_xywh(inset, 0.0, page_width, height);
        let selected = state
            .active
            .and_then(|key| {
                self.labels
                    .iter()
                    .position(|(candidate, _, enabled)| *candidate == key && *enabled)
            })
            .or_else(|| self.labels.iter().position(|(_, _, enabled)| *enabled));
        let active = selected.map(|index| self.labels[index].0);
        let max_offset = (self.preferred_width() - page_width).max(0.0);
        let mut offset = state.offset.clamp(0.0, max_offset);
        if let Some(selected) = selected
            && (state.reveal
                || state.active != active
                || state.geometry != self.geometry()
                || state.viewport_width != width)
        {
            let end: f32 = self.widths.iter().take(selected + 1).sum();
            let start = end - self.widths[selected];
            // Oversized labels reveal their logical beginning; smaller targets
            // move only enough to become fully visible.
            if start < offset || end - start >= page_width {
                offset = start;
            } else if end > offset + page_width {
                offset = end - page_width;
            }
            offset = offset.clamp(0.0, max_offset);
        }
        let scroll = (overflowing && width > 0.0 && height > 0.0).then(|| MenubarScroll {
            controls: [false, true].map(|forward| {
                let at_right = forward == (self.direction == LayoutDirection::Ltr);
                MenubarScrollControl {
                    rect: Rect::from_xywh(
                        if at_right { width - inset } else { 0.0 },
                        0.0,
                        inset,
                        height,
                    ),
                    forward,
                    enabled: if forward {
                        offset < max_offset
                    } else {
                        offset > 0.0
                    },
                }
            }),
            max_offset,
            page_width,
        });
        let mut x = 0.0;
        let slots = self
            .widths
            .iter()
            .enumerate()
            .map(|(index, natural)| {
                let start = x;
                let mut rect = Rect::from_xywh(inset + x - offset, 0.0, *natural, self.height);
                x += natural;
                if self.direction == LayoutDirection::Rtl {
                    rect = Rect::from_ltrb(
                        width - rect.right,
                        rect.top,
                        width - rect.left,
                        rect.bottom,
                    );
                }
                let mut visible = rect;
                let visible = (visible.intersect(clip) && !visible.is_empty()).then_some(visible);
                MenubarSlot {
                    index,
                    start,
                    end: x,
                    rect,
                    visible,
                }
            })
            .collect();
        MenubarPlan {
            slots,
            clip,
            active,
            offset,
            scroll,
        }
    }
}

pub(crate) fn plan_for_node(
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    owner: u64,
    states: &HashMap<u64, WidgetState>,
) -> Option<MenubarPlan> {
    let layout = taffy.layout(node).ok()?;
    let RutterContext::Menubar(context) = taffy.get_node_context(node)? else {
        return None;
    };
    let default_state = MenubarState::default();
    let state = match states.get(&owner) {
        Some(WidgetState::Menubar(state)) => state,
        _ => &default_state,
    };
    let mut plan = context.plan(
        layout.content_box_width(),
        layout.content_box_height(),
        state,
    );
    let offset = (
        layout.padding.left + layout.border.left,
        layout.padding.top + layout.border.top,
    );
    plan.clip.offset(offset);
    if let Some(scroll) = &mut plan.scroll {
        for control in &mut scroll.controls {
            control.rect.offset(offset);
        }
    }
    for slot in &mut plan.slots {
        slot.rect.offset(offset);
        if let Some(visible) = &mut slot.visible {
            visible.offset(offset);
        }
    }
    // Unlike horizontal scroll overflow, a fixed local height of zero cannot be
    // revealed by keyboard or ancestor scroll and must publish no targets.
    if plan.clip.is_empty() {
        plan.slots.clear();
    }
    Some(plan)
}

/// Normalize retained selection/scroll before any geometry consumers publish it.
pub(crate) fn reconcile_for_node(
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    owner: u64,
    states: &mut HashMap<u64, WidgetState>,
) {
    let Some(plan) = plan_for_node(taffy, node, owner, states) else {
        return;
    };
    let Some(RutterContext::Menubar(context)) = taffy.get_node_context(node) else {
        return;
    };
    let state = states
        .entry(owner)
        .or_insert_with(|| WidgetState::Menubar(Default::default()));
    if let WidgetState::Menubar(state) = state {
        state.active = plan.active;
        state.offset = plan.offset;
        state.reveal = false;
        state.geometry = context.geometry();
        state.viewport_width = taffy
            .layout(node)
            .map_or(0.0, |layout| layout.content_box_width());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MenubarMenu;
    #[test]
    fn menubar_geometry_keeps_natural_targets_single_row_and_reveals_rtl_logical_selection() {
        let model = MenubarModel::<()>::new(vec![
            MenubarMenu::new(1, "File", vec![]),
            MenubarMenu::new(2, "Long localized menu title / القائمة", vec![]),
            MenubarMenu::new(3, "Help", vec![]),
        ])
        .unwrap();
        let renderer = RichTextRenderer::default();
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            let mut context = MenubarContext::new(&model);
            context.measure(&renderer, direction);
            for width in [80.0, 320.0, 800.0] {
                for active in [1, 2, 3] {
                    let plan = context.plan(
                        width,
                        32.0,
                        &MenubarState {
                            active: Some(active),
                            ..Default::default()
                        },
                    );
                    assert_eq!(plan.slots.len(), 3);
                    for slot in &plan.slots {
                        assert!(slot.rect.width() >= 32.0 && slot.rect.height() >= 32.0);
                        assert_eq!(slot.rect.top, 0.0);
                        if let Some(rect) = slot.visible {
                            assert!(rect.left >= 0.0 && rect.right <= width && rect.height() > 0.0);
                        }
                    }
                    let rect = plan.slots[(active - 1) as usize].visible.unwrap();
                    assert!(rect.width() >= 32.0_f32.min(width));
                    for pair in plan.slots.windows(2) {
                        assert!(if direction == LayoutDirection::Ltr {
                            (pair[0].rect.right - pair[1].rect.left).abs() <= 1.0
                        } else {
                            (pair[1].rect.right - pair[0].rect.left).abs() <= 1.0
                        });
                    }
                }
            }
        }
    }
}
