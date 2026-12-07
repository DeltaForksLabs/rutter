// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use skia_safe::{Canvas, Color, Paint, Point, RRect, Rect, textlayout::TextAlign};

use super::{ImageRenderCache, draw_focus_outline, draw_svg_image};
use crate::spacing::{MD, SM, XS};
use crate::widgets::tab_bar::{TabBarGeometry, TabBarView};
use crate::{LayoutDirection, TabItem, TabOrientation, TabVariant, theme::Theme};

const ICON_SIZE: f32 = 16.0;

pub(super) struct TabBarPaint<'a> {
    pub canvas: &'a Canvas,
    pub view: TabBarView<'a>,
    pub direction: LayoutDirection,
    pub offset: f32,
    pub focus: Option<usize>,
    pub size: (f32, f32),
    pub mouse: Point,
    pub image_cache: &'a mut ImageRenderCache,
    pub theme: &'a Theme,
    pub scale: f32,
}

pub(super) fn draw(mut input: TabBarPaint<'_>) {
    let viewport = Rect::from_wh(input.size.0, input.size.1);
    if viewport.is_empty() || input.view.items.len() == 0 {
        return;
    }
    let geometry = TabBarGeometry::new(
        input.size,
        input.view.items.len(),
        input.view.options.orientation,
        input.direction,
    );
    let hover = geometry.index_at(input.mouse, input.offset);
    input.canvas.save();
    input.canvas.clip_rect(viewport, None, false);
    input
        .canvas
        .draw_rect(viewport, &color(input.theme.surface));
    if input.view.options.variant == TabVariant::Line {
        input.canvas.draw_rect(
            input.indicator(viewport, 1.0, 0.0),
            &color(Theme::alpha(input.theme.on_surface, 30)),
        );
    }
    for index in geometry.visible(input.offset) {
        let rect = geometry.rect(index, input.offset);
        input.draw_item(rect, index, hover == Some(index));
    }
    input.canvas.restore();
}

impl TabBarPaint<'_> {
    fn indicator(&self, rect: Rect, thickness: f32, inset: f32) -> Rect {
        match (self.view.options.orientation, self.direction) {
            (TabOrientation::Horizontal, _) => Rect::new(
                rect.left + inset,
                (rect.bottom - thickness).max(rect.top),
                rect.right - inset,
                rect.bottom,
            ),
            (TabOrientation::Vertical, LayoutDirection::Ltr) => Rect::new(
                (rect.right - thickness).max(rect.left),
                rect.top + inset,
                rect.right,
                rect.bottom - inset,
            ),
            (TabOrientation::Vertical, LayoutDirection::Rtl) => Rect::new(
                rect.left,
                rect.top + inset,
                (rect.left + thickness).min(rect.right),
                rect.bottom - inset,
            ),
        }
    }

    fn draw_item(&mut self, rect: Rect, index: usize, hovered: bool) {
        let item = self.view.items.get(index).unwrap();
        let selected = index == self.view.active;
        let pill = self.view.options.variant == TabVariant::Pill;
        let inside = rect.with_inset((XS, XS));
        let radius = self.theme.radius_sm;
        self.canvas.save();
        self.canvas.clip_rect(rect, None, false);
        if item.disabled {
            self.canvas
                .save_layer_alpha(None, self.theme.disabled_alpha().into());
        }
        if selected && !pill {
            self.canvas
                .draw_rect(self.indicator(rect, 2.0, XS), &color(self.theme.primary));
        } else if (selected || (hovered && !item.disabled)) && !inside.is_empty() {
            let fill = if selected {
                self.theme.primary
            } else {
                Theme::alpha(self.theme.on_surface, 18)
            };
            self.canvas
                .draw_rrect(RRect::new_rect_xy(inside, radius, radius), &color(fill));
        }
        let foreground = match (selected, pill) {
            (true, true) => self.theme.on_primary,
            (true, false) => self.theme.primary,
            _ => self.theme.on_surface,
        };
        self.draw_label(rect, item, foreground);
        if item.disabled {
            self.canvas.restore();
        } else if self.focus == Some(index) && (pill || !selected) && !inside.is_empty() {
            draw_focus_outline(self.canvas, inside, radius, self.theme);
        }
        self.canvas.restore();
    }

    fn draw_label(&mut self, rect: Rect, item: TabItem<'_>, foreground: Color) {
        let pad = match self.view.options.orientation {
            TabOrientation::Horizontal => SM,
            TabOrientation::Vertical => MD,
        };
        let text_area = rect.with_inset((pad, 0.0));
        if text_area.is_empty() {
            return;
        }
        let horizontal = self.view.options.orientation == TabOrientation::Horizontal;
        let font_size = self.theme.font_body;
        let direction = self.direction;
        let icon = item.icon.filter(|_| {
            text_area.width() >= ICON_SIZE + XS + font_size && rect.height() >= ICON_SIZE
        });
        let icon_column = icon.map_or(0.0, |_| ICON_SIZE + XS);
        let renderer = self.image_cache.rich_text_renderer();
        let group_width = if horizontal && icon.is_some() {
            (renderer
                .measure_single_line(item.label, font_size, direction)
                .width
                + icon_column)
                .min(text_area.width())
        } else {
            text_area.width()
        };
        let group_left = if horizontal {
            text_area.center_x() - group_width / 2.0
        } else {
            text_area.left
        };
        if let Some(svg) = icon {
            let icon_x = group_left + direction.inline_x(group_width, 0.0, ICON_SIZE);
            self.canvas.save();
            self.canvas
                .translate((icon_x, rect.center_y() - ICON_SIZE / 2.0));
            draw_svg_image(
                self.canvas,
                svg,
                (ICON_SIZE, ICON_SIZE),
                0.0,
                self.scale,
                self.image_cache,
            );
            self.canvas.restore();
        }
        let width = group_width - icon_column;
        let label_x = group_left + direction.inline_x(group_width, icon_column, width);
        self.image_cache
            .rich_text_renderer()
            .draw_single_line_aligned(
                self.canvas,
                item.label,
                font_size,
                Rect::from_xywh(label_x, rect.top, width, rect.height()),
                foreground,
                direction,
                if horizontal && icon.is_none() {
                    TextAlign::Center
                } else {
                    TextAlign::Start
                },
            );
    }
}

