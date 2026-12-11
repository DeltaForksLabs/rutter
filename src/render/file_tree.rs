// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use skia_safe::{Canvas, Color, Contains, Paint, Point, RRect, Rect, paint};

use crate::file_tree::{FileTreeState, geometry::Viewport};
use crate::{FileTreeKind, FileTreeModel, FileTreeOptions, LayoutDirection, Theme, spacing::SM};

pub(super) struct FileTreePaint<'a> {
    pub canvas: &'a Canvas,
    pub model: &'a FileTreeModel,
    pub options: FileTreeOptions<'a>,
    pub state: Option<&'a FileTreeState>,
    pub size: (f32, f32),
    pub mouse: Point,
    pub focused: bool,
    pub interactive: bool,
    pub direction: LayoutDirection,
    pub theme: &'a Theme,
    pub cache: &'a super::ImageRenderCache,
}

impl FileTreePaint<'_> {
    pub(super) fn draw(self) {
        let scroll = self.state.map(|state| &state.scroll);
        let count = self.model.rows().len();
        let viewport = Viewport::new(
            self.size,
            scroll.map_or(0.0, |scroll| scroll.offset_y),
            self.direction,
            count,
        );
        let save = self.canvas.save();
        self.canvas.clip_rect(viewport.bounds, None, false);
        self.canvas
            .draw_rect(viewport.bounds, &fill(self.theme.surface));

        if self.model.rows().is_empty() {
            let text = viewport.row(0).with_inset((SM, 0.0));
            self.text(self.options.empty_label, text, self.theme.on_surface);
        }
        for index in viewport.visible(count) {
            self.draw_row(viewport, index);
        }
        if let Some(height) = Viewport::thumb_height(self.size, count) {
            let width = crate::layout::SCROLLBAR_W;
            let x = self.size.0 - width - 2.0;
            let track = Rect::from_xywh(x, 0.0, width, self.size.1);
            let thumb = Rect::from_xywh(x, viewport.thumb_top(count, height), width, height);
            for (rect, alpha) in [
                (track, 20),
                (thumb, if self.interactive { 110 } else { 52 }),
            ] {
                self.canvas.draw_rrect(
                    RRect::new_rect_xy(rect, width * 0.5, width * 0.5),
                    &fill(Theme::alpha(self.theme.on_surface, alpha)),
                );
            }
        }
        self.canvas.restore_to_count(save);
        if self.focused
            && (self.model.rows().is_empty()
                || self.state.is_none_or(|state| state.active.is_none()))
        {
            super::draw_focus_outline(
                self.canvas,
                viewport.bounds.with_inset((2.0, 2.0)),
                self.theme.radius_sm,
                self.theme,
            );
        }
    }

    fn draw_row(&self, viewport: Viewport, index: usize) {
        let row = self.model.rows()[index];
        let item = self.model.row_item(row);
        let frame = viewport.frame(index, row.depth);
        let inset = frame.row.with_inset((2.0, 2.0));
        let shape = RRect::new_rect_xy(inset, self.theme.radius_sm, self.theme.radius_sm);
        let enabled = row.enabled;
        if self.options.selected == Some(item.key()) {
            self.canvas.draw_rrect(
                shape,
                &fill(Theme::alpha(
                    self.theme.primary,
                    if enabled { 44 } else { 22 },
                )),
            );
        } else if enabled && self.interactive && frame.row.contains(self.mouse) {
            self.canvas
                .draw_rrect(shape, &fill(Theme::alpha(self.theme.on_surface, 18)));
        }
        let foreground = if enabled {
            self.theme.on_surface
        } else {
            Theme::alpha(self.theme.on_surface, 115)
        };
        if item.kind() == FileTreeKind::Folder && frame.disclosure.width() >= 12.0 {
            self.disclosure(frame.disclosure, item.is_expanded(), foreground);
        }
        if frame.icon.width() > 0.0 {
            draw_icon(self.canvas, frame.icon, item.kind(), foreground);
        }
        self.text(item.name(), frame.text, foreground);
        if self.focused
            && row.enabled
            && self
                .state
                .is_some_and(|state| state.active == Some(item.key()))
        {
            super::draw_focus_outline(self.canvas, inset, self.theme.radius_sm, self.theme);
        }
    }

    fn text(&self, text: &str, rect: Rect, color: Color) {
        self.cache.rich_text_renderer().draw_single_line(
            self.canvas,
            text,
            self.theme.font_body,
            rect,
            color,
            self.direction,
        );
    }

    fn disclosure(&self, rect: Rect, expanded: bool, color: Color) {
        let (x, y) = (rect.center_x(), rect.center_y());
        let points = if expanded {
            [(-3.5, -2.0), (0.0, 2.0), (3.5, -2.0)]
        } else {
            let d = if self.direction == LayoutDirection::Rtl {
                -1.0
            } else {
                1.0
            };
            [(-2.0 * d, -3.5), (2.0 * d, 0.0), (-2.0 * d, 3.5)]
        };
        let stroke = stroke(color);
        for pair in points.windows(2) {
            self.canvas.draw_line(
                (x + pair[0].0, y + pair[0].1),
                (x + pair[1].0, y + pair[1].1),
                &stroke,
            );
        }
    }
}

