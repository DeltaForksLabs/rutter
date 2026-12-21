// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::{collections::HashMap, time::Instant};

use skia_safe::{Canvas, Color, Contains, Paint, Point, RRect, Rect, paint, textlayout::TextAlign};

use crate::engine::widget_state::WidgetState;
use crate::spacing::{LG, MD, SM, XS};
use crate::widget::{ToastKind, ToastPosition, Widget, WidgetIdTag, resolve_subwidget_path_id};
use crate::{LayoutDirection, Theme};

use super::{ImageRenderCache, draw_focus_outline, draw_popover_surface, draw_svg_image};

const CONTROL: f32 = 32.0;
const ICON: f32 = 18.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ToastFrame {
    pub id: u64,
    pub card: Rect,
    pub action: Option<Rect>,
    pub close: Option<Rect>,
    pub action_disabled: bool,
}

impl ToastFrame {
    pub(crate) fn control_id(self, action: bool) -> u64 {
        let tag = if action {
            WidgetIdTag::ToastAction
        } else {
            WidgetIdTag::ToastClose
        };
        resolve_subwidget_path_id(self.id, tag, &[])
    }

    pub(crate) fn controls(self) -> impl Iterator<Item = u64> {
        [self.action.filter(|_| !self.action_disabled), self.close]
            .into_iter()
            .enumerate()
            .filter_map(move |(index, rect)| rect.map(|_| self.control_id(index == 0)))
    }

    pub(crate) fn target_at(self, cursor: Point) -> Option<u64> {
        if !self.action_disabled && self.action.is_some_and(|rect| rect.contains(cursor)) {
            Some(self.control_id(true))
        } else if self.close.is_some_and(|rect| rect.contains(cursor)) {
            Some(self.control_id(false))
        } else {
            None
        }
    }
}

pub(crate) struct ToastOverlay<'a> {
    pub frame: ToastFrame,
    pub passive: bool,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub action_label: Option<&'a str>,
    input: ToastInput<'a>,
    text: Rect,
    icon: Option<Rect>,
}

struct ToastInput<'a> {
    id: u64,
    rich: bool,
    title: &'a str,
    description: Option<&'a str>,
    action_label: Option<&'a str>,
    action_disabled: bool,
    close: bool,
    icon: Option<&'a [u8]>,
    kind: ToastKind,
    position: ToastPosition,
    direction: LayoutDirection,
    created_at: Instant,
    progress: f32,
}

pub(crate) fn plan<'a, Msg>(
    widget: &Widget<'a, Msg>,
    states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
    direction: LayoutDirection,
    overlay_focus_scope: bool,
) -> Vec<ToastOverlay<'a>> {
    let mut entries = Vec::new();
    collect(widget, states, direction, &mut Vec::new(), &mut entries);
    // Rich entries keep their tree order when their completion timer restarts.
    // Preserve chronological stacking for legacy notifications.
    entries.sort_by_key(|toast| (toast.rich, (!toast.rich).then_some(toast.created_at)));
    let mut plan: Vec<ToastOverlay<'a>> = Vec::new();
    for mut input in entries {
        if input.rich && overlay_focus_scope {
            continue;
        }
        // Keep legacy notifications visible without competing with the focus trap.
        if overlay_focus_scope {
            input.close = false;
        }
        let width = (viewport.0 - 2.0 * LG).min(384.0);
        if width < 96.0 {
            continue;
        }
        let stacked =
            (input.action_label.is_some() && width < 300.0) || (input.close && width < 144.0);
        let text_height = if input.description.is_some() {
            40.0
        } else {
            24.0
        };
        let height = if !input.rich && !stacked {
            60.0
        } else if stacked {
            2.0 * MD + text_height + SM + CONTROL
        } else {
            2.0 * MD + text_height.max(CONTROL)
        };
        let left = matches!(
            input.position,
            ToastPosition::TopLeft | ToastPosition::BottomLeft
        );
        let top = matches!(
            input.position,
            ToastPosition::TopLeft | ToastPosition::TopRight
        );
        let x = if left { LG } else { viewport.0 - LG - width };
        let mut y = if top { LG } else { viewport.1 - LG - height };
        // Opposite corners can share an inline lane in narrow windows. Walk
        // inward from the requested edge until there is room for the card.
        let card = loop {
            let card = Rect::from_xywh(x, y, width, height);
            if y < LG || card.bottom > viewport.1 - LG {
                break None;
            }
            let collision = plan
                .iter()
                .find(|other| card.with_outset((0.0, SM)).intersects(other.frame.card));
            if let Some(other) = collision {
                y = if top {
                    other.frame.card.bottom + SM
                } else {
                    other.frame.card.top - SM - height
                };
            } else {
                break Some(card);
            }
        };
        if let Some(card) = card {
            let mut overlay = allocate(input, card, text_height, stacked);
            overlay.passive = overlay_focus_scope;
            plan.push(overlay);
        }
    }
    plan
}

