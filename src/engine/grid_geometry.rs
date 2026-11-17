//! Shared numeric geometry. Runtime caches never retain borrowed view labels/builders.
use super::widget_state::{
    VirtualGridState, normalize_virtual_grid_columns, virtual_grid_cell_left,
    virtual_grid_cell_width,
};
use crate::{
    GridSections,
    layout::{SCROLLBAR_W, VIRTUAL_GRID_GAP, VIRTUAL_GRID_PADDING},
};
use skia_safe::{Contains, Rect};

#[derive(Debug, Clone)]
struct SectionFrame {
    first: usize,
    end: usize,
    header_y: f32,
    items_y: f32,
    first_row: usize,
    rows: usize,
}

#[cfg(test)]
#[path = "grid_geometry_tests.rs"]
mod tests;
#[derive(Debug, Clone)]
pub(crate) struct GridGeometry {
    sections: Vec<SectionFrame>,
    columns: usize,
    item_count: usize,
    item_height: f32,
    header_height: f32,
    pub(crate) total_height: f32,
    pub(crate) row_count: usize,
}
impl GridGeometry {
    pub(crate) fn is_sectioned(&self) -> bool {
        !self.sections.is_empty()
    }
    pub(crate) fn new(
        item_count: usize,
        columns: usize,
        item_height: f32,
        sections: Option<GridSections<'_>>,
    ) -> Self {
        let columns = normalize_virtual_grid_columns(columns);
        let item_height = if item_height.is_finite() {
            item_height.max(0.0)
        } else {
            0.0
        };
        let mut result = Self {
            sections: Vec::new(),
            columns,
            item_count,
            item_height,
            header_height: 0.0,
            total_height: 0.0,
            row_count: 0,
        };
        if let Some(sections) = sections.filter(|s| !s.sections().is_empty()) {
            result.item_height = item_height.max(VIRTUAL_GRID_GAP + 12.0);
            let item_height = result.item_height;
            let metrics = sections.metrics();
            result.header_height = metrics.header_height;
            for (index, section) in sections.sections().iter().enumerate() {
                let end = sections
                    .sections()
                    .get(index + 1)
                    .map_or(item_count, |s| s.first_index);
                let header_y =
                    result.total_height + if index == 0 { 0.0 } else { metrics.section_gap };
                let items_y = header_y + metrics.header_height + metrics.header_gap;
                let rows = (end - section.first_index).div_ceil(columns);
                result.sections.push(SectionFrame {
                    first: section.first_index,
                    end,
                    header_y,
                    items_y,
                    first_row: result.row_count,
                    rows,
                });
                result.row_count += rows;
                result.total_height = items_y + rows as f32 * item_height;
            }
        } else {
            result.row_count = item_count.div_ceil(columns);
            result.total_height = result.row_count as f32 * item_height;
        }
        result
    }
    pub(crate) fn item_position(&self, index: usize) -> (usize, f32) {
        if self.sections.is_empty() {
            return (
                index % self.columns,
                (index / self.columns) as f32 * self.item_height,
            );
        }
        let section = &self.sections[self
            .sections
            .partition_point(|s| s.first <= index)
            .saturating_sub(1)];
        let local = index - section.first;
        (
            local % self.columns,
            section.items_y + (local / self.columns) as f32 * self.item_height,
        )
    }
    pub(crate) fn item_height(&self) -> f32 {
        self.item_height
    }
    pub(crate) fn item_row(&self, index: usize) -> usize {
        self.row(index)
    }

