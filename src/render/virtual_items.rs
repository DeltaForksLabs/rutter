// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Live, item-local allocations shared by virtual control metadata and portals.
use super::hit_test::interactive_carousel_card_rect;
use crate::widget::KeyedVirtualItems;
use crate::widgets::carousel::geometry::carousel_item_frames;
use crate::{
    Widget, engine::widget_state::WidgetState, i18n::LayoutDirection, layout::SCROLLBAR_W,
};
use skia_safe::Rect;
use std::collections::HashMap;

type VisibleItemFrames<'w, 'a, Msg> = (&'w KeyedVirtualItems<'a, Msg>, Vec<(usize, Rect)>);

pub(crate) fn visible_item_frames<'w, 'a, Msg>(
    widget: &'w Widget<'a, Msg>,
    id: u64,
    size: (f32, f32),
    states: &HashMap<u64, WidgetState>,
    direction: LayoutDirection,
) -> Option<VisibleItemFrames<'w, 'a, Msg>> {
    match widget {
        Widget::InteractiveVirtualListContent {
            items, item_height, ..
        }
        | Widget::InteractiveVirtualListContentWith {
            items, item_height, ..
        } => {
            let state = states.get(&id)?.as_vlist()?;
            let (first, last) = state.visible_range(*item_height, items.len());
            Some((
                items,
                (first..last)
                    .map(|index| {
                        (
                            index,
                            Rect::from_xywh(
                                0.0,
                                index as f32 * item_height - state.scroll_y,
                                (size.0 - SCROLLBAR_W - 4.0).max(0.0),
                                *item_height,
                            ),
                        )
                    })
                    .collect(),
            ))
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
            let state = states.get(&id)?.as_vgrid()?;
            let geometry = items.grid_geometry(*columns, *item_height);
            Some((
                items,
                geometry
                    .visible_items(state.scroll_y, state.viewport_h)
                    .into_iter()
                    .map(|index| (index, geometry.item_rect(index, size.0, state.scroll_y)))
                    .collect(),
            ))
        }
        Widget::InteractiveCarouselView { items, config, .. }
        | Widget::InteractiveCarouselViewWith { items, config, .. } => {
            let state = states.get(&id)?.as_carousel()?;
            Some((
                items,
                carousel_item_frames(config, state.position, size.0, items.len(), direction)
                    .into_iter()
                    .map(|frame| (frame.index, interactive_carousel_card_rect(frame, size.1)))
                    .collect(),
            ))
        }
        _ => None,
    }
}