fn draw_icon(canvas: &Canvas, rect: Rect, kind: FileTreeKind, color: Color) {
    let (x, y) = (rect.left, rect.top);
    let stroke = stroke(color);
    let points = match kind {
        FileTreeKind::Folder => [
            (1.0, 4.0),
            (6.0, 4.0),
            (8.0, 6.0),
            (15.0, 6.0),
            (15.0, 13.0),
            (1.0, 13.0),
            (1.0, 4.0),
        ],
        FileTreeKind::File => [
            (3.0, 1.0),
            (9.0, 1.0),
            (13.0, 5.0),
            (13.0, 15.0),
            (3.0, 15.0),
            (3.0, 1.0),
            (3.0, 1.0),
        ],
    };
    for pair in points.windows(2) {
        canvas.draw_line(
            (x + pair[0].0, y + pair[0].1),
            (x + pair[1].0, y + pair[1].1),
            &stroke,
        );
    }
}

fn fill(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(color);
    paint
}

fn stroke(color: Color) -> Paint {
    let mut paint = fill(color);
    paint.set_stroke_width(1.4);
    paint.set_stroke_cap(paint::Cap::Round);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileTreeItem, FileTreeKey};
    use skia_safe::surfaces;

    #[test]
    fn file_tree_raster_keeps_long_names_and_scrollbar_inside_the_viewport() {
        let model = FileTreeModel::try_new(
            (1..=10)
                .map(|id| {
                    FileTreeItem::new(
                        FileTreeKey::new(id).unwrap(),
                        format!("Fixture {id:03} with a name longer than the available width.json"),
                        FileTreeKind::File,
                    )
                })
                .collect(),
        )
        .unwrap();
        let cache = super::super::ImageRenderCache::default();
        for theme in [Theme::light(), Theme::dark()] {
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                for scale in [1.0_f32, 1.5, 2.0] {
                    let physical = |value: f32| (value * scale) as i32;
                    let mut surface =
                        surfaces::raster_n32_premul((physical(168.0), physical(72.0))).unwrap();
                    let canvas = surface.canvas();
                    canvas.clear(Color::TRANSPARENT);
                    canvas.scale((scale, scale));
                    FileTreePaint {
                        canvas,
                        model: &model,
                        options: FileTreeOptions::new("Files"),
                        state: None,
                        size: (160.0, 56.0),
                        mouse: Point::new(-1.0, -1.0),
                        focused: false,
                        interactive: true,
                        direction,
                        theme: &theme,
                        cache: &cache,
                    }
                    .draw();
                    let pixels = surface.peek_pixels().unwrap();
                    let pixel = |x, y| pixels.get_color((physical(x), physical(y)));
                    let text = Viewport::new((160.0, 56.0), 0.0, direction, 10)
                        .frame(0, 0)
                        .text;
                    assert!(
                        (text.left.ceil() as i32..text.right.floor() as i32).any(|x| {
                            (6..26).any(|y| pixel(x as f32, y as f32) != theme.surface)
                        }),
                        "text area is blank at {scale}x in {direction:?}"
                    );
                    assert_ne!(pixel(154.0, 10.0), pixel(154.0, 35.0));
                    assert_eq!(pixel(160.0, 16.0), Color::TRANSPARENT);
                    assert_eq!(pixel(65.0, 56.0), Color::TRANSPARENT);
                }
            }
        }
    }
}