fn allocate(
    input: ToastInput<'_>,
    card: Rect,
    text_height: f32,
    stacked: bool,
) -> ToastOverlay<'_> {
    let inline = |start, y, width, height| {
        Rect::from_xywh(
            card.left + input.direction.inline_x(card.width(), start, width),
            y,
            width,
            height,
        )
    };
    let control_y = if stacked {
        card.bottom - MD - CONTROL
    } else {
        card.center_y() - CONTROL / 2.0
    };
    let mut end = card.width() - MD;
    let close = input.close.then(|| {
        end -= CONTROL;
        let rect = inline(end, control_y, CONTROL, CONTROL);
        end -= SM;
        rect
    });
    let action = input.action_label.map(|_| {
        let width = if stacked { (end - MD).min(112.0) } else { 88.0 };
        end -= width;
        let rect = inline(end, control_y, width, CONTROL);
        end -= SM;
        rect
    });
    let text_y = if stacked {
        card.top + MD
    } else {
        card.center_y() - text_height / 2.0
    };
    let inset = if input.rich { MD } else { LG };
    let icon = (!input.rich || input.icon.is_some())
        .then(|| inline(inset, text_y + (24.0 - ICON) / 2.0, ICON, ICON));
    let start = if icon.is_some() {
        inset + ICON + SM
    } else {
        inset
    };
    let text_end = if stacked { card.width() - MD } else { end };
    ToastOverlay {
        frame: ToastFrame {
            id: input.id,
            card,
            action,
            close,
            action_disabled: input.action_disabled,
        },
        passive: false,
        title: input.title,
        description: input.description,
        action_label: input.action_label,
        text: inline(start, text_y, (text_end - start).max(0.0), text_height),
        icon,
        input,
    }
}

fn collect<'a, Msg>(
    widget: &Widget<'a, Msg>,
    states: &HashMap<u64, WidgetState>,
    direction: LayoutDirection,
    path: &mut Vec<usize>,
    out: &mut Vec<ToastInput<'a>>,
) {
    match widget {
        Widget::DirectionProvider { child, direction } => {
            collect(child, states, *direction, path, out)
        }
        Widget::Toast {
            visible,
            message,
            kind,
            position,
            ..
        } => {
            let id = widget.resolved_id(path).unwrap();
            if let Some(state) = states
                .get(&id)
                .and_then(WidgetState::as_toast)
                .filter(|state| *visible && state.visible && !state.is_expired())
            {
                out.push(ToastInput {
                    id,
                    rich: false,
                    title: message,
                    description: None,
                    action_label: None,
                    action_disabled: false,
                    close: true,
                    icon: None,
                    kind: *kind,
                    position: *position,
                    direction,
                    created_at: state.created_at,
                    progress: state.progress(),
                });
            }
        }
        Widget::ToastWith { spec, .. } => {
            let id = widget.resolved_id(path).unwrap();
            if let Some(state) = states
                .get(&id)
                .and_then(WidgetState::as_toast)
                .filter(|state| spec.visible && state.visible && !state.is_expired())
            {
                let action = spec.content.action_props.as_ref();
                out.push(ToastInput {
                    id,
                    rich: true,
                    title: spec.content.title,
                    description: spec.content.description,
                    action_label: action.map(|action| action.label),
                    action_disabled: action.is_some_and(|action| action.disabled),
                    close: spec.options.dismissible,
                    icon: spec.content.icon,
                    kind: spec.kind,
                    position: spec.options.position,
                    direction,
                    created_at: state.created_at,
                    progress: state.progress(),
                });
            }
        }
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                collect_child(child, index, states, direction, path, out);
            }
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. }
        | Widget::Modal {
            visible: true,
            child,
            ..
        }
        | Widget::Drawer {
            open: true, child, ..
        }
        | Widget::Accordion {
            expanded: true,
            child,
            ..
        } => collect_child(child, 0, states, direction, path, out),
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            collect_child(anchor, 0, states, direction, path, out);
            if *open {
                collect_child(content, 1, states, direction, path, out);
            }
        }
        _ => {}
    }
}

