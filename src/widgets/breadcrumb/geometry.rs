// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{BreadcrumbModel, BreadcrumbOptions, BreadcrumbSeparator};
use crate::{i18n::LayoutDirection, layout::RutterContext, render::RichTextRenderer, spacing};
use skia_safe::Rect;
use taffy::prelude::{NodeId, TaffyTree};

const TARGET_HEIGHT: f32 = 32.0;
const MIN_TARGET_WIDTH: f32 = 32.0;
const TEXT_INSET: f32 = spacing::XS;
pub(crate) const GROUP_MARK_WIDTH: f32 = 16.0;

/// Intrinsic breadcrumb input retained by the layout tree. Derived metrics are
/// prepared before Taffy measurement, including explicitly sized leaves.
#[derive(Debug, Clone)]
pub struct BreadcrumbContext {
    labels: Vec<(String, bool)>,
    separator: Option<(String, Option<String>)>,
    font_size: f32,
    widths: Vec<f32>,
    separator_width: f32,
    height: f32,
    direction: LayoutDirection,
}

impl PartialEq for BreadcrumbContext {
    fn eq(&self, other: &Self) -> bool {
        // Cached intrinsic metrics are derived, not part of the model identity.
        self.labels == other.labels
            && self.separator == other.separator
            && self.font_size == other.font_size
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BreadcrumbTarget {
    Item(usize),
    Overflow,
}

#[derive(Debug, Clone)]
pub(crate) struct BreadcrumbSlot {
    pub target: BreadcrumbTarget,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub(crate) struct BreadcrumbPlan {
    pub slots: Vec<BreadcrumbSlot>,
    pub separators: Vec<Rect>,
    pub hidden: std::ops::Range<usize>,
    pub height: f32,
}

impl BreadcrumbContext {
    pub(crate) fn new<Msg>(
        model: &BreadcrumbModel<'_, Msg>,
        options: &BreadcrumbOptions<'_>,
    ) -> Self {
        Self {
            labels: model
                .items()
                .iter()
                .map(|item| (item.label().to_owned(), item.entries().is_some()))
                .collect(),
            separator: match options.separator {
                BreadcrumbSeparator::Chevron => None,
                BreadcrumbSeparator::Text { text, rtl_text } => {
                    Some((text.to_owned(), rtl_text.map(str::to_owned)))
                }
            },
            font_size: options.font_size(),
            widths: Vec::new(),
            separator_width: 0.0,
            height: TARGET_HEIGHT,
            direction: LayoutDirection::Ltr,
        }
    }

    pub(crate) fn measure(&mut self, renderer: &RichTextRenderer, direction: LayoutDirection) {
        if self.widths.len() == self.labels.len() && self.direction == direction {
            return;
        }
        self.direction = direction;
        self.height = TARGET_HEIGHT;
        self.widths = self
            .labels
            .iter()
            .map(|(label, group)| {
                let metrics = renderer.measure_single_line(label, self.font_size, direction);
                self.height = self.height.max(metrics.height + 2.0 * TEXT_INSET);
                (metrics.width + 2.0 * TEXT_INSET + if *group { GROUP_MARK_WIDTH } else { 0.0 })
                    .max(MIN_TARGET_WIDTH)
            })
            .collect();
        self.separator_width = match &self.separator {
            None => 8.0,
            Some((text, rtl)) => {
                renderer
                    .measure_single_line(
                        if direction == LayoutDirection::Rtl {
                            rtl.as_deref().unwrap_or(text)
                        } else {
                            text
                        },
                        self.font_size,
                        direction,
                    )
                    .width
            }
        };
    }

    pub(crate) fn preferred_width(&self) -> f32 {
        self.widths.iter().sum::<f32>()
            + self.join_width() * self.widths.len().saturating_sub(1) as f32
    }

    fn join_width(&self) -> f32 {
        self.separator_width + 2.0 * spacing::XS
    }

    pub(crate) fn plan(&self, width: f32) -> BreadcrumbPlan {
        let width = width.max(0.0);
        let count = self.labels.len();
        let mut hidden_end = 1;
        let mut targets: Vec<_> = (0..count).map(BreadcrumbTarget::Item).collect();
        while count > 2 && self.total_width(&targets) > width && hidden_end < count - 1 {
            hidden_end += 1;
            targets = vec![BreadcrumbTarget::Item(0), BreadcrumbTarget::Overflow];
            targets.extend((hidden_end..count).map(BreadcrumbTarget::Item));
        }
        let stacked = width
            < MIN_TARGET_WIDTH * targets.len() as f32
                + self.join_width() * targets.len().saturating_sub(1) as f32;
        let mut plan = BreadcrumbPlan {
            slots: Vec::new(),
            separators: Vec::new(),
            hidden: 1..hidden_end,
            height: self.height,
        };
        if stacked {
            for (index, target) in targets.into_iter().enumerate() {
                plan.slots.push(BreadcrumbSlot {
                    target,
                    rect: Rect::from_xywh(
                        0.0,
                        index as f32 * (self.height + spacing::XS),
                        width,
                        self.height,
                    ),
                });
            }
            plan.height = plan.slots.len() as f32 * (self.height + spacing::XS) - spacing::XS;
            return plan;
        }
        let available =
            (width - self.join_width() * targets.len().saturating_sub(1) as f32).max(0.0);
        let widths = fit_widths(
            &targets
                .iter()
                .map(|target| self.target_width(*target))
                .collect::<Vec<_>>(),
            available,
        );
        let mut x = 0.0;
        for (index, (target, slot_width)) in targets.into_iter().zip(widths).enumerate() {
            if index > 0 {
                plan.separators.push(Rect::from_xywh(
                    x + spacing::XS,
                    0.0,
                    self.separator_width,
                    self.height,
                ));
                x += self.join_width();
            }
            plan.slots.push(BreadcrumbSlot {
                target,
                rect: Rect::from_xywh(x, 0.0, slot_width, self.height),
            });
            x += slot_width;
        }
        if self.direction == LayoutDirection::Rtl {
            for rect in plan
                .slots
                .iter_mut()
                .map(|slot| &mut slot.rect)
                .chain(plan.separators.iter_mut())
            {
                let left = width - rect.right;
                rect.right = width - rect.left;
                rect.left = left;
            }
        }
        plan
    }

    fn target_width(&self, target: BreadcrumbTarget) -> f32 {
        match target {
            BreadcrumbTarget::Item(index) => {
                self.widths.get(index).copied().unwrap_or(MIN_TARGET_WIDTH)
            }
            BreadcrumbTarget::Overflow => MIN_TARGET_WIDTH,
        }
    }
    fn total_width(&self, targets: &[BreadcrumbTarget]) -> f32 {
        targets
            .iter()
            .map(|target| self.target_width(*target))
            .sum::<f32>()
            + self.join_width() * targets.len().saturating_sub(1) as f32
    }
}

fn fit_widths(preferred: &[f32], available: f32) -> Vec<f32> {
    let mut widths = preferred.to_vec();
    let mut excess = (widths.iter().sum::<f32>() - available).max(0.0);
    // Water-fill the widest labels; short peers and the overflow target keep
    // their natural widths while endpoints share the remaining usable space.
    while excess > 0.01 {
        let eligible = widths
            .iter()
            .filter(|width| **width > MIN_TARGET_WIDTH + 0.01)
            .count();
        if eligible == 0 {
            break;
        }
        let share = excess / eligible as f32;
        for width in &mut widths {
            let reduction = share.min((*width - MIN_TARGET_WIDTH).max(0.0));
            *width -= reduction;
            excess -= reduction;
        }
    }
    widths
}

pub(crate) fn plan_for_node(
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
) -> Option<BreadcrumbPlan> {
    let layout = taffy.layout(node).ok()?;
    let RutterContext::Breadcrumb(context) = taffy.get_node_context(node)? else {
        return None;
    };
    let mut plan = context.plan(layout.content_box_width());
    let x = layout.padding.left + layout.border.left;
    let y = layout.padding.top + layout.border.top;
    for rect in plan
        .slots
        .iter_mut()
        .map(|slot| &mut slot.rect)
        .chain(plan.separators.iter_mut())
    {
        rect.offset((x, y));
    }
    // This clip is permanent: scrolling an ancestor cannot reveal content past
    // the leaf's own allocation. Do not publish invisible controls or anchors.
    let allocation = Rect::from_xywh(0.0, 0.0, layout.size.width, layout.size.height);
    plan.slots
        .retain_mut(|slot| slot.rect.intersect(allocation) && !slot.rect.is_empty());
    plan.separators
        .retain_mut(|rect| rect.intersect(allocation) && !rect.is_empty());
    Some(plan)
}

pub(crate) fn target_id<Msg>(
    owner: u64,
    model: &BreadcrumbModel<'_, Msg>,
    target: BreadcrumbTarget,
) -> u64 {
    match target {
        BreadcrumbTarget::Item(index) => super::item_id(owner, model.items()[index].key()),
        BreadcrumbTarget::Overflow => super::overflow_id(owner),
    }
}

pub(crate) fn target_entries<'b, 'a: 'b, Msg>(
    model: &'b BreadcrumbModel<'a, Msg>,
    plan: &BreadcrumbPlan,
    target: BreadcrumbTarget,
) -> Option<&'b [crate::DropdownMenuEntry<'a, Msg>]> {
    match target {
        BreadcrumbTarget::Item(index) => model.items()[index].entries(),
        BreadcrumbTarget::Overflow => Some(&model.ancestors()[plan.hidden.clone()]),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/breadcrumb_geometry_unit_tests.rs"]
mod tests;
