// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::ops::Range;

use skia_safe::{Contains, Point, Rect};

use crate::{
    LayoutDirection,
    layout::SCROLLBAR_W,
    spacing::{LG, SM, XS},
};

pub(crate) const ROW_HEIGHT: f32 = 32.0;
const DISCLOSURE: f32 = 24.0;
const ICON: f32 = 16.0;
const MIN_THUMB: f32 = 20.0;

#[derive(Clone, Copy)]
pub(crate) struct Viewport {
    pub bounds: Rect,
    row_width: f32,
    offset: f32,
    direction: LayoutDirection,
}

pub(crate) struct RowFrame {
    pub row: Rect,
    pub disclosure: Rect,
    pub icon: Rect,
    pub text: Rect,
}

impl Viewport {
    pub fn new(size: (f32, f32), offset: f32, direction: LayoutDirection, count: usize) -> Self {
        // Match the physical right edge used by the enclosing ScrollView. Row
        // content still mirrors within the space left by the scrollbar.
        let gutter = if Self::thumb_height(size, count).is_some() {
            SCROLLBAR_W + XS
        } else {
            0.0
        };
        Self {
            bounds: Rect::from_wh(size.0, size.1),
            row_width: (size.0 - gutter).max(0.0),
            offset,
            direction,
        }
    }

    pub fn content_height(count: usize) -> f32 {
        count as f32 * ROW_HEIGHT
    }

    pub fn thumb_height(size: (f32, f32), count: usize) -> Option<f32> {
        let total = Self::content_height(count);
        (total > size.1 && size.1 > MIN_THUMB && size.0 >= SCROLLBAR_W + XS)
            .then(|| (size.1 * (size.1 / total)).max(MIN_THUMB))
    }

    pub fn thumb_top(self, count: usize, thumb_height: f32) -> f32 {
        let height = self.bounds.height();
        self.offset / (Self::content_height(count) - height) * (height - thumb_height)
    }

    pub fn visible(self, count: usize) -> Range<usize> {
        let start = (self.offset / ROW_HEIGHT).floor() as usize;
        let end = ((self.offset + self.bounds.height()) / ROW_HEIGHT).ceil() as usize;
        start.min(count)..end.min(count)
    }

    pub fn index_at(self, point: Point, count: usize) -> Option<usize> {
        if !self.bounds.contains(point)
            || point.y >= self.bounds.bottom
            || point.x >= self.row_width
        {
            return None;
        }
        let index = ((point.y + self.offset) / ROW_HEIGHT).floor() as usize;
        (index < count).then_some(index)
    }

    pub fn row(self, index: usize) -> Rect {
        Rect::from_xywh(
            0.0,
            index as f32 * ROW_HEIGHT - self.offset,
            self.row_width,
            ROW_HEIGHT,
        )
    }

    pub fn frame(self, index: usize, depth: usize) -> RowFrame {
        let row = self.row(index);
        let width = row.width();
        let inset = SM.min(width * 0.1);
        let indent =
            (depth as f32 * LG).min((width - (2.0 * SM + DISCLOSURE + ICON + XS + 64.0)).max(0.0));
        let remaining = (width - 2.0 * inset - indent).max(0.0);
        let icon_width = if remaining >= DISCLOSURE + ICON + XS + 32.0 {
            ICON
        } else {
            0.0
        };
        let disclosure_width = DISCLOSURE.min(remaining);
        let start = inset + indent;
        let text_start =
            start + disclosure_width + icon_width + if icon_width > 0.0 { XS } else { 0.0 };
        let inline =
            |start, y, w, h| Rect::from_xywh(self.direction.inline_x(width, start, w), y, w, h);
        RowFrame {
            row,
            disclosure: inline(start, row.top, disclosure_width, ROW_HEIGHT),
            icon: inline(
                start + disclosure_width,
                row.center_y() - ICON * 0.5,
                icon_width,
                ICON,
            ),
            text: inline(
                text_start,
                row.top,
                (width - inset - text_start).max(0.0),
                ROW_HEIGHT,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_tree_geometry_clips_rows_and_mirrors_deep_indentation() {
        for width in [120.0, 272.0, 640.0] {
            let ltr = Viewport::new((width, 65.0), 20.0, LayoutDirection::Ltr, 100);
            let rtl = Viewport::new((width, 65.0), 20.0, LayoutDirection::Rtl, 100);
            assert_eq!(ltr.visible(100), 0..3);
            assert_eq!(ltr.index_at(Point::new(8.0, 12.0), 100), Some(1));
            assert_eq!(ltr.index_at(Point::new(8.0, 65.0), 100), None);
            let left = ltr.frame(1, 1000);
            let right = rtl.frame(1, 1000);
            assert!(left.text.width() >= 32.0);
            assert!(!left.text.intersects(left.icon));
            assert!(!left.text.intersects(left.disclosure));
            assert!((left.text.left + right.text.right - left.row.width()).abs() < 0.01);
            assert_eq!(ltr.index_at(Point::new(width - 6.0, 24.0), 100), None);
        }
    }
}