fn collect_child<'a, Msg>(
    child: &Widget<'a, Msg>,
    index: usize,
    states: &HashMap<u64, WidgetState>,
    direction: LayoutDirection,
    path: &mut Vec<usize>,
    out: &mut Vec<ToastInput<'a>>,
) {
    path.push(index);
    collect(child, states, direction, path, out);
    path.pop();
}

pub(super) fn draw(
    canvas: &Canvas,
    toast: &ToastOverlay<'_>,
    cache: &mut ImageRenderCache,
    theme: &Theme,
    scale: f32,
    mouse: Point,
    focus: Option<u64>,
) {
    let card = toast.frame.card;
    let accent = accent(toast.input.kind, theme);
    let foreground = if toast.input.rich {
        draw_popover_surface(canvas, card, theme);
        theme.on_surface
    } else {
        draw_compact_surface(canvas, card, theme);
        Theme::alpha(theme.on_surface, 188)
    };
    let direction = toast.input.direction;
    if let (Some(svg), Some(rect)) = (toast.input.icon, toast.icon) {
        canvas.save();
        canvas.translate((rect.left, rect.top));
        draw_svg_image(
            canvas,
            svg,
            (rect.width(), rect.height()),
            0.0,
            scale,
            cache,
        );
        canvas.restore();
    } else if let Some(rect) = toast.icon {
        draw_status_icon(canvas, rect, toast.input.kind, accent);
    }
    let renderer = cache.rich_text_renderer();
    let mut title_frame = toast.text;
    if let Some(description) = toast.description {
        title_frame.bottom = title_frame.top + 22.0;
        let description_frame = Rect::new(
            toast.text.left,
            title_frame.bottom,
            toast.text.right,
            toast.text.bottom,
        );
        renderer.draw_single_line(
            canvas,
            description,
            theme.font_label,
            description_frame,
            Theme::alpha(foreground, 195),
            direction,
        );
    }
    renderer.draw_single_line(
        canvas,
        toast.title,
        theme.font_body,
        title_frame,
        foreground,
        direction,
    );
    if let (Some(rect), Some(label)) = (toast.frame.action, toast.action_label) {
        let disabled = toast.frame.action_disabled;
        button(
            canvas,
            rect,
            theme,
            !disabled && rect.contains(mouse),
            true,
            !disabled && focus == Some(toast.frame.control_id(true)),
        );
        let foreground = if disabled {
            Theme::alpha(foreground, theme.disabled_alpha())
        } else {
            foreground
        };
        renderer.draw_single_line_aligned(
            canvas,
            label,
            theme.font_label,
            rect.with_inset((XS, 0.0)),
            foreground,
            direction,
            TextAlign::Center,
        );
    }
    if let Some(rect) = toast.frame.close {
        button(
            canvas,
            rect,
            theme,
            rect.contains(mouse),
            false,
            focus == Some(toast.frame.control_id(false)),
        );
        let (x, y) = (rect.center_x(), rect.center_y());
        let mut ink = fill(Theme::alpha(theme.on_surface, 185));
        ink.set_stroke_width(1.5);
        canvas.draw_line((x - XS, y - XS), (x + XS, y + XS), &ink);
        canvas.draw_line((x + XS, y - XS), (x - XS, y + XS), &ink);
    }
    let progress = toast.input.progress;
    if toast.input.rich && progress > 0.0 && progress < 1.0 {
        let width = (card.width() - 2.0 * MD) * progress;
        let x = card.left + direction.inline_x(card.width(), MD, width);
        canvas.draw_rect(
            Rect::from_xywh(x, card.bottom - 4.0, width, 2.0),
            &fill(Theme::alpha(accent, 170)),
        );
    }
}