    /// Real cells only: ragged section tails must not clamp missing columns
    /// into a different cell, as vertical navigation deliberately does.
    pub(crate) fn rectangle(&self, anchor: usize, index: usize) -> Vec<usize> {
        if anchor >= self.item_count || index >= self.item_count {
            return Vec::new();
        }
        let first_row = self.row(anchor).min(self.row(index));
        let last_row = self.row(anchor).max(self.row(index));
        let first_column = self
            .item_position(anchor)
            .0
            .min(self.item_position(index).0);
        let last_column = self
            .item_position(anchor)
            .0
            .max(self.item_position(index).0);
        let mut indices = Vec::new();
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                let candidate = self.index_in_row(row, column);
                if self.item_position(candidate).0 == column {
                    indices.push(candidate);
                }
            }
        }
        indices
    }

    pub(crate) fn navigation(
        &self,
        key: &winit::keyboard::Key,
        active: Option<usize>,
        viewport_h: f32,
    ) -> Option<usize> {
        use winit::keyboard::{Key, NamedKey};
        if self.item_count == 0 {
            return None;
        }
        let current = active.filter(|&i| i < self.item_count).unwrap_or_else(|| {
            if matches!(
                key,
                Key::Named(NamedKey::ArrowUp | NamedKey::End | NamedKey::PageUp)
            ) {
                self.item_count - 1
            } else {
                0
            }
        });
        match key {
            Key::Named(NamedKey::ArrowLeft) => Some(current.saturating_sub(1)),
            Key::Named(NamedKey::ArrowRight) => Some((current + 1).min(self.item_count - 1)),
            Key::Named(NamedKey::ArrowUp) => Some(self.vertical(current, false)),
            Key::Named(NamedKey::ArrowDown) => Some(self.vertical(current, true)),
            Key::Named(NamedKey::Home) => Some(0),
            Key::Named(NamedKey::End) => Some(self.item_count - 1),
            Key::Named(NamedKey::PageUp) => Some(self.page(current, false, viewport_h)),
            Key::Named(NamedKey::PageDown) => Some(self.page(current, true, viewport_h)),
            _ => None,
        }
    }
    pub(crate) fn item_rect(&self, index: usize, width: f32, scroll: f32) -> Rect {
        let (column, y) = self.item_position(index);
        Rect::from_xywh(
            virtual_grid_cell_left(column, width, self.columns),
            y - scroll + VIRTUAL_GRID_GAP * 0.5,
            virtual_grid_cell_width(width, self.columns),
            (self.item_height - VIRTUAL_GRID_GAP).max(12.0),
        )
    }
    pub(crate) fn header_rect(&self, section: usize, width: f32, scroll: f32) -> Rect {
        Rect::from_xywh(
            VIRTUAL_GRID_PADDING,
            self.sections[section].header_y - scroll,
            (width - SCROLLBAR_W - 4.0 - 2.0 * VIRTUAL_GRID_PADDING).max(0.0),
            self.header_height,
        )
    }
    pub(crate) fn visible_headers(
        &self,
        scroll: f32,
        height: f32,
    ) -> impl Iterator<Item = usize> + '_ {
        let start = self
            .sections
            .partition_point(|s| s.header_y + self.header_height <= scroll);
        (start..self.sections.len())
            .take_while(move |&i| self.sections[i].header_y < scroll + height)
    }
    pub(crate) fn visible_items(&self, scroll: f32, height: f32) -> Vec<usize> {
        if self.item_height <= 0.0 {
            return Vec::new();
        }
        if self.sections.is_empty() {
            let first = (scroll / self.item_height).floor().max(0.0) as usize;
            let last = first
                .saturating_add((height / self.item_height).ceil().max(0.0) as usize + 1)
                .min(self.row_count);
            return (first.saturating_mul(self.columns)
                ..last.saturating_mul(self.columns).min(self.item_count))
                .collect();
        }
        let mut indices = Vec::new();
        let start = self
            .sections
            .partition_point(|s| s.items_y + s.rows as f32 * self.item_height <= scroll);
        for section in self.sections[start..]
            .iter()
            .take_while(|s| s.items_y < scroll + height)
        {
            let first = ((scroll - section.items_y) / self.item_height)
                .floor()
                .max(0.0) as usize;
            let last = (((scroll + height - section.items_y) / self.item_height)
                .ceil()
                .max(0.0) as usize)
                .min(section.rows);
            indices.extend(
                section.first + first * self.columns
                    ..(section.first + last * self.columns).min(section.end),
            );
        }
        indices
    }
    pub(crate) fn index_at(
        &self,
        x: f32,
        y: f32,
        width: f32,
        scroll: f32,
        height: f32,
    ) -> Option<usize> {
        if y < 0.0 || y >= height || self.item_height <= 0.0 {
            return None;
        }
        if self.sections.is_empty() {
            return VirtualGridState {
                viewport_w: width,
                viewport_h: height,
                scroll_y: scroll,
                ..Default::default()
            }
            .index_at(x, y, self.item_height, self.item_count, self.columns);
        }
        self.visible_items(scroll, height).into_iter().find(|&i| {
            self.item_rect(i, width, scroll)
                .contains(skia_safe::Point::new(x, y))
        })
    }
    pub(crate) fn max_scroll(&self, height: f32) -> f32 {
        (self.total_height - height).max(0.0)
    }
    pub(crate) fn clamp(&self, state: &mut VirtualGridState) {
        state.scroll_y = state.scroll_y.clamp(0.0, self.max_scroll(state.viewport_h));
        state.selected_item = state.selected_item.filter(|&i| i < self.item_count);
        state.hovered_item = state.hovered_item.filter(|&i| i < self.item_count);
    }
    pub(crate) fn scroll_by(&self, state: &mut VirtualGridState, delta: f32) {
        state.scroll_y = (state.scroll_y + delta).clamp(0.0, self.max_scroll(state.viewport_h));
    }
    pub(crate) fn reveal(&self, state: &mut VirtualGridState, index: usize) {
        let (_, top) = self.item_position(index);
        if top < state.scroll_y {
            state.scroll_y = top;
        } else if top + self.item_height > state.scroll_y + state.viewport_h {
            state.scroll_y = top + self.item_height - state.viewport_h;
        }
        self.clamp(state);
    }
    pub(crate) fn scrollbar(&self, scroll: f32, height: f32) -> Option<(f32, f32, f32)> {
        let max = self.max_scroll(height);
        if max <= 0.0 {
            return None;
        }
        let ratio = (height / self.total_height).clamp(0.0, 1.0);
        let thumb_height = (height * ratio).max(20.0).min(height);
        Some((
            ratio,
            (scroll / max).clamp(0.0, 1.0) * (height - thumb_height),
            thumb_height,
        ))
    }
    fn row(&self, index: usize) -> usize {
        if self.sections.is_empty() {
            return index / self.columns;
        }
        let s = &self.sections[self
            .sections
            .partition_point(|s| s.first <= index)
            .saturating_sub(1)];
        s.first_row + (index - s.first) / self.columns
    }
    fn index_in_row(&self, row: usize, column: usize) -> usize {
        if self.sections.is_empty() {
            return (row * self.columns + column).min(self.item_count.saturating_sub(1));
        }
        let s = &self.sections[self
            .sections
            .partition_point(|s| s.first_row <= row)
            .saturating_sub(1)];
        (s.first + (row - s.first_row) * self.columns + column).min(s.end - 1)
    }
    pub(crate) fn vertical(&self, index: usize, down: bool) -> usize {
        let row = self.row(index);
        let next = if down {
            (row + 1).min(self.row_count.saturating_sub(1))
        } else {
            row.saturating_sub(1)
        };
        self.index_in_row(next, self.item_position(index).0)
    }
    pub(crate) fn page(&self, index: usize, down: bool, height: f32) -> usize {
        let target = self.item_position(index).1 + if down { height } else { -height };
        let column = self.item_position(index).0;
        let mut row = self.row(index);
        loop {
            let next = if down {
                (row + 1).min(self.row_count.saturating_sub(1))
            } else {
                row.saturating_sub(1)
            };
            if next == row {
                break;
            }
            row = next;
            let y = self.item_position(self.index_in_row(row, column)).1;
            if (down && y >= target) || (!down && y <= target) {
                break;
            }
        }
        self.index_in_row(row, column)
    }
}
