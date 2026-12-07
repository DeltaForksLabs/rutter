// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Configuration for native tab bars.

use std::collections::HashMap;

use skia_safe::{Contains, Point, Rect};

use crate::LayoutDirection;
use crate::engine::widget_state::{ScrollState, WidgetState};
use crate::widget::{WidgetIdTag, resolve_subwidget_path_id};

// A tab strip owns an independent one-axis viewport. Retain it alongside the
// legacy selection state without changing the public TabState layout or IDs.
pub(crate) fn viewport_id(owner: u64) -> u64 {
    resolve_subwidget_path_id(owner, WidgetIdTag::TabViewport, &[])
}

pub(crate) fn viewport_state(
    states: &HashMap<u64, WidgetState>,
    owner: u64,
) -> Option<&ScrollState> {
    states.get(&viewport_id(owner))?.as_scroll()
}

pub(crate) fn viewport_offset(states: &HashMap<u64, WidgetState>, owner: u64) -> f32 {
    viewport_state(states, owner).map_or(0.0, |state| state.offset_y)
}

/// The axis along which tabs are laid out and scrolled.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TabOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Visual treatment for the selected tab.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TabVariant {
    /// An indicator at the bottom (horizontal) or logical end (vertical).
    #[default]
    Line,
    /// A rounded fill behind the selected tab.
    Pill,
}

/// Presentation options for [`crate::Widget::tab_bar_configured`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TabBarOptions {
    pub orientation: TabOrientation,
    pub variant: TabVariant,
}

/// A tab with a text label and optional decorative icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabItem<'a> {
    pub(crate) label: &'a str,
    pub(crate) icon: Option<&'a [u8]>,
    pub(crate) disabled: bool,
}

impl<'a> TabItem<'a> {
    /// Creates an enabled text tab with no icon.
    pub const fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            disabled: false,
        }
    }

    /// Returns the full text label used as the accessible name.
    pub const fn label(self) -> &'a str {
        self.label
    }

    /// Places a decorative SVG at logical start. The text remains the accessible name.
    pub const fn with_svg_icon(mut self, svg: &'a [u8]) -> Self {
        self.icon = Some(svg);
        self
    }

    /// Disables pointer, keyboard and accessibility activation of this tab.
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Copy)]
pub(crate) enum TabItems<'a> {
    Labels(&'a [&'a str]),
    Items(&'a [TabItem<'a>]),
}

impl<'a> TabItems<'a> {
    pub(crate) fn len(self) -> usize {
        match self {
            Self::Labels(labels) => labels.len(),
            Self::Items(items) => items.len(),
        }
    }

    pub(crate) fn get(self, index: usize) -> Option<TabItem<'a>> {
        match self {
            Self::Labels(labels) => labels.get(index).map(|label| TabItem::new(label)),
            Self::Items(items) => items.get(index).copied(),
        }
    }

    pub(crate) fn iter(self) -> impl DoubleEndedIterator<Item = TabItem<'a>> {
        (0..self.len()).map(move |index| self.get(index).unwrap())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TabBarView<'a> {
    pub items: TabItems<'a>,
    pub active: usize,
    pub options: TabBarOptions,
}

// Offsets are stored in logical array order, independent of the physical axis.
#[derive(Clone, Copy)]
pub(crate) struct TabBarGeometry {
    size: (f32, f32),
    count: usize,
    extent: f32,
    viewport: f32,
    direction: LayoutDirection,
    orientation: TabOrientation,
}

impl TabBarGeometry {
    pub(crate) fn new(
        size: (f32, f32),
        count: usize,
        orientation: TabOrientation,
        direction: LayoutDirection,
    ) -> Self {
        let (extent, viewport) = match orientation {
            TabOrientation::Horizontal => (
                (size.0 / count.max(1) as f32).max(96.0_f32.min(size.0)),
                size.0,
            ),
            TabOrientation::Vertical => (40.0_f32.min(size.1), size.1),
        };
        Self {
            size,
            count,
            extent,
            viewport,
            direction,
            orientation,
        }
    }

    pub(crate) fn max_offset(self) -> f32 {
        let overflow = self.extent * self.count as f32 - self.viewport;
        if overflow > 0.001 { overflow } else { 0.0 }
    }

    pub(crate) fn sync_viewport(self, state: &mut ScrollState, reveal: Option<usize>) {
        // ScrollState's geometry is one-dimensional. Here its coordinates
        // are logical tab-strip distances on either axis, not window Y.
        state.set_geometry(self.viewport + self.max_offset(), self.viewport);
        if let Some(index) = reveal {
            state.set_offset(self.reveal(index, state.offset_y));
        }
    }

    pub(crate) fn item_extent(self) -> f32 {
        self.extent
    }

    pub(crate) fn rect(self, index: usize, scroll: f32) -> Rect {
        let start = index as f32 * self.extent - scroll.clamp(0.0, self.max_offset());
        match self.orientation {
            TabOrientation::Horizontal => Rect::from_xywh(
                self.direction.inline_x(self.size.0, start, self.extent),
                0.0,
                self.extent,
                self.size.1,
            ),
            TabOrientation::Vertical => Rect::from_xywh(0.0, start, self.size.0, self.extent),
        }
    }

    pub(crate) fn index_at(self, point: Point, scroll: f32) -> Option<usize> {
        if self.extent <= 0.0 || !Rect::from_wh(self.size.0, self.size.1).contains(point) {
            return None;
        }
        let physical = match (self.orientation, self.direction) {
            (TabOrientation::Horizontal, LayoutDirection::Ltr) => point.x,
            (TabOrientation::Horizontal, LayoutDirection::Rtl) => self.size.0 - point.x,
            (TabOrientation::Vertical, _) => point.y,
        };
        let logical = (physical + scroll.clamp(0.0, self.max_offset())) / self.extent;
        // RTL rectangles include their physical left edge, which is logical end.
        let index = match (self.orientation, self.direction) {
            (TabOrientation::Horizontal, LayoutDirection::Rtl) => {
                (logical.ceil() as usize).saturating_sub(1)
            }
            _ => logical.floor() as usize,
        };
        (index < self.count).then_some(index)
    }

    pub(crate) fn visible(self, scroll: f32) -> std::ops::Range<usize> {
        if self.extent <= 0.0 {
            return 0..0;
        }
        let start = scroll.clamp(0.0, self.max_offset());
        (start / self.extent).floor() as usize
            ..((start + self.viewport) / self.extent)
                .ceil()
                .min(self.count as f32) as usize
    }

    pub(crate) fn reveal(self, index: usize, scroll: f32) -> f32 {
        let scroll = scroll.clamp(0.0, self.max_offset());
        if index >= self.count {
            return scroll;
        }
        let start = index as f32 * self.extent;
        scroll
            .max(start + self.extent - self.viewport)
            .min(start)
            .clamp(0.0, self.max_offset())
    }
}

pub(crate) fn wheel_delta(
    orientation: TabOrientation,
    direction: LayoutDirection,
    (x, y): (f32, f32),
) -> f32 {
    match (orientation, direction) {
        (TabOrientation::Horizontal, LayoutDirection::Ltr) if x.abs() > y.abs() => x,
        (TabOrientation::Horizontal, LayoutDirection::Rtl) if x.abs() > y.abs() => -x,
        _ => y,
    }
}