fn draw_compact_surface(canvas: &Canvas, card: Rect, theme: &Theme) {
    let radius = 18.0;
    let shadow = card.with_offset((0.0, 3.0));
    canvas.draw_rrect(
        RRect::new_rect_xy(shadow, radius, radius),
        &fill(Theme::alpha(Color::BLACK, 24)),
    );
    let shape = RRect::new_rect_xy(card, radius, radius);
    canvas.draw_rrect(shape, &fill(theme.surface));
    let mut border = fill(Theme::alpha(theme.on_surface, 32));
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.0);
    canvas.draw_rrect(shape, &border);
}

fn draw_status_icon(canvas: &Canvas, rect: Rect, kind: ToastKind, color: Color) {
    let (x, y) = (rect.center_x(), rect.center_y());
    let mut stroke = fill(color);
    stroke.set_stroke_width(1.5);
    stroke.set_stroke_cap(paint::Cap::Round);
    let line = |a: (f32, f32), b: (f32, f32)| {
        canvas.draw_line((x + a.0, y + a.1), (x + b.0, y + b.1), &stroke);
    };
    let mut ring = stroke.clone();
    ring.set_style(paint::Style::Stroke);
    canvas.draw_circle((x, y), 7.0, &ring);
    match kind {
        ToastKind::Info => {
            canvas.draw_circle((x, y - 3.0), 0.85, &fill(color));
            line((0.0, 0.0), (0.0, 3.0));
        }
        ToastKind::Success => {
            line((-3.0, 0.0), (-1.0, 2.0));
            line((-1.0, 2.0), (3.0, -2.0));
        }
        ToastKind::Warning => {
            line((0.0, -3.0), (0.0, 0.0));
            canvas.draw_circle((x, y + 3.0), 0.85, &fill(color));
        }
        ToastKind::Error => {
            line((-2.0, -2.0), (2.0, 2.0));
            line((-2.0, 2.0), (2.0, -2.0));
        }
    }
}

fn accent(kind: ToastKind, theme: &Theme) -> Color {
    match kind {
        ToastKind::Info => theme.primary,
        ToastKind::Success => theme.success,
        ToastKind::Warning => Color::from_rgb(204, 160, 0),
        ToastKind::Error => theme.error,
    }
}

fn button(canvas: &Canvas, rect: Rect, theme: &Theme, hover: bool, outline: bool, focused: bool) {
    let shape = RRect::new_rect_xy(rect, theme.radius_sm, theme.radius_sm);
    if hover {
        canvas.draw_rrect(shape, &fill(Theme::alpha(theme.on_surface, 18)));
    }
    if outline {
        let mut border = fill(Theme::alpha(theme.on_surface, 46));
        border.set_style(paint::Style::Stroke);
        border.set_stroke_width(1.0);
        canvas.draw_rrect(shape, &border);
    }
    if focused {
        draw_focus_outline(canvas, rect, theme.radius_sm, theme);
    }
}