fn color(value: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(value);
    paint.set_anti_alias(true);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TabBarOptions;
    use crate::widgets::tab_bar::TabItems;
    use skia_safe::surfaces;

    const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#ff00ff"/></svg>"##;

    #[test]
    fn tab_bar_pill_icons_are_mirrored_dimmed_and_clipped_at_supported_scales() {
        let items = [
            TabItem::new("Overview and a long localized description").with_svg_icon(ICON),
            TabItem::new("Unavailable and a long localized description")
                .with_svg_icon(ICON)
                .disabled(true),
            TabItem::new("More"),
            TabItem::new("Archive"),
            TabItem::new("Logs"),
        ];
        let magenta = Color::from_rgb(255, 0, 255);
        for theme in [Theme::light(), Theme::dark()] {
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                for scale in [1.0_f32, 1.5, 2.0] {
                    let mut surface = surfaces::raster_n32_premul((
                        (344.0 * scale) as i32,
                        (56.0 * scale) as i32,
                    ))
                    .unwrap();
                    let canvas = surface.canvas();
                    canvas.clear(magenta);
                    canvas.scale((scale, scale));
                    canvas.translate((12.0, 6.0));
                    draw(TabBarPaint {
                        canvas,
                        view: TabBarView {
                            items: TabItems::Items(&items),
                            active: 0,
                            options: TabBarOptions {
                                variant: TabVariant::Pill,
                                ..Default::default()
                            },
                        },
                        direction,
                        offset: 2.0,
                        focus: Some(1),
                        size: (320.0, 44.0),
                        mouse: (-1.0, -1.0).into(),
                        image_cache: &mut ImageRenderCache::default(),
                        theme: &theme,
                        scale,
                    });
                    let pixels = surface.peek_pixels().unwrap();
                    let pixel = |logical_x: f32, y: f32| {
                        let x = direction.inline_x(320.0, logical_x, 0.0);
                        pixels.get_color((((12.0 + x) * scale) as i32, ((6.0 + y) * scale) as i32))
                    };
                    assert_eq!(pixel(12.0, 22.0), magenta, "icon at logical start");
                    let disabled_icon = pixel(108.0, 22.0);
                    assert_ne!(disabled_icon, magenta);
                    assert_ne!(disabled_icon, theme.surface);
                    assert_eq!(pixel(50.0, 8.0), theme.primary, "selected pill fill");
                    assert_eq!(pixel(-2.0, 22.0), magenta);
                    assert_eq!(pixel(322.0, 22.0), magenta);
                }
            }
        }
    }

    #[test]
    fn tab_bar_vertical_line_points_to_logical_end() {
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            let mut surface = surfaces::raster_n32_premul((160, 80)).unwrap();
            let theme = Theme::dark();
            draw(TabBarPaint {
                canvas: surface.canvas(),
                view: TabBarView {
                    items: TabItems::Labels(&["One", "Two"]),
                    active: 1,
                    options: TabBarOptions {
                        orientation: TabOrientation::Vertical,
                        variant: TabVariant::Line,
                    },
                },
                direction,
                offset: 0.0,
                focus: None,
                size: (160.0, 80.0),
                mouse: (-1.0, -1.0).into(),
                image_cache: &mut ImageRenderCache::default(),
                theme: &theme,
                scale: 1.0,
            });
            let pixels = surface.peek_pixels().unwrap();
            let end = direction.inline_x(160.0, 159.0, 1.0) as i32;
            assert_eq!(pixels.get_color((end, 60)), theme.primary);
            assert_ne!(pixels.get_color((end, 20)), theme.primary);
            assert_eq!(pixels.get_color((159 - end, 60)), theme.surface);
        }
    }
}