fn fill(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(color);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::widget_state::ToastState;
    use crate::{ToastActionProps, ToastContent, ToastOptions};

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18"><rect width="18" height="18" fill="#ff00ff"/></svg>"##;

    fn widget() -> Widget<'static, ()> {
        Widget::toast_with(
            true,
            ToastContent {
                title: "Event created with a long title",
                description: Some("Sunday, December 3 at 9:00 AM"),
                icon: Some(SVG),
                action_props: Some(ToastActionProps::new("Undo", ())),
            },
            ToastKind::Success,
            ToastOptions::default(),
            None,
        )
        .with_id(13)
    }

    #[test]
    fn compact_toasts_paint_distinct_status_icons_and_reserve_close_space() {
        let kinds = [
            ToastKind::Info,
            ToastKind::Success,
            ToastKind::Warning,
            ToastKind::Error,
        ];
        let states = HashMap::from([(13, WidgetState::Toast(ToastState::new(0)))]);
        let mut cache = ImageRenderCache::default();
        for viewport in [(320.0, 96.0), (800.0, 600.0)] {
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                for theme in [Theme::light(), Theme::dark()] {
                    for scale in [1.0, 1.5, 2.0] {
                        let mut glyphs = std::collections::HashSet::new();
                        for kind in kinds {
                            let widget = Widget::<()>::toast(
                                true,
                                "The calendar event could not be created at the requested time.",
                                kind,
                                ToastPosition::BottomRight,
                                0,
                                None,
                            )
                            .with_id(13);
                            let overlay = plan(&widget, &states, viewport, direction, false)
                                .pop()
                                .unwrap();
                            let card = overlay.frame.card;
                            let icon = overlay.icon.unwrap();
                            let close = overlay.frame.close.unwrap();
                            assert!(Rect::from_wh(viewport.0, viewport.1).contains(card));
                            assert_eq!(card.right, viewport.0 - LG);
                            assert!(card.contains(close) && card.contains(icon));
                            assert!(
                                !overlay.text.intersects(close) && !overlay.text.intersects(icon)
                            );
                            assert_eq!(icon.left < close.left, direction == LayoutDirection::Ltr);
                            let passive = plan(&widget, &states, viewport, direction, true)
                                .pop()
                                .unwrap();
                            assert!(passive.passive && passive.frame.close.is_none());

                            let mut surface = skia_safe::surfaces::raster_n32_premul((
                                (viewport.0 * scale) as i32,
                                (viewport.1 * scale) as i32,
                            ))
                            .unwrap();
                            surface.canvas().scale((scale, scale));
                            draw(
                                surface.canvas(),
                                &overlay,
                                &mut cache,
                                &theme,
                                scale,
                                Point::new(-1.0, -1.0),
                                Some(overlay.frame.control_id(false)),
                            );
                            let pixels = surface.peek_pixels().unwrap();
                            let pixel =
                                |x, y| pixels.get_color(((x * scale) as i32, (y * scale) as i32));
                            let glyph = (-4..=4)
                                .flat_map(|dy| (-4..=4).map(move |dx| (dx, dy)))
                                .map(|(dx, dy)| {
                                    pixel(icon.center_x() + dx as f32, icon.center_y() + dy as f32)
                                        != theme.surface
                                })
                                .collect::<Vec<_>>();
                            assert!(glyph.iter().any(|&ink| ink));
                            assert!(
                                glyphs.insert(glyph),
                                "status glyphs must be distinguishable without color"
                            );
                            assert_ne!(pixel(close.center_x(), close.center_y()), theme.surface);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn toast_controls_reflow_and_match_the_raster_in_both_directions() {
        let widget = widget();
        let states = HashMap::from([(13, WidgetState::Toast(ToastState::new(0)))]);
        for viewport in [(320.0, 140.0), (800.0, 600.0)] {
            for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                let overlay = plan(&widget, &states, viewport, direction, false)
                    .pop()
                    .unwrap();
                let card = overlay.frame.card;
                let action = overlay.frame.action.unwrap();
                let close = overlay.frame.close.unwrap();
                let icon = overlay.icon.unwrap();
                assert!(Rect::from_wh(viewport.0, viewport.1).contains(card));
                assert!(card.contains(action) && card.contains(close) && card.contains(icon));
                assert!(!action.intersects(close) && !overlay.text.intersects(action));
                assert_eq!(
                    overlay
                        .frame
                        .target_at(Point::new(action.center_x(), action.center_y())),
                    Some(overlay.frame.control_id(true))
                );
                assert_eq!(action.top > overlay.text.bottom, viewport.0 == 320.0);
                assert_eq!(icon.left < action.left, direction == LayoutDirection::Ltr);
                for theme in [Theme::light(), Theme::dark()] {
                    for scale in [1.0, 1.5, 2.0] {
                        let mut surface = skia_safe::surfaces::raster_n32_premul((
                            (viewport.0 * scale) as i32,
                            (viewport.1 * scale) as i32,
                        ))
                        .unwrap();
                        surface.canvas().scale((scale, scale));
                        draw(
                            surface.canvas(),
                            &overlay,
                            &mut ImageRenderCache::default(),
                            &theme,
                            scale,
                            Point::new(-1.0, -1.0),
                            Some(overlay.frame.control_id(true)),
                        );
                        let pixels = surface.peek_pixels().unwrap();
                        assert_eq!(
                            pixels.get_color((
                                (icon.center_x() * scale) as i32,
                                (icon.center_y() * scale) as i32
                            )),
                            Color::MAGENTA
                        );
                        assert_ne!(
                            pixels.get_color((
                                (close.center_x() * scale) as i32,
                                (close.center_y() * scale) as i32
                            )),
                            theme.surface
                        );
                    }
                }
            }
        }
    }
}
