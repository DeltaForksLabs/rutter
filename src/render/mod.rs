// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

// ============================================================
// Rutter Framework — render/mod.rs
// ============================================================

pub(crate) mod avatar;
mod badge;
mod breadcrumb;
pub(crate) mod clock;
pub(crate) mod context_menu_overlay;
mod control_icons;
pub(crate) mod counter;
mod custom;
pub(crate) mod drag_badge;
mod drawer;
pub(crate) mod dropdown_menu_overlay;
mod field;
pub mod hit_test;
pub mod image;
mod image_cache;
mod image_headers;
pub(crate) mod kbd;
pub(crate) mod menu_row;
mod menubar;
mod overlay_canvas;
mod overlay_hover;
pub mod pipeline;
pub(crate) mod rich_text;
pub(crate) mod search_overlay;
pub(crate) mod select_overlay;
mod shortcut_tooltip;
mod svg;
mod table;
mod table_of_contents;
pub mod text;
mod text_cache;
pub(crate) mod virtual_items;

#[cfg(test)]
#[path = "../../tests/unit/native_menu_render_unit_tests.rs"]
mod native_menu_render_tests;

#[cfg(test)]
#[path = "../../tests/unit/context_menu_decoration_render_unit_tests.rs"]
mod context_menu_decoration_render_tests;

#[cfg(test)]
#[path = "../../tests/unit/focus_ring_render_unit_tests.rs"]
mod focus_ring_render_tests;

#[cfg(test)]
#[path = "../../tests/unit/control_edge_render_unit_tests.rs"]
mod control_edge_render_tests;

#[cfg(test)]
#[path = "../../tests/unit/button_content_render_unit_tests.rs"]
mod button_content_render_tests;

#[cfg(test)]
#[path = "../../tests/unit/widget_spacing_unit_tests.rs"]
mod widget_spacing_tests;

#[cfg(test)]
#[path = "../../tests/unit/widget_spacing_render_unit_tests.rs"]
mod widget_spacing_review_tests;

#[cfg(test)]
mod captured_composed_tests;

#[cfg(test)]
mod captured_native_tests;
#[cfg(test)]
mod captured_pointer_tests;

#[cfg(test)]
mod captured_search_tests;
#[cfg(test)]
mod font_resource_tests;
#[cfg(test)]
mod grid_section_tests;
#[cfg(test)]
mod virtual_resource_tests;

#[cfg(test)]
use crate::layout::{build_taffy_tree_with_direction, compute_layout};
#[cfg(test)]
use std::{cell::RefCell, rc::Rc};

use std::{
    collections::{BTreeSet, HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    time::Instant,
};

use cosmic_text::{Cursor, Edit, FontSystem, LayoutRun, SwashCache, Wrap};
use skia_safe::{
    ClipOp, Color as SkiaColor, Contains, Font, Paint, Point, RRect, Rect as SkiaRect, Vector,
    canvas::Canvas, paint,
};
use taffy::Direction;
use taffy::prelude::{NodeId, TaffyTree};

use self::clock::{ClockRenderInput, draw_clock};
use self::context_menu_overlay::collect_open_context_menus;
use self::control_icons::{ControlChevronDirection, draw_control_chevron, draw_search_magnifier};
use self::counter::{CounterRenderInput, draw_counter};
use self::custom::{CustomRenderFrame, draw_custom_widget};
pub use self::image_cache::ImageRenderCache;
use self::overlay_hover::OverlayHoverInput;
use self::rich_text::RichTextDirection;
pub use self::rich_text::RichTextRenderer;
pub(crate) use self::rich_text::RichTextResources;
use self::table::{TableRenderInput, draw_table};
use self::table_of_contents::{TableOfContentsNavigationInput, draw_navigation};
use self::text::{
    BoundedTextAlignment, TextBufferCache, TextDrawInput, TextShapeRequest,
    draw_bounded_single_line_text, draw_single_line_text, draw_text_line, get_cached_font,
    measure_single_line_text,
};
use self::{
    image::{MAX_ENCODED_IMAGE_BYTES, decode_rutter_image},
    image_cache::SvgImageCacheKey,
    svg::{checked_svg_raster_size, validate_svg_source},
};
use crate::engine::widget_state::{
    VirtualGridState, WidgetState, normalize_virtual_grid_columns, virtual_grid_cell_left,
    virtual_grid_cell_width, virtual_grid_row_count,
};
use crate::i18n::LayoutDirection;
use crate::input_state::{InputWidgetState, cursor_x_in_run};
use crate::layout::{
    RutterContext, SCROLLBAR_W, VIRTUAL_GRID_GAP, build_layout_tree, compute_layout_with_renderer,
};
use crate::render::hit_test::{dialog_card_rect, modal_card_rect, popover_rect};
use crate::theme::Theme;
use crate::widget::{
    ButtonVariant, CounterConfig, CustomWidgetState, DialogAction, DialogPosition, InputState,
    KeyedVirtualItems, Orientation, ToastKind, ToastPosition, VirtualSelectionWith, Widget,
    is_interactive_virtual_item_path, pop_interactive_virtual_item_path,
    push_interactive_virtual_item_path,
};
use crate::widgets::carousel::geometry::{CarouselItemFrame, carousel_item_frames};
use crate::widgets::rich_text::OwnedRichTextSpec;
use crate::widgets::search::SEARCH_BAR_LEADING_TEXT_INSET;
use crate::widgets::table_of_contents::layout_nodes;
use winit::dpi::PhysicalSize;

const ACCORDION_HEADER_H: f32 = 44.0;
const CONTROL_ICON_TEXT_GAP: f32 = 6.0;

fn stable_bytes_hash(data: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

#[derive(Clone, Copy)]
struct ToastOverlay<'a> {
    message: &'a str,
    kind: ToastKind,
    position: ToastPosition,
    progress: f32,
    created_at: Instant,
}

/// The menu rendered in a separate native surface, if one is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeMenuKind {
    Dropdown(u64),
    Context(u64),
}

fn color_luminance(color: SkiaColor) -> f32 {
    let channel = |value: u8| {
        let srgb = value as f32 / 255.0;
        if srgb <= 0.04045 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    };

    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

fn outset_rect(rect: SkiaRect, amount: f32) -> SkiaRect {
    SkiaRect::from_xywh(
        rect.left - amount,
        rect.top - amount,
        rect.width() + amount * 2.0,
        rect.height() + amount * 2.0,
    )
}

fn draw_focus_outline_with_colors(
    canvas: &Canvas,
    rect: SkiaRect,
    radius: f32,
    accent: SkiaColor,
    background: SkiaColor,
) {
    let outer_color = if color_luminance(background) > 0.5 {
        Theme::alpha(SkiaColor::BLACK, 210)
    } else {
        Theme::alpha(SkiaColor::WHITE, 230)
    };

    let mut outer = Paint::default();
    outer.set_style(paint::Style::Stroke);
    outer.set_stroke_width(2.0);
    outer.set_color(outer_color);
    outer.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(outset_rect(rect, 0.75), radius + 0.75, radius + 0.75),
        &outer,
    );

    let mut inner = Paint::default();
    inner.set_style(paint::Style::Stroke);
    inner.set_stroke_width(1.0);
    inner.set_color(Theme::alpha(accent, 235));
    inner.set_anti_alias(true);
    canvas.draw_rrect(RRect::new_rect_xy(rect, radius, radius), &inner);
}

fn draw_focus_outline(canvas: &Canvas, rect: SkiaRect, radius: f32, theme: &Theme) {
    draw_focus_outline_with_colors(canvas, rect, radius, theme.primary, theme.surface);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_widgets<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    widget: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse_pos: Point,
    focused_id: Option<u64>,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
) {
    let mut image_cache = ImageRenderCache::default();
    draw_widgets_with_cache(
        canvas,
        taffy,
        node,
        widget,
        fs,
        swash,
        mouse_pos,
        focused_id,
        input_states,
        widget_states,
        font_cache,
        text_cache,
        &mut image_cache,
        cursor_visible,
        theme,
        scale,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_widgets_with_cache<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    widget: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse_pos: Point,
    focused_id: Option<u64>,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
) {
    let custom_widget_states = HashMap::new();
    draw_widgets_with_cache_and_custom_state(
        canvas,
        taffy,
        node,
        widget,
        fs,
        swash,
        mouse_pos,
        focused_id.into(),
        input_states,
        widget_states,
        &custom_widget_states,
        font_cache,
        text_cache,
        image_cache,
        cursor_visible,
        theme,
        scale,
        None,
        None,
    );
}

/// A routed paint target, with shortcut hints independent of ordinary focus effects.
#[derive(Clone, Copy)]
pub(crate) struct PaintFocus {
    pub(crate) widget: Option<u64>,
    pub(crate) shortcut_hint: bool,
}

impl From<Option<u64>> for PaintFocus {
    fn from(widget: Option<u64>) -> Self {
        Self {
            widget,
            shortcut_hint: true,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_widgets_with_cache_and_custom_state<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    widget: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse_pos: Point,
    focus: PaintFocus,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    custom_widget_states: &HashMap<u64, CustomWidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
    native_menu: Option<NativeMenuKind>,
    native_layout: Option<&(
        NativeMenuKind,
        Vec<crate::widgets::dropdown_menu::DropdownMenuSurface>,
    )>,
) {
    let focused_id = focus.widget;
    image_cache.exposed_combo_box =
        select_overlay::collector::collect_open_search_overlays_with_resources(
            widget,
            taffy,
            node,
            widget_states,
            input_states,
            focused_id,
            overlay_canvas::logical_canvas_size(canvas, scale),
            &RichTextResources::new(Some(image_cache.rich_text_renderer())),
        )
        .into_iter()
        .find(|overlay| overlay.combo_box)
        .map(|overlay| overlay.id);
    // Image-only or closed-menu scenes do not need a system font merely to
    // compute context-menu coverage. Resolve it only for retained open menus.
    let context_font = widget_states
        .values()
        .any(|state| state.as_context_menu().is_some_and(|menu| menu.is_open))
        .then(|| get_cached_font(font_cache, "sans-serif", theme.font_body));
    let hover_routes = overlay_hover::overlay_hover_routes_with_native(
        OverlayHoverInput {
            taffy,
            root: node,
            widget,
            widget_states,
            input_states,
            focused_id,
            mouse: mouse_pos,
            viewport: overlay_canvas::logical_canvas_size(canvas, scale),
            context_font: context_font.as_ref(),
            direction: node_layout_direction(taffy, node),
        },
        native_layout,
        Some(image_cache.rich_text_renderer()),
    );
    let mut path = Vec::new();
    draw_widgets_impl(
        canvas,
        taffy,
        node,
        widget,
        fs,
        swash,
        hover_routes.base.mouse,
        PaintFocus {
            widget: hover_routes.base.focused_id,
            ..focus
        },
        hover_routes.base.shows_interaction_effects,
        input_states,
        widget_states,
        custom_widget_states,
        font_cache,
        text_cache,
        image_cache,
        cursor_visible,
        theme,
        scale,
        &mut path,
    );
    let mut path = Vec::new();
    draw_popover_overlays(
        canvas,
        taffy,
        node,
        widget,
        fs,
        swash,
        hover_routes.popover.mouse,
        PaintFocus {
            widget: hover_routes.popover.focused_id,
            ..focus
        },
        hover_routes.popover.shows_interaction_effects,
        input_states,
        widget_states,
        custom_widget_states,
        font_cache,
        text_cache,
        image_cache,
        cursor_visible,
        theme,
        scale,
        &mut path,
        Point::new(0.0, 0.0),
    );
    select_overlay::draw_select_overlays(select_overlay::SelectOverlayDrawInput {
        canvas,
        taffy,
        root: node,
        widget,
        widget_states,
        mouse: hover_routes.select.mouse,
        shows_interaction_effects: hover_routes.select.shows_interaction_effects,
        font_cache: &mut *font_cache,
        theme,
        scale,
    });
    // Suggestions stay above Select/popover content but below command
    // dropdowns, matching the pointer-routing priority in the runner.
    search_overlay::draw_search_overlays(search_overlay::SearchOverlayDrawInput {
        canvas,
        taffy,
        root: node,
        widget,
        widget_states,
        input_states,
        focused_id,
        mouse: hover_routes.search.mouse,
        shows_interaction_effects: hover_routes.search.shows_interaction_effects,
        paragraph_renderer: image_cache.rich_text_renderer(),
        theme,
        scale,
    });
    dropdown_menu_overlay::draw_dropdown_menu_overlays(
        canvas,
        taffy,
        node,
        widget,
        widget_states,
        hover_routes.dropdown.mouse,
        hover_routes.dropdown.shows_interaction_effects,
        font_cache,
        theme,
        scale,
        native_menu,
        image_cache,
    );
    draw_toast_overlays(canvas, widget, widget_states, font_cache, theme, scale);
    if let Some(context_font) = context_font.as_ref() {
        draw_context_menu_overlays(
            canvas,
            widget,
            widget_states,
            hover_routes.context_menu.mouse,
            context_font,
            image_cache,
            theme,
            scale,
            native_menu,
            node_layout_direction(taffy, node),
        );
    }
    text_cache.clear_transient_buffer();
}

fn draw_toast_overlays<'w, Msg>(
    canvas: &Canvas,
    widget: &Widget<'w, Msg>,
    widget_states: &HashMap<u64, WidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    theme: &Theme,
    scale: f32,
) {
    let mut toasts = Vec::new();
    let mut path = Vec::new();
    collect_visible_toasts(widget, widget_states, &mut path, &mut toasts);
    if toasts.is_empty() {
        return;
    }

    toasts.sort_by_key(|toast| toast.created_at);

    let dims = canvas.image_info().dimensions();
    let viewport_size = (
        dims.width as f32 / scale.max(f32::EPSILON),
        dims.height as f32 / scale.max(f32::EPSILON),
    );

    let mut top_left = 0;
    let mut top_right = 0;
    let mut bottom_right = 0;
    let mut bottom_left = 0;

    canvas.save();
    canvas.reset_matrix();
    canvas.scale((scale, scale));
    for toast in toasts {
        let index = match toast.position {
            ToastPosition::TopLeft => {
                let index = top_left;
                top_left += 1;
                index
            }
            ToastPosition::TopRight => {
                let index = top_right;
                top_right += 1;
                index
            }
            ToastPosition::BottomRight => {
                let index = bottom_right;
                bottom_right += 1;
                index
            }
            ToastPosition::BottomLeft => {
                let index = bottom_left;
                bottom_left += 1;
                index
            }
        };
        draw_toast(ToastRenderInput {
            canvas,
            message: toast.message,
            kind: toast.kind,
            position: toast.position,
            progress: toast.progress,
            size: viewport_size,
            index,
            font_cache: &mut *font_cache,
            theme,
        });
    }
    canvas.restore();
}

#[allow(clippy::too_many_arguments)]
fn draw_popover_overlays<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    widget: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse_pos: Point,
    focus: PaintFocus,
    shows_interaction_effects: bool,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    custom_widget_states: &HashMap<u64, CustomWidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
    path: &mut Vec<usize>,
    abs: Point,
) {
    let widget = widget.without_direction_provider();
    let Ok(layout) = taffy.layout(node) else {
        return;
    };
    let abs_pos = Point::new(abs.x + layout.location.x, abs.y + layout.location.y);
    match widget {
        Widget::Popover {
            anchor, content, ..
        } => {
            let resolved_id = widget.resolved_id(path).unwrap();
            let Ok(node_children) = taffy.children(node) else {
                return;
            };

            if let Some(anchor_node) = node_children.first().copied() {
                path.push(0);
                draw_popover_overlays(
                    canvas,
                    taffy,
                    anchor_node,
                    anchor,
                    fs,
                    swash,
                    mouse_pos,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                    abs_pos,
                );
                path.pop();
            }

            let Some(popover) = widget_states
                .get(&resolved_id)
                .and_then(|state| state.as_popover())
            else {
                return;
            };
            if !popover.is_open {
                return;
            }

            let Some(popup_node) = node_children.get(1).copied() else {
                return;
            };
            let Ok(popup_layout) = taffy.layout(popup_node) else {
                return;
            };
            let Some(content_node) = taffy
                .children(popup_node)
                .ok()
                .and_then(|ids| ids.first().copied())
            else {
                return;
            };

            let dims = canvas.image_info().dimensions();
            let viewport_size = (
                dims.width as f32 / scale.max(f32::EPSILON),
                dims.height as f32 / scale.max(f32::EPSILON),
            );
            let anchor_rect = SkiaRect::from_xywh(
                popover.anchor_x,
                popover.anchor_y,
                popover.anchor_w,
                popover.anchor_h,
            );
            let rect = popover_rect(
                anchor_rect,
                (popup_layout.size.width, popup_layout.size.height),
                viewport_size,
            );

            draw_popover_surface(canvas, rect, theme);
            canvas.save();
            canvas.clip_rect(rect, None, true);
            canvas.translate((rect.left, rect.top));
            path.push(1);
            draw_widgets_impl(
                canvas,
                taffy,
                content_node,
                content,
                fs,
                swash,
                Point::new(mouse_pos.x - rect.left, mouse_pos.y - rect.top),
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
            );
            draw_popover_overlays(
                canvas,
                taffy,
                content_node,
                content,
                fs,
                swash,
                Point::new(mouse_pos.x - rect.left, mouse_pos.y - rect.top),
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
                Point::new(rect.left, rect.top),
            );
            path.pop();
            canvas.restore();
        }
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            let Ok(ids) = taffy.children(node) else {
                return;
            };
            for (index, child) in children.iter().enumerate() {
                if let Some(child_node) = ids.get(index).copied() {
                    path.push(index);
                    draw_popover_overlays(
                        canvas,
                        taffy,
                        child_node,
                        child,
                        fs,
                        swash,
                        mouse_pos,
                        focus,
                        shows_interaction_effects,
                        input_states,
                        widget_states,
                        custom_widget_states,
                        font_cache,
                        text_cache,
                        image_cache,
                        cursor_visible,
                        theme,
                        scale,
                        path,
                        abs_pos,
                    );
                    path.pop();
                }
            }
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ScrollView { child, .. } => {
            if let Some(child_node) = taffy
                .children(node)
                .ok()
                .and_then(|ids| ids.first().copied())
            {
                path.push(0);
                draw_popover_overlays(
                    canvas,
                    taffy,
                    child_node,
                    child,
                    fs,
                    swash,
                    mouse_pos,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                    abs_pos,
                );
                path.pop();
            }
        }
        Widget::TableOfContents { child, .. } => {
            let Some(nodes) = layout_nodes(taffy, node) else {
                return;
            };
            let Ok(viewport) = taffy.layout(nodes.viewport) else {
                return;
            };
            let table_id = widget.resolved_id(path).unwrap();
            let offset_y = widget_states
                .get(&table_id)
                .and_then(WidgetState::as_scroll)
                .map(|state| state.offset_y)
                .unwrap_or(0.0);
            path.push(0);
            draw_popover_overlays(
                canvas,
                taffy,
                nodes.content,
                child,
                fs,
                swash,
                mouse_pos,
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
                Point::new(
                    abs_pos.x + viewport.location.x,
                    abs_pos.y + viewport.location.y - offset_y,
                ),
            );
            path.pop();
        }
        Widget::Accordion {
            expanded, child, ..
        } => {
            if !expanded {
                return;
            }
            if let Some(child_node) = taffy
                .children(node)
                .ok()
                .and_then(|ids| ids.first().copied())
            {
                path.push(0);
                draw_popover_overlays(
                    canvas,
                    taffy,
                    child_node,
                    child,
                    fs,
                    swash,
                    mouse_pos,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                    abs_pos,
                );
                path.pop();
            }
        }
        Widget::Drawer {
            open: true, child, ..
        } => {
            if let Some(panel) = crate::widget::drawer::DrawerPanel::get(taffy, node, abs_pos) {
                path.push(0);
                draw_popover_overlays(
                    canvas,
                    taffy,
                    panel.content_node,
                    child,
                    fs,
                    swash,
                    mouse_pos,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                    panel.body_origin(),
                );
                path.pop();
            }
        }
        Widget::Modal { visible, child, .. } | Widget::Dialog { visible, child, .. } => {
            if !visible {
                return;
            }
            if let Some(child_node) = taffy
                .children(node)
                .ok()
                .and_then(|ids| ids.first().copied())
            {
                path.push(0);
                draw_popover_overlays(
                    canvas,
                    taffy,
                    child_node,
                    child,
                    fs,
                    swash,
                    mouse_pos,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                    abs_pos,
                );
                path.pop();
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_context_menu_overlays<'w, Msg>(
    canvas: &Canvas,
    widget: &Widget<'w, Msg>,
    widget_states: &HashMap<u64, WidgetState>,
    mouse_pos: Point,
    font: &Font,
    image_cache: &mut ImageRenderCache,
    theme: &Theme,
    scale: f32,
    native_menu: Option<NativeMenuKind>,
    direction: LayoutDirection,
) {
    let overlays = collect_open_context_menus(widget, widget_states, direction);
    if overlays.is_empty() {
        return;
    }

    let dims = canvas.image_info().dimensions();
    let viewport_size = (
        dims.width as f32 / scale.max(f32::EPSILON),
        dims.height as f32 / scale.max(f32::EPSILON),
    );

    canvas.save();
    canvas.reset_matrix();
    canvas.scale((scale, scale));
    for overlay in overlays {
        if native_menu == Some(NativeMenuKind::Context(overlay.id)) {
            continue;
        }
        dropdown_menu_overlay::draw_context_menu(
            canvas,
            &overlay,
            viewport_size,
            mouse_pos,
            font,
            image_cache,
            theme,
            scale,
        );
    }
    canvas.restore();
}

fn collect_visible_toasts<'w, Msg>(
    widget: &Widget<'w, Msg>,
    widget_states: &HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
    out: &mut Vec<ToastOverlay<'w>>,
) {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::Toast {
            visible,
            message,
            kind,
            position,
            ..
        } => {
            let resolved_id = widget.resolved_id(path).unwrap();
            let Some(toast) = widget_states
                .get(&resolved_id)
                .and_then(|state| state.as_toast())
            else {
                return;
            };
            if *visible && toast.visible && !toast.is_expired() {
                out.push(ToastOverlay {
                    message,
                    kind: *kind,
                    position: *position,
                    progress: toast.progress(),
                    created_at: toast.created_at,
                });
            }
        }
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                collect_visible_toasts(child, widget_states, path, out);
                path.pop();
            }
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. } => {
            path.push(0);
            collect_visible_toasts(child, widget_states, path, out);
            path.pop();
        }
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            path.push(0);
            collect_visible_toasts(anchor, widget_states, path, out);
            path.pop();
            if *open {
                path.push(1);
                collect_visible_toasts(content, widget_states, path, out);
                path.pop();
            }
        }
        Widget::Accordion {
            expanded: true,
            child,
            ..
        } => {
            path.push(0);
            collect_visible_toasts(child, widget_states, path, out);
            path.pop();
        }
        Widget::Modal {
            visible: true,
            child,
            ..
        }
        | Widget::Drawer {
            open: true, child, ..
        } => {
            path.push(0);
            collect_visible_toasts(child, widget_states, path, out);
            path.pop();
        }
        _ => {}
    }
}

/// Clears a popup frame to transparent and paints only its menu in parent layout coordinates.
///
/// A popup's rectangular bounds can include gaps between submenu panels. Clearing
/// them every frame preserves the parent underneath and removes closed submenus.
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(crate) fn draw_native_menu<Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget: &Widget<'_, Msg>,
    states: &HashMap<u64, WidgetState>,
    menu: NativeMenuKind,
    origin: Point,
    viewport: (f32, f32),
    mouse: Point,
    fonts: &mut HashMap<(String, u32), Font>,
    image_cache: &mut ImageRenderCache,
    theme: &Theme,
    scale: f32,
    direction: LayoutDirection,
) {
    draw_native_menu_with_surfaces(
        canvas,
        taffy,
        root,
        widget,
        states,
        menu,
        origin,
        viewport,
        mouse,
        fonts,
        image_cache,
        theme,
        scale,
        direction,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_native_menu_with_surfaces<Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    root: NodeId,
    widget: &Widget<'_, Msg>,
    states: &HashMap<u64, WidgetState>,
    menu: NativeMenuKind,
    origin: Point,
    viewport: (f32, f32),
    mouse: Point,
    fonts: &mut HashMap<(String, u32), Font>,
    image_cache: &mut ImageRenderCache,
    theme: &Theme,
    scale: f32,
    direction: LayoutDirection,
    surfaces: Option<&[crate::widgets::dropdown_menu::DropdownMenuSurface]>,
) {
    canvas.restore_to_count(1);
    canvas.clear(SkiaColor::TRANSPARENT);
    canvas.save();
    canvas.reset_matrix();
    canvas.scale((scale, scale));
    canvas.translate((-origin.x, -origin.y));
    match menu {
        NativeMenuKind::Dropdown(id) => {
            let overlays = select_overlay::collector::collect_open_dropdown_overlays_with_resources(
                widget,
                taffy,
                root,
                states,
                viewport,
                &RichTextResources::new(Some(image_cache.rich_text_renderer())),
            );
            dropdown_menu_overlay::draw_native_dropdown(
                canvas,
                &overlays,
                id,
                viewport,
                mouse,
                fonts,
                theme,
                surfaces,
                image_cache,
                scale,
            );
        }
        NativeMenuKind::Context(id) => {
            let overlays = collect_open_context_menus(widget, states, direction);
            if let Some(overlay) = overlays.iter().find(|overlay| overlay.id == id) {
                let font = get_cached_font(fonts, "sans-serif", theme.font_body);
                dropdown_menu_overlay::draw_context_menu_with_surfaces(
                    canvas,
                    overlay,
                    viewport,
                    mouse,
                    &font,
                    image_cache,
                    theme,
                    scale,
                    surfaces,
                );
            }
        }
    }
    canvas.restore();
}

#[allow(clippy::too_many_arguments)]
fn draw_widgets_impl<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    widget: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse_pos: Point,
    focus: PaintFocus,
    shows_interaction_effects: bool,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    custom_widget_states: &HashMap<u64, CustomWidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
    path: &mut Vec<usize>,
) {
    let widget = widget.without_direction_provider();
    if let Widget::Disabled { child } = widget {
        // Fade the composited subtree rather than individual primitives, so
        // overlapping text and backgrounds retain their relative contrast.
        canvas.save_layer_alpha(None, theme.disabled_alpha().into());
        draw_widgets_impl(
            canvas,
            taffy,
            node,
            child,
            fs,
            swash,
            mouse_pos,
            None.into(),
            false,
            input_states,
            widget_states,
            custom_widget_states,
            font_cache,
            text_cache,
            image_cache,
            false,
            theme,
            scale,
            path,
        );
        canvas.restore();
        return;
    }
    let layout = taffy.layout(node).unwrap();
    let pos = Point::new(layout.location.x, layout.location.y);
    let size = (layout.size.width, layout.size.height);
    let local_mouse = Point::new(mouse_pos.x - pos.x, mouse_pos.y - pos.y);
    let resolved_id = widget.resolved_id(path);
    let focused_id = focus.widget;
    let is_focused = focused_id == widget.keyboard_focus_id(path);

    canvas.save();
    canvas.translate((pos.x, pos.y));

    match widget {
        Widget::Disabled { .. } => unreachable!("disabled subtree handled before drawing"),
        Widget::DirectionProvider { .. } => unreachable!("direction was resolved by layout"),
        Widget::Avatar {
            avatar, entries, ..
        } => {
            let bounds =
                crate::widgets::avatar::face_rect(avatar::content_rect(layout), avatar.diameter());
            avatar::draw(avatar::AvatarPaint {
                canvas,
                cache: image_cache,
                avatar,
                bounds,
                theme,
                direction: if taffy.style(node).unwrap().direction == Direction::Rtl {
                    LayoutDirection::Rtl
                } else {
                    LayoutDirection::Ltr
                },
                focused: entries.is_some()
                    && focused_id.is_some()
                    && is_focused
                    && shows_interaction_effects,
            });
        }
        Widget::AvatarGroup { group, .. } => {
            let bounds = avatar::content_rect(layout);
            let direction = if taffy.style(node).unwrap().direction == Direction::Rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            canvas.save();
            canvas.clip_rect(bounds, None, false);
            let context = group.context();
            for (index, member) in group
                .members()
                .iter()
                .take(group.visible_count())
                .enumerate()
            {
                avatar::draw(avatar::AvatarPaint {
                    canvas,
                    cache: image_cache,
                    avatar: member.avatar(),
                    bounds: context.rect(index, bounds, direction),
                    theme,
                    direction,
                    focused: false,
                });
            }
            if group.shows_counter() {
                avatar::draw_counter(
                    canvas,
                    image_cache,
                    &format!("+{}", group.omitted_count()),
                    context.rect(group.visible_count(), bounds, direction),
                    theme,
                    direction,
                );
            }
            canvas.restore();
        }
        Widget::Badge { badge, .. } => {
            let bounds = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1);
            let content = SkiaRect::new(
                layout.padding.left + layout.border.left,
                layout.padding.top + layout.border.top,
                (size.0 - layout.padding.right - layout.border.right)
                    .max(layout.padding.left + layout.border.left),
                (size.1 - layout.padding.bottom - layout.border.bottom)
                    .max(layout.padding.top + layout.border.top),
            );
            let angle = widget_states
                .get(&resolved_id.unwrap())
                .and_then(|state| state.as_anim())
                .map(|anim| anim.angle)
                .unwrap_or(0.0);
            badge::draw(badge::BadgePaint {
                canvas,
                cache: image_cache,
                badge,
                bounds,
                content,
                theme,
                direction: if taffy.style(node).unwrap().direction == Direction::Rtl {
                    LayoutDirection::Rtl
                } else {
                    LayoutDirection::Ltr
                },
                mouse: local_mouse,
                focused: focused_id.is_some() && is_focused,
                effects: shows_interaction_effects,
                angle,
                scale,
            });
        }
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            let ids = taffy.children(node).unwrap();
            for (i, child) in children.iter().enumerate() {
                path.push(i);
                draw_widgets_impl(
                    canvas,
                    taffy,
                    ids[i],
                    child,
                    fs,
                    swash,
                    local_mouse,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                );
                path.pop();
            }
        }
        Widget::Container {
            child,
            color,
            radius,
            ..
        } => {
            if let Some(c) = color {
                let mut p = Paint::default();
                p.set_color(*c);
                p.set_anti_alias(true);
                canvas.draw_rrect(rrect(size, *radius), &p);
            }
            let clips_child = begin_rounded_container_clip(canvas, size, *radius);
            let ids = taffy.children(node).unwrap();
            path.push(0);
            draw_widgets_impl(
                canvas,
                taffy,
                ids[0],
                child,
                fs,
                swash,
                local_mouse,
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
            );
            path.pop();
            if clips_child {
                canvas.restore();
            }
        }
        Widget::PointerRegion { child, .. } | Widget::PointerRegionWith { child, .. } => {
            let ids = taffy.children(node).unwrap();
            path.push(0);
            draw_widgets_impl(
                canvas,
                taffy,
                ids[0],
                child,
                fs,
                swash,
                local_mouse,
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
            );
            path.pop();
        }
        Widget::ScrollView { child, .. } => {
            let resolved_id = resolved_id.unwrap();
            let scroll_state = widget_states.get(&resolved_id).and_then(|s| s.as_scroll());
            let offset_y = scroll_state.map(|s| s.offset_y).unwrap_or(0.0);
            let content_h = scroll_state.map(|s| s.content_height).unwrap_or(0.0);
            canvas.save();
            canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);
            canvas.translate((0.0, -offset_y));
            let ids = taffy.children(node).unwrap();
            path.push(0);
            draw_widgets_impl(
                canvas,
                taffy,
                ids[0],
                child,
                fs,
                swash,
                Point::new(local_mouse.x, local_mouse.y + offset_y),
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
            );
            path.pop();
            canvas.restore();
            if content_h > size.1 {
                draw_scrollbar(canvas, size, scroll_state, theme);
            }
        }
        Widget::TableOfContents { child, .. } => {
            let table_id = resolved_id.unwrap();
            draw_navigation(TableOfContentsNavigationInput {
                canvas,
                taffy,
                table_node: node,
                table: widget,
                content: child,
                mouse: local_mouse,
                focused_id,
                shows_interaction_effects,
                font_cache,
                theme,
                path,
            });
            draw_table_of_contents_content(
                canvas,
                taffy,
                node,
                child,
                fs,
                swash,
                local_mouse,
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
                table_id,
            );
        }
        Widget::Tooltip { child, text, .. } | Widget::TooltipWithKbd { child, text, .. } => {
            let child_node = taffy.children(node).unwrap()[0];
            path.push(0);
            draw_widgets_impl(
                canvas,
                taffy,
                child_node,
                child,
                fs,
                swash,
                local_mouse,
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                path,
            );
            match widget {
                Widget::Tooltip { .. } => {
                    let rect = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1);
                    if rect.contains(local_mouse) {
                        draw_tooltip_popup(canvas, text, local_mouse, font_cache, theme);
                    }
                }
                Widget::TooltipWithKbd { keys, .. }
                    if shows_interaction_effects && !child.is_disabled() =>
                {
                    let focused = focus.shortcut_hint
                        && focused_id.is_some()
                        && focused_id == child.without_direction_provider().keyboard_focus_id(path);
                    let layout = taffy.layout(child_node).unwrap();
                    let anchor = SkiaRect::from_xywh(
                        layout.location.x,
                        layout.location.y,
                        layout.size.width,
                        layout.size.height,
                    );
                    if let Some(anchor) =
                        shortcut_tooltip::Anchor::visible(canvas, anchor, local_mouse, focused)
                    {
                        shortcut_tooltip::draw(
                            canvas,
                            image_cache.rich_text_renderer(),
                            anchor,
                            text,
                            *keys,
                            node_layout_direction(taffy, node),
                            theme,
                        );
                    }
                }
                _ => {}
            }
            path.pop();
        }
        Widget::ContextMenu { child, .. } => {
            let ids = taffy.children(node).unwrap();
            if !ids.is_empty() {
                path.push(0);
                draw_widgets_impl(
                    canvas,
                    taffy,
                    ids[0],
                    child,
                    fs,
                    swash,
                    local_mouse,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                );
                path.pop();
            }
        }
        Widget::Popover { anchor, .. } => {
            let ids = taffy.children(node).unwrap();
            if let Some(anchor_node) = ids.first().copied() {
                path.push(0);
                draw_widgets_impl(
                    canvas,
                    taffy,
                    anchor_node,
                    anchor,
                    fs,
                    swash,
                    local_mouse,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                );
                path.pop();
            }
        }
        Widget::Button {
            text,
            color,
            variant,
            ..
        } => draw_text_button(TextButtonRenderInput {
            canvas,
            text,
            color: *color,
            variant: *variant,
            is_focused,
            size,
            mouse: local_mouse,
            font_cache,
            theme,
        }),
        Widget::ButtonContent {
            child,
            color,
            variant,
            ..
        } => {
            draw_button_frame(
                canvas,
                *color,
                *variant,
                is_focused,
                size,
                local_mouse,
                theme,
            );
            let ids = taffy.children(node).unwrap();
            if let Some(child_node) = ids.first().copied() {
                // Uncolored content uses the same foreground as a text button,
                // including selected/primary contrast and muted text variants.
                let content_theme = Theme {
                    on_surface: button_text_color(
                        *color,
                        *variant,
                        button_hovered(size, local_mouse),
                        theme,
                    ),
                    ..theme.clone()
                };
                path.push(0);
                draw_widgets_impl(
                    canvas,
                    taffy,
                    child_node,
                    child,
                    fs,
                    swash,
                    local_mouse,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    &content_theme,
                    scale,
                    path,
                );
                path.pop();
            }
        }
        Widget::TextInput {
            label,
            placeholder,
            state,
            error_msg,
            is_password,
            ..
        }
        | Widget::TextInputWith {
            label,
            placeholder,
            state,
            error_msg,
            is_password,
            ..
        }
        | Widget::TextInputWithKbd {
            label,
            placeholder,
            state,
            error_msg,
            is_password,
            ..
        } => {
            let input = TextInputRenderInput {
                canvas,
                paragraph_renderer: image_cache.rich_text_renderer(),
                fs,
                swash,
                font_cache,
                text_cache,
                theme,
                scale,
                size,
                is_focused,
                label,
                placeholder,
                state: *state,
                error_msg: error_msg.as_deref(),
                is_password: *is_password,
                input_state: input_states.get(&resolved_id.unwrap()),
                cursor_visible,
                shows_interaction_effects,
                is_multiline: false,
                leading_text_inset: 0.0,
                direction: node_layout_direction(taffy, node),
            };
            if let Widget::TextInputWithKbd { keys, .. } = widget {
                draw_text_input_with_kbd(input, *keys);
            } else {
                draw_text_input(input);
            }
        }
        Widget::ComboBox {
            label,
            placeholder,
            state,
            error_msg,
            ..
        }
        | Widget::ComboBoxWith {
            label,
            placeholder,
            state,
            error_msg,
            ..
        } => draw_combo_box(
            TextInputRenderInput {
                canvas,
                paragraph_renderer: image_cache.rich_text_renderer(),
                fs,
                swash,
                font_cache,
                text_cache,
                theme,
                scale,
                size,
                is_focused,
                label,
                placeholder,
                state: *state,
                error_msg: error_msg.as_deref(),
                is_password: false,
                input_state: input_states.get(&resolved_id.unwrap()),
                cursor_visible,
                shows_interaction_effects,
                is_multiline: false,
                leading_text_inset: 0.0,
                direction: node_layout_direction(taffy, node),
            },
            image_cache.exposed_combo_box == resolved_id,
        ),
        Widget::TextArea {
            label,
            placeholder,
            state,
            error_msg,
            ..
        }
        | Widget::TextAreaWith {
            label,
            placeholder,
            state,
            error_msg,
            ..
        } => draw_text_input(TextInputRenderInput {
            canvas,
            paragraph_renderer: image_cache.rich_text_renderer(),
            fs,
            swash,
            font_cache,
            text_cache,
            theme,
            scale,
            size,
            is_focused,
            label,
            placeholder,
            state: *state,
            error_msg: error_msg.as_deref(),
            is_password: false,
            input_state: input_states.get(&resolved_id.unwrap()),
            cursor_visible,
            shows_interaction_effects,
            is_multiline: true,
            leading_text_inset: 0.0,
            direction: node_layout_direction(taffy, node),
        }),
        Widget::SearchBar { placeholder, .. } | Widget::SearchBarWith { placeholder, .. } => {
            draw_search_bar(TextInputRenderInput {
                canvas,
                paragraph_renderer: image_cache.rich_text_renderer(),
                fs,
                swash,
                font_cache,
                text_cache,
                theme,
                scale,
                size,
                is_focused,
                label: "",
                placeholder,
                state: InputState::Idle,
                error_msg: None,
                is_password: false,
                input_state: input_states.get(&resolved_id.unwrap()),
                cursor_visible,
                shows_interaction_effects,
                is_multiline: false,
                leading_text_inset: SEARCH_BAR_LEADING_TEXT_INSET,
                direction: node_layout_direction(taffy, node),
            })
        }
        Widget::Checkbox { checked, label, .. } | Widget::CheckboxWith { checked, label, .. } => {
            draw_checkbox(
                *checked,
                LabeledControlRenderInput {
                    canvas,
                    label,
                    direction: node_layout_direction(taffy, node),
                    is_focused,
                    size,
                    mouse: local_mouse,
                    font_cache,
                    theme,
                },
            )
        }
        Widget::Switch { checked, .. } | Widget::SwitchWith { checked, .. } => draw_switch(
            canvas,
            *checked,
            is_focused,
            size,
            local_mouse,
            theme,
            node_layout_direction(taffy, node),
        ),
        Widget::Radio {
            selected, label, ..
        }
        | Widget::RadioWith {
            selected, label, ..
        } => draw_radio(
            *selected,
            LabeledControlRenderInput {
                canvas,
                label,
                direction: node_layout_direction(taffy, node),
                is_focused,
                size,
                mouse: local_mouse,
                font_cache,
                theme,
            },
        ),
        Widget::Slider {
            value, min, max, ..
        }
        | Widget::SliderWith {
            value, min, max, ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let dragging = shows_interaction_effects
                && widget_states
                    .get(&resolved_id)
                    .and_then(|state| state.as_slider())
                    .is_some_and(|state| state.dragging);
            draw_slider(SliderRenderInput {
                canvas,
                value: *value,
                min: *min,
                max: *max,
                direction: node_layout_direction(taffy, node),
                is_focused,
                size,
                mouse: local_mouse,
                is_dragging: dragging,
                theme,
            });
        }
        Widget::Counter { config, .. } => {
            let (can_decrement, can_increment) = match config {
                CounterConfig::Integer(parameters) => (
                    parameters.min <= parameters.max && parameters.value > parameters.min,
                    parameters.min <= parameters.max && parameters.value < parameters.max,
                ),
                CounterConfig::Float(parameters) => {
                    let valid = crate::widget::validate_counter(
                        parameters.value,
                        parameters.min,
                        parameters.max,
                        parameters.step,
                    )
                    .is_ok();
                    (
                        valid && parameters.value > parameters.min,
                        valid && parameters.value < parameters.max,
                    )
                }
                CounterConfig::IntegerWith(parameters) => (
                    parameters.min <= parameters.max && parameters.value > parameters.min,
                    parameters.min <= parameters.max && parameters.value < parameters.max,
                ),
                CounterConfig::FloatWith(parameters) => {
                    let valid = crate::widget::validate_counter(
                        parameters.value,
                        parameters.min,
                        parameters.max,
                        parameters.step,
                    )
                    .is_ok();
                    (
                        valid && parameters.value > parameters.min,
                        valid && parameters.value < parameters.max,
                    )
                }
            };
            draw_counter(CounterRenderInput {
                canvas,
                value_text: &config.value().to_string(),
                can_decrement,
                can_increment,
                direction: node_layout_direction(taffy, node),
                is_focused,
                size,
                mouse: local_mouse,
                font_cache,
                theme,
            });
        }
        Widget::Clock {
            time_zone, config, ..
        } => draw_clock(ClockRenderInput {
            canvas,
            time_zone: *time_zone,
            config: *config,
            size,
            font_cache,
            theme,
        }),
        Widget::ProgressBar {
            value,
            indeterminate,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let anim_offset = if *indeterminate {
                widget_states
                    .get(&resolved_id)
                    .and_then(|s| s.as_anim())
                    .map(|a| a.anim_offset)
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            draw_progress_bar(
                canvas,
                *value,
                *indeterminate,
                anim_offset,
                size,
                theme,
                node_layout_direction(taffy, node),
            );
        }
        Widget::Spinner { .. } => {
            let resolved_id = resolved_id.unwrap();
            let angle = widget_states
                .get(&resolved_id)
                .and_then(|s| s.as_anim())
                .map(|a| a.angle)
                .unwrap_or(0.0);
            draw_spinner(canvas, angle, size, theme);
        }
        Widget::Image { data, radius, .. } => {
            draw_image(canvas, data, size, *radius, scale, image_cache)
        }
        Widget::Divider { orientation, .. } => draw_divider(canvas, *orientation, size, theme),
        Widget::Custom { widget, style, .. } => {
            let empty_state = CustomWidgetState::default();
            let runtime_state = custom_widget_states
                .get(&resolved_id.unwrap())
                .unwrap_or(&empty_state);
            draw_custom_widget(
                canvas,
                CustomRenderFrame {
                    widget: widget.as_ref(),
                    style,
                    size,
                    mouse: local_mouse,
                    is_focused,
                    shows_interaction_effects,
                    runtime_state,
                    theme,
                    scale_factor: scale,
                    direction: node_layout_direction(taffy, node),
                },
            );
        }
        Widget::Spacer { .. } => {}
        Widget::Text {
            content,
            color,
            size: font_size,
            ..
        } => {
            let c = color.unwrap_or(theme.on_surface);
            draw_plain_text_content(
                canvas,
                layout,
                content,
                *font_size,
                c,
                rich_text_node_direction(taffy, node),
                image_cache.rich_text_renderer(),
            );
        }
        Widget::Heading {
            content,
            color,
            level,
            ..
        } => {
            let color = color.unwrap_or(theme.on_surface);
            draw_plain_text_content(
                canvas,
                layout,
                content,
                level.font_size(),
                color,
                rich_text_node_direction(taffy, node),
                image_cache.rich_text_renderer(),
            );
        }
        Widget::RichText {
            content: visual, ..
        } => {
            if let Some(RutterContext::RichText(content)) = taffy.get_node_context(node) {
                let direction = rich_text_node_direction(taffy, node);
                draw_rich_text_content(
                    canvas,
                    layout,
                    content,
                    theme.on_surface,
                    direction,
                    image_cache.rich_text_renderer(),
                    {
                        let (x, y) = visual.visual_offset();
                        let (relative_x, relative_y) = visual.bounds_relative_visual_offset();
                        (
                            x + relative_x * layout.content_box_width(),
                            y + relative_y * layout.content_box_height(),
                        )
                    },
                );
            }
        }
        Widget::Kbd { keys, .. } => {
            draw_kbd_content(canvas, taffy, node, *keys, image_cache, theme)
        }
        Widget::Select {
            options,
            selected_index,
            label,
            placeholder,
            ..
        }
        | Widget::SelectWith {
            options,
            selected_index,
            label,
            placeholder,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let sel_state = widget_states.get(&resolved_id).and_then(|s| s.as_select());
            let is_open = sel_state.map(|s| s.is_open).unwrap_or(false);
            draw_select_trigger(SelectTriggerRenderInput {
                canvas,
                options,
                selected_index: *selected_index,
                is_open,
                label,
                placeholder,
                is_focused,
                size,
                mouse: local_mouse,
                font_cache,
                theme,
                direction: node_layout_direction(taffy, node),
            });
        }
        Widget::DropdownMenu { label, .. } => {
            let resolved_id = resolved_id.unwrap();
            let is_open = matches!(
                widget_states.get(&resolved_id),
                Some(WidgetState::DropdownMenu(state)) if state.is_open()
            );
            dropdown_menu_overlay::draw_dropdown_menu_trigger(
                canvas,
                label,
                is_open,
                is_focused,
                size,
                local_mouse,
                font_cache,
                theme,
                node_layout_direction(taffy, node),
            );
        }
        Widget::Menubar { model, .. } => {
            let owner = resolved_id.unwrap();
            if let Some(plan) =
                crate::widgets::menubar::geometry::plan_for_node(taffy, node, owner, widget_states)
            {
                menubar::draw(menubar::MenubarPaint {
                    canvas,
                    renderer: image_cache.rich_text_renderer(),
                    model,
                    plan: &plan,
                    owner,
                    focus: focused_id,
                    mouse: local_mouse,
                    theme,
                    direction: node_layout_direction(taffy, node),
                    effects: shows_interaction_effects,
                    states: widget_states,
                });
            }
        }
        Widget::Breadcrumb { model, options, .. } => {
            if let Some(plan) = crate::widgets::breadcrumb::geometry::plan_for_node(taffy, node) {
                canvas.save();
                canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, false);
                breadcrumb::draw(breadcrumb::BreadcrumbPaint {
                    canvas,
                    renderer: image_cache.rich_text_renderer(),
                    model,
                    options,
                    plan: &plan,
                    owner: resolved_id.unwrap(),
                    focus: focused_id,
                    mouse: local_mouse,
                    theme,
                    direction: node_layout_direction(taffy, node),
                    effects: shows_interaction_effects,
                });
                canvas.restore();
            }
        }
        Widget::TabBar { tabs, active, .. } | Widget::TabBarWith { tabs, active, .. } => {
            let focused_tab =
                (0..tabs.len()).find(|index| focused_id == widget.tab_focus_id(path, *index));
            draw_tabbar(TabbarRenderInput {
                canvas,
                tabs,
                active: *active,
                direction: node_layout_direction(taffy, node),
                focused_tab,
                size,
                mouse: local_mouse,
                font_cache,
                theme,
            });
        }
        Widget::Accordion {
            title,
            expanded,
            child,
            ..
        } => {
            draw_accordion_header(AccordionHeaderRenderInput {
                canvas,
                title,
                direction: node_layout_direction(taffy, node),
                expanded: *expanded,
                is_focused,
                size,
                mouse: local_mouse,
                font_cache,
                theme,
            });
            if *expanded {
                let ids = taffy.children(node).unwrap();
                // Taffy reserves the header as padding, so the child location already starts below it.
                path.push(0);
                draw_widgets_impl(
                    canvas,
                    taffy,
                    ids[0],
                    child,
                    fs,
                    swash,
                    local_mouse,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                );
                path.pop();
                if let Some(fill) = accordion_body_corner_fill(taffy, ids[0], child) {
                    draw_accordion_body_top_corners(canvas, fill);
                }
            }
        }
        Widget::Drawer { open: false, .. } => {}
        Widget::Drawer {
            open: true,
            options,
            child,
            ..
        } => {
            use crate::widget::drawer::{DrawerPanel, handle_rect};
            if let Some(panel) = DrawerPanel::get(taffy, node, Point::default()) {
                let host = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1);
                canvas.save();
                canvas.clip_rect(host, None, false);
                let mut paint = Paint::default();
                if options.modal {
                    paint.set_color(SkiaColor::from_argb(142, 0, 0, 0));
                    canvas.draw_rect(host, &paint);
                }
                let radius = if options.floating {
                    theme.radius_md
                } else {
                    0.0
                };
                let shape = RRect::new_rect_xy(panel.rect, radius, radius);
                drawer::draw_edge_shadow(canvas, host, shape, options.side, theme);
                if shape.is_rect() {
                    canvas.clip_rect(panel.rect, None, false);
                } else {
                    // Clip the content and grip as well as the fill so nothing
                    // paints into the cut-out corners during a drag or scroll.
                    canvas.clip_rrect(shape, None, true);
                }
                paint.set_color(theme.surface);
                canvas.draw_rect(panel.rect, &paint);

                if options.swipe_handle {
                    let strip = handle_rect(options.side, panel.rect);
                    let (width, height) = if options.side.vertical() {
                        (
                            crate::spacing::TWO_XL.min(strip.width()),
                            4.0_f32.min(strip.height()),
                        )
                    } else {
                        (
                            4.0_f32.min(strip.width()),
                            crate::spacing::TWO_XL.min(strip.height()),
                        )
                    };
                    let center = strip.center();
                    let grip = SkiaRect::from_xywh(
                        center.x - width / 2.0,
                        center.y - height / 2.0,
                        width,
                        height,
                    );
                    paint.set_color(theme.on_surface.with_a(120));
                    paint.set_anti_alias(true);
                    canvas.draw_round_rect(grip, 2.0, 2.0, &paint);
                }

                let body_origin = panel.body_origin();
                canvas.clip_rect(panel.body, None, false);
                canvas.translate(body_origin);
                path.push(0);
                draw_widgets_impl(
                    canvas,
                    taffy,
                    panel.content_node,
                    child,
                    fs,
                    swash,
                    local_mouse - body_origin,
                    focus,
                    shows_interaction_effects,
                    input_states,
                    widget_states,
                    custom_widget_states,
                    font_cache,
                    text_cache,
                    image_cache,
                    cursor_visible,
                    theme,
                    scale,
                    path,
                );
                path.pop();
                canvas.restore();
            }
        }
        Widget::Modal { visible, child, .. } => {
            if !*visible {
                canvas.restore();
                return;
            }
            let resolved_id = resolved_id.unwrap();
            let alpha = widget_states
                .get(&resolved_id)
                .and_then(|s| s.as_modal())
                .map(|m| m.backdrop_alpha)
                .unwrap_or(180);
            draw_modal(
                canvas,
                taffy,
                node,
                child,
                fs,
                swash,
                mouse_pos,
                focus,
                shows_interaction_effects,
                input_states,
                widget_states,
                custom_widget_states,
                font_cache,
                text_cache,
                image_cache,
                cursor_visible,
                theme,
                scale,
                size,
                alpha,
                path,
            );
        }
        Widget::Dialog {
            title,
            message,
            confirm_label,
            cancel_label,
            visible,
            position,
            ..
        } => {
            if !*visible {
                canvas.restore();
                return;
            }
            draw_dialog(DialogRenderInput {
                canvas,
                title,
                message,
                confirm_label,
                cancel_label,
                position: *position,
                size,
                focused_id,
                confirm_focus_id: widget.dialog_action_focus_id(path, DialogAction::Confirm),
                cancel_focus_id: widget.dialog_action_focus_id(path, DialogAction::Cancel),
                font_cache,
                text_cache,
                theme,
                fs,
                swash,
                scale,
            });
        }
        Widget::Toast { .. } => {}
        Widget::Table { model, options, .. } => {
            let state = resolved_id
                .and_then(|id| widget_states.get(&id))
                .and_then(WidgetState::as_table);
            draw_table(TableRenderInput {
                canvas,
                model,
                options,
                state,
                size,
                mouse: local_mouse,
                focused: is_focused,
                shows_interaction_effects,
                direction: node_layout_direction(taffy, node),
                font_cache,
                theme,
            });
        }
        Widget::CarouselView {
            item_count,
            items,
            config,
            ..
        }
        | Widget::CarouselViewWith {
            item_count,
            items,
            config,
            ..
        } => {
            let state = widget_states
                .get(&resolved_id.unwrap())
                .and_then(WidgetState::as_carousel);
            let direction = node_layout_direction(taffy, node);
            let position = state.map(|state| state.position).unwrap_or_default();
            let selected = state.and_then(|state| state.selected_item);
            let frames = carousel_item_frames(config, position, size.0, *item_count, direction);
            draw_carousel_view(
                canvas,
                items.as_ref(),
                None,
                &frames,
                CarouselViewPaintState(selected, size, local_mouse, is_focused, theme),
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: direction,
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::InteractiveCarouselView { items, config, .. }
        | Widget::InteractiveCarouselViewWith { items, config, .. } => {
            let state = widget_states
                .get(&resolved_id.unwrap())
                .and_then(WidgetState::as_carousel);
            let direction = node_layout_direction(taffy, node);
            let position = state.map(|state| state.position).unwrap_or_default();
            let selected = state.and_then(|state| state.selected_item);
            let frames = carousel_item_frames(config, position, size.0, items.len(), direction);
            let build_item = |index| items.build_item(index);
            draw_carousel_view(
                canvas,
                &build_item,
                Some(items),
                &frames,
                CarouselViewPaintState(selected, size, local_mouse, is_focused, theme),
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: direction,
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::VirtualList {
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let vstate = widget_states.get(&resolved_id).and_then(|s| s.as_vlist());
            let scroll_y = vstate.map(|v| v.scroll_y).unwrap_or(0.0);
            let selected = vstate.and_then(|v| v.selected_row);
            let hovered = vstate
                .and_then(|state| state.hovered_row)
                .filter(|_| shows_interaction_effects);
            let selected_rows = legacy_virtual_selection(selected);
            draw_virtual_list(VirtualListRenderInput {
                canvas,
                item_height: *item_height,
                item_count: *item_count,
                items: *items,
                scroll_y,
                selection: VirtualSelectionPaint {
                    selected: &selected_rows,
                    active: selected,
                    focused: is_focused,
                },
                hovered,
                size,
                mouse: local_mouse,
                font_cache,
                theme,
            });
        }
        Widget::VirtualListContent {
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let vstate = widget_states.get(&resolved_id).and_then(|s| s.as_vlist());
            let scroll_y = vstate.map(|v| v.scroll_y).unwrap_or(0.0);
            let selected = vstate.and_then(|v| v.selected_row);
            let hovered = vstate
                .and_then(|state| state.hovered_row)
                .filter(|_| shows_interaction_effects);
            let selected_rows = legacy_virtual_selection(selected);
            draw_virtual_list_content(
                canvas,
                item_height,
                item_count,
                items,
                None,
                scroll_y,
                VirtualSelectionPaint {
                    selected: &selected_rows,
                    active: selected,
                    focused: is_focused,
                },
                hovered,
                size,
                local_mouse,
                theme,
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: node_layout_direction(taffy, node),
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::InteractiveVirtualListContent {
            item_height, items, ..
        }
        | Widget::InteractiveVirtualListContentWith {
            item_height, items, ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let vstate = widget_states
                .get(&resolved_id)
                .and_then(WidgetState::as_vlist);
            let scroll_y = vstate.map(|state| state.scroll_y).unwrap_or(0.0);
            let selected = vstate.and_then(|state| state.selected_row);
            let hovered = vstate
                .and_then(|state| state.hovered_row)
                .filter(|_| shows_interaction_effects);
            let selected_rows = legacy_virtual_selection(selected);
            let build_item = |index| items.build_item(index);
            draw_virtual_list_content(
                canvas,
                item_height,
                &items.len(),
                &build_item,
                Some(items),
                scroll_y,
                VirtualSelectionPaint {
                    selected: &selected_rows,
                    active: selected,
                    focused: is_focused,
                },
                hovered,
                size,
                local_mouse,
                theme,
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: node_layout_direction(taffy, node),
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::VirtualListWithSelection {
            item_height,
            item_count,
            items,
            ..
        }
        | Widget::VirtualListWith {
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let vstate = widget_states
                .get(&resolved_id)
                .and_then(WidgetState::as_vlist);
            let selected_rows = configured_virtual_selection(
                widget,
                *item_count,
                vstate.and_then(|state| state.selected_row),
            );
            draw_virtual_list(VirtualListRenderInput {
                canvas,
                item_height: *item_height,
                item_count: *item_count,
                items: *items,
                scroll_y: vstate.map(|state| state.scroll_y).unwrap_or(0.0),
                selection: VirtualSelectionPaint {
                    selected: &selected_rows,
                    active: vstate.and_then(|state| state.selected_row),
                    focused: is_focused,
                },
                hovered: vstate
                    .and_then(|state| state.hovered_row)
                    .filter(|_| shows_interaction_effects),
                size,
                mouse: local_mouse,
                font_cache,
                theme,
            });
        }
        Widget::VirtualListContentWithSelection {
            item_height,
            item_count,
            items,
            ..
        }
        | Widget::VirtualListContentWith {
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let vstate = widget_states
                .get(&resolved_id)
                .and_then(WidgetState::as_vlist);
            let selected_rows = configured_virtual_selection(
                widget,
                *item_count,
                vstate.and_then(|state| state.selected_row),
            );
            draw_virtual_list_content(
                canvas,
                item_height,
                item_count,
                items,
                None,
                vstate.map(|state| state.scroll_y).unwrap_or(0.0),
                VirtualSelectionPaint {
                    selected: &selected_rows,
                    active: vstate.and_then(|state| state.selected_row),
                    focused: is_focused,
                },
                vstate
                    .and_then(|state| state.hovered_row)
                    .filter(|_| shows_interaction_effects),
                size,
                local_mouse,
                theme,
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: node_layout_direction(taffy, node),
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::VirtualGrid {
            columns,
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let gstate = widget_states.get(&resolved_id).and_then(|s| s.as_vgrid());
            let scroll_y = gstate.map(|g| g.scroll_y).unwrap_or(0.0);
            let selected = gstate.and_then(|g| g.selected_item);
            let hovered = gstate
                .and_then(|state| state.hovered_item)
                .filter(|_| shows_interaction_effects);
            let selected_cells = legacy_virtual_selection(selected);
            draw_virtual_grid(
                canvas,
                columns,
                item_height,
                item_count,
                items,
                gstate,
                scroll_y,
                VirtualSelectionPaint {
                    selected: &selected_cells,
                    active: selected,
                    focused: is_focused,
                },
                hovered,
                size,
                local_mouse,
                font_cache,
                theme,
            );
        }
        Widget::VirtualGridContent {
            columns,
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let gstate = widget_states.get(&resolved_id).and_then(|s| s.as_vgrid());
            let scroll_y = gstate.map(|g| g.scroll_y).unwrap_or(0.0);
            let selected = gstate.and_then(|g| g.selected_item);
            let hovered = gstate
                .and_then(|state| state.hovered_item)
                .filter(|_| shows_interaction_effects);
            let selected_cells = legacy_virtual_selection(selected);
            draw_virtual_grid_content(
                canvas,
                columns,
                item_height,
                item_count,
                items,
                None,
                gstate,
                scroll_y,
                VirtualSelectionPaint {
                    selected: &selected_cells,
                    active: selected,
                    focused: is_focused,
                },
                hovered,
                size,
                local_mouse,
                theme,
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: node_layout_direction(taffy, node),
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::InteractiveVirtualGridContent {
            columns,
            item_height,
            items,
            ..
        }
        | Widget::InteractiveVirtualGridContentWith {
            columns,
            item_height,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let gstate = widget_states
                .get(&resolved_id)
                .and_then(WidgetState::as_vgrid);
            let scroll_y = gstate.map(|state| state.scroll_y).unwrap_or(0.0);
            let selected = gstate.and_then(|state| state.selected_item);
            let hovered = gstate
                .and_then(|state| state.hovered_item)
                .filter(|_| shows_interaction_effects);
            let selected_cells = match items.selection() {
                Some(VirtualSelectionWith::Multiple { selected, .. }) => selected
                    .iter()
                    .copied()
                    .filter(|index| *index < items.len())
                    .collect(),
                _ => legacy_virtual_selection(selected),
            };
            let build_item = |index| items.build_item(index);
            draw_virtual_grid_content(
                canvas,
                columns,
                item_height,
                &items.len(),
                &build_item,
                Some(items),
                gstate,
                scroll_y,
                VirtualSelectionPaint {
                    selected: &selected_cells,
                    active: selected,
                    focused: is_focused,
                },
                hovered,
                size,
                local_mouse,
                theme,
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: node_layout_direction(taffy, node),
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
        Widget::VirtualGridWithSelection {
            columns,
            item_height,
            item_count,
            items,
            ..
        }
        | Widget::VirtualGridWith {
            columns,
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let gstate = widget_states
                .get(&resolved_id)
                .and_then(WidgetState::as_vgrid);
            let selected_cells = configured_virtual_selection(
                widget,
                *item_count,
                gstate.and_then(|state| state.selected_item),
            );
            draw_virtual_grid(
                canvas,
                columns,
                item_height,
                item_count,
                items,
                gstate,
                gstate.map(|state| state.scroll_y).unwrap_or(0.0),
                VirtualSelectionPaint {
                    selected: &selected_cells,
                    active: gstate.and_then(|state| state.selected_item),
                    focused: is_focused,
                },
                gstate
                    .and_then(|state| state.hovered_item)
                    .filter(|_| shows_interaction_effects),
                size,
                local_mouse,
                font_cache,
                theme,
            );
        }
        Widget::VirtualGridContentWithSelection {
            columns,
            item_height,
            item_count,
            items,
            ..
        }
        | Widget::VirtualGridContentWith {
            columns,
            item_height,
            item_count,
            items,
            ..
        } => {
            let resolved_id = resolved_id.unwrap();
            let gstate = widget_states
                .get(&resolved_id)
                .and_then(WidgetState::as_vgrid);
            let selected_cells = configured_virtual_selection(
                widget,
                *item_count,
                gstate.and_then(|state| state.selected_item),
            );
            draw_virtual_grid_content(
                canvas,
                columns,
                item_height,
                item_count,
                items,
                None,
                gstate,
                gstate.map(|state| state.scroll_y).unwrap_or(0.0),
                VirtualSelectionPaint {
                    selected: &selected_cells,
                    active: gstate.and_then(|state| state.selected_item),
                    focused: is_focused,
                },
                gstate
                    .and_then(|state| state.hovered_item)
                    .filter(|_| shows_interaction_effects),
                size,
                local_mouse,
                theme,
                &mut VirtualItemDrawContext {
                    fs,
                    swash,
                    font_cache,
                    text_cache,
                    image_cache,
                    layout_direction: node_layout_direction(taffy, node),
                    cursor_visible,
                    shows_interaction_effects,
                    scale,
                    input_states,
                    widget_states,
                    custom_widget_states,
                },
                path,
            );
        }
    }

    canvas.restore();
}

#[allow(clippy::too_many_arguments)]
fn draw_table_of_contents_content<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    table_node: NodeId,
    child: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse: Point,
    focus: PaintFocus,
    shows_interaction_effects: bool,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    custom_widget_states: &HashMap<u64, CustomWidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
    path: &mut Vec<usize>,
    table_id: u64,
) {
    let Some(nodes) = layout_nodes(taffy, table_node) else {
        return;
    };
    let Ok(viewport) = taffy.layout(nodes.viewport) else {
        return;
    };
    let scroll_state = widget_states
        .get(&table_id)
        .and_then(WidgetState::as_scroll);
    let offset_y = scroll_state.map(|state| state.offset_y).unwrap_or(0.0);
    draw_table_of_contents_document(
        canvas,
        taffy,
        nodes.content,
        child,
        fs,
        swash,
        Point::new(
            mouse.x - viewport.location.x,
            mouse.y - viewport.location.y + offset_y,
        ),
        focus,
        shows_interaction_effects,
        input_states,
        widget_states,
        custom_widget_states,
        font_cache,
        text_cache,
        image_cache,
        cursor_visible,
        theme,
        scale,
        path,
        viewport,
        offset_y,
    );
    draw_table_of_contents_scrollbar(canvas, viewport, scroll_state, theme);
}

#[allow(clippy::too_many_arguments)]
fn draw_table_of_contents_document<'w, Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    content_node: NodeId,
    child: &Widget<'w, Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse: Point,
    focus: PaintFocus,
    shows_interaction_effects: bool,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    custom_widget_states: &HashMap<u64, CustomWidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
    path: &mut Vec<usize>,
    viewport: &taffy::tree::Layout,
    offset_y: f32,
) {
    canvas.save();
    canvas.translate((viewport.location.x, viewport.location.y));
    canvas.clip_rect(
        SkiaRect::from_xywh(0.0, 0.0, viewport.size.width, viewport.size.height),
        None,
        true,
    );
    canvas.translate((0.0, -offset_y));
    path.push(0);
    draw_widgets_impl(
        canvas,
        taffy,
        content_node,
        child,
        fs,
        swash,
        mouse,
        focus,
        shows_interaction_effects,
        input_states,
        widget_states,
        custom_widget_states,
        font_cache,
        text_cache,
        image_cache,
        cursor_visible,
        theme,
        scale,
        path,
    );
    path.pop();
    canvas.restore();
}

fn draw_table_of_contents_scrollbar(
    canvas: &Canvas,
    viewport: &taffy::tree::Layout,
    state: Option<&crate::engine::widget_state::ScrollState>,
    theme: &Theme,
) {
    if !state.is_some_and(|state| state.content_height > state.viewport_h) {
        return;
    }
    canvas.save();
    canvas.translate((viewport.location.x, viewport.location.y));
    draw_scrollbar(
        canvas,
        (viewport.size.width, viewport.size.height),
        state,
        theme,
    );
    canvas.restore();
}

fn begin_rounded_container_clip(canvas: &Canvas, size: (f32, f32), radius: f32) -> bool {
    if !radius.is_finite() || radius <= 0.0 {
        return false;
    }
    canvas.save();
    canvas.clip_rrect(rrect(size, radius), None, true);
    true
}

pub(crate) struct TabBarGeometry {
    size: (f32, f32),
    count: usize,
    tab_width: f32,
    direction: LayoutDirection,
}

impl TabBarGeometry {
    pub(crate) fn new(size: (f32, f32), count: usize, direction: LayoutDirection) -> Self {
        Self {
            size,
            count,
            tab_width: size.0 / count.max(1) as f32,
            direction,
        }
    }

    pub(crate) fn rect(&self, index: usize) -> SkiaRect {
        let offset = index as f32 * self.tab_width;
        let x = self.direction.inline_x(self.size.0, offset, self.tab_width);
        SkiaRect::from_xywh(x, 0.0, self.tab_width, self.size.1)
    }

    fn index_at(&self, x: f32) -> Option<usize> {
        let last = self.count.checked_sub(1)?;
        if self.tab_width <= 0.0 {
            return None;
        }
        let physical_index = ((x / self.tab_width).floor() as usize).min(last);
        Some(match self.direction {
            LayoutDirection::Ltr => physical_index,
            LayoutDirection::Rtl => last - physical_index,
        })
    }
}

struct TabbarRenderInput<'a> {
    canvas: &'a Canvas,
    tabs: &'a [&'a str],
    active: usize,
    direction: LayoutDirection,
    focused_tab: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    theme: &'a Theme,
}

fn draw_tabbar(input: TabbarRenderInput<'_>) {
    let TabbarRenderInput {
        canvas,
        tabs,
        active,
        direction,
        focused_tab,
        size,
        mouse,
        font_cache,
        theme,
    } = input;
    if tabs.is_empty() {
        return;
    }
    let geometry = TabBarGeometry::new(size, tabs.len(), direction);
    let bar_h = 2.0_f32;

    let mut bg = Paint::default();
    bg.set_color(theme.surface);
    bg.set_anti_alias(true);
    canvas.draw_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), &bg);

    let mut border = Paint::default();
    border.set_color(Theme::alpha(theme.on_surface, 30));
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.0);
    canvas.draw_line((0.0, size.1 - 0.5), (size.0, size.1 - 0.5), &border);

    for (i, tab) in tabs.iter().enumerate() {
        let rect = geometry.rect(i);
        let tab_w = rect.width();
        let hov = rect.contains(mouse);
        // The active tab already has an underline; retain the outline only
        // when keyboard focus needs to identify a different, unselected tab.
        if focused_tab == Some(i) && i != active {
            draw_focus_outline(
                canvas,
                SkiaRect::from_xywh(
                    rect.left + 3.0,
                    3.0,
                    (tab_w - 6.0).max(0.0),
                    (size.1 - 7.0).max(0.0),
                ),
                theme.radius_sm,
                theme,
            );
        }
        let tc = if i == active {
            theme.primary
        } else if hov {
            theme.on_surface
        } else {
            Theme::alpha(theme.on_surface, 140)
        };
        let f = get_cached_font(font_cache, "sans-serif", theme.font_body);
        let mut p = Paint::default();
        p.set_color(tc);
        p.set_anti_alias(true);
        let tw = measure_single_line_text(&f, tab, &p);
        let x = rect.left + (tab_w - tw) / 2.0;
        let y = size.1 / 2.0 + theme.font_body / 3.0;
        draw_single_line_text(canvas, tab, (x, y), &f, &p);
    }

    let mut up = Paint::default();
    up.set_color(theme.primary);
    up.set_anti_alias(true);
    let active_rect = geometry.rect(active);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(
                active_rect.left + 4.0,
                size.1 - bar_h,
                active_rect.width() - 8.0,
                bar_h,
            ),
            1.0,
            1.0,
        ),
        &up,
    );
}

struct TextInputRenderInput<'a> {
    canvas: &'a Canvas,
    paragraph_renderer: &'a RichTextRenderer,
    fs: &'a mut FontSystem,
    swash: &'a mut SwashCache,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    text_cache: &'a mut TextBufferCache,
    theme: &'a Theme,
    scale: f32,
    size: (f32, f32),
    is_focused: bool,
    label: &'a str,
    placeholder: &'a str,
    state: InputState,
    error_msg: Option<&'a str>,
    is_password: bool,
    input_state: Option<&'a InputWidgetState>,
    cursor_visible: bool,
    shows_interaction_effects: bool,
    is_multiline: bool,
    leading_text_inset: f32,
    direction: LayoutDirection,
}

fn draw_combo_box(input: TextInputRenderInput<'_>, open: bool) {
    let canvas = input.canvas;
    let body =
        crate::layout::field::FieldInsets::new(input.label, input.error_msg).body(input.size);
    let theme = input.theme;
    let text_width = crate::combo_box::text_width((body.width(), body.height()), theme.spacing);
    // A negative leading inset is never used: trailing reservation only changes
    // the clip/scroll width, leaving pointer and caret origins identical.
    draw_text_input_with_width(input, Some(text_width));
    draw_combo_toggle(canvas, body, theme, open);
}

fn draw_combo_toggle(canvas: &Canvas, body: SkiaRect, theme: &Theme, open: bool) {
    let rect = crate::combo_box::toggle_rect(body);
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    canvas.save();
    canvas.clip_rect(body, None, true);
    let mut paint = Paint::default();
    paint.set_color(Theme::alpha(theme.on_surface, 10));
    paint.set_anti_alias(true);
    // The square has an opaque base, independent of any editor selection.
    let mut background = Paint::default();
    background.set_color(theme.surface);
    canvas.draw_rect(rect, &background);
    canvas.draw_rect(rect, &paint);
    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_width(1.0);
    paint.set_color(Theme::alpha(theme.on_surface, 80));
    canvas.draw_rect(rect, &paint);
    draw_control_chevron(
        canvas,
        rect.center(),
        4.0,
        if open {
            ControlChevronDirection::Up
        } else {
            ControlChevronDirection::Down
        },
        theme.on_surface,
    );
    canvas.restore();
}

fn draw_text_input(input: TextInputRenderInput<'_>) {
    draw_text_input_with_width(input, None);
}

fn draw_text_input_with_kbd(mut input: TextInputRenderInput<'_>, keys: crate::Kbd<'_>) {
    let body =
        crate::layout::field::FieldInsets::new(input.label, input.error_msg).body(input.size);
    let Some(hint) = kbd::FieldKeyHint::new(
        input.paragraph_renderer,
        keys,
        input.direction,
        (body.width(), body.height()),
        input.theme.spacing,
    ) else {
        draw_text_input(input);
        return;
    };
    let (canvas, renderer, theme) = (input.canvas, input.paragraph_renderer, input.theme);
    input.leading_text_inset = hint.leading_text_inset;
    draw_text_input_with_width(input, Some(hint.text_width));
    hint.paint(canvas, renderer, (body.left, body.top), theme);
}

fn draw_text_input_with_width(input: TextInputRenderInput<'_>, content_width: Option<f32>) {
    let insets = crate::layout::field::FieldInsets::new(input.label, input.error_msg);
    let body = insets.body(input.size);
    input.canvas.save();
    input.canvas.clip_rect(
        SkiaRect::from_xywh(0.0, 0.0, input.size.0, input.size.1),
        None,
        false,
    );
    if content_width.is_some() {
        field::draw_shaped_annotations(
            input.canvas,
            input.size,
            input.label,
            input.error_msg,
            input.is_focused,
            input.direction,
            input.paragraph_renderer,
            input.theme,
        );
    } else {
        field::draw_annotations(
            input.canvas,
            input.size,
            input.label,
            input.error_msg,
            input.is_focused,
            input.direction,
            input.font_cache,
            input.theme,
        );
    }
    input.canvas.translate((body.left, body.top));
    let canvas = input.canvas;
    if body.width() > 0.0 && body.height() > 0.0 {
        draw_text_input_body(
            TextInputRenderInput {
                size: (body.width(), body.height()),
                label: "",
                error_msg: None,
                ..input
            },
            content_width,
        );
    }
    canvas.restore();
}

fn draw_text_input_body(input: TextInputRenderInput<'_>, reserved_width: Option<f32>) {
    let TextInputRenderInput {
        canvas,
        paragraph_renderer,
        fs,
        swash,
        font_cache: _,
        text_cache,
        theme,
        scale,
        size,
        is_focused,
        label: _,
        placeholder,
        state,
        error_msg: _,
        is_password,
        input_state: istate,
        cursor_visible,
        shows_interaction_effects,
        is_multiline,
        leading_text_inset,
        direction,
    } = input;
    let line_height = theme.font_body * 1.3;
    let border_c = theme.input_border(state, is_focused);
    let mut bg = Paint::default();
    bg.set_color(theme.surface);
    bg.set_anti_alias(true);
    canvas.draw_rrect(rrect(size, theme.radius_sm), &bg);
    let mut brd = Paint::default();
    brd.set_style(paint::Style::Stroke);
    brd.set_stroke_width(if is_focused { 1.5 } else { 1.0 });
    brd.set_color(border_c);
    brd.set_anti_alias(true);
    canvas.draw_rrect(rrect(size, theme.radius_sm), &brd);

    let pad_x = theme.spacing * 2.0;
    let pad_y = theme.spacing;
    let content_width =
        reserved_width.unwrap_or((size.0 - pad_x * 2.0 - leading_text_inset).max(1.0));
    let text_width = if is_multiline {
        content_width
    } else {
        10_000.0
    };
    canvas.save();
    canvas.translate((pad_x + leading_text_inset, pad_y));
    canvas.clip_rect(
        SkiaRect::from_xywh(0.0, 0.0, content_width, (size.1 - pad_y * 2.0).max(0.0)),
        None,
        true,
    );

    let Some(s) = istate else {
        if !placeholder.is_empty() {
            paragraph_renderer.draw_single_line(
                canvas,
                placeholder,
                theme.font_body,
                SkiaRect::from_xywh(
                    0.0,
                    0.0,
                    content_width,
                    if is_multiline {
                        line_height
                    } else {
                        (size.1 - pad_y * 2.0).max(0.0)
                    },
                ),
                Theme::alpha(theme.on_surface, 120),
                direction,
            );
        }
        canvas.restore();
        return;
    };

    canvas.translate((-s.scroll_x, -s.scroll_y));

    if s.text_is_empty() && !placeholder.is_empty() && !is_focused {
        paragraph_renderer.draw_single_line(
            canvas,
            placeholder,
            theme.font_body,
            SkiaRect::from_xywh(
                0.0,
                0.0,
                content_width,
                if is_multiline {
                    line_height
                } else {
                    (size.1 - pad_y * 2.0).max(0.0)
                },
            ),
            Theme::alpha(theme.on_surface, 120),
            direction,
        );
        canvas.restore();
        return;
    }

    let cursor = s.editor.cursor();
    let mapped_cursor = if is_password {
        Cursor::new(
            cursor.line,
            s.password_display_index_for_line(cursor.line, cursor.index),
        )
    } else {
        cursor
    };

    let display = s.display_text(is_password);

    text_cache.with_shaped(
        fs,
        TextShapeRequest::new(&display, theme.font_body, line_height)
            .with_bounds(
                Some(text_width),
                if is_multiline { None } else { Some(size.1) },
            )
            .with_wrap(if is_multiline {
                Wrap::WordOrGlyph
            } else {
                Wrap::None
            }),
        |buffer, font_system| {
            let runs = buffer.layout_runs().collect::<Vec<_>>();
            draw_text_input_runs(
                canvas,
                font_system,
                swash,
                theme,
                scale,
                size,
                pad_y,
                line_height,
                is_focused,
                cursor_visible,
                shows_interaction_effects,
                is_multiline,
                mapped_cursor,
                s,
                is_password,
                runs,
            );
        },
    );

    canvas.restore();
}

fn draw_search_bar(input: TextInputRenderInput<'_>) {
    let TextInputRenderInput {
        canvas,
        paragraph_renderer,
        fs,
        swash,
        font_cache,
        text_cache,
        theme,
        scale,
        size,
        is_focused,
        label,
        placeholder,
        state,
        error_msg,
        is_password,
        input_state,
        cursor_visible,
        shows_interaction_effects,
        is_multiline,
        leading_text_inset,
        direction,
    } = input;
    draw_text_input(TextInputRenderInput {
        canvas,
        paragraph_renderer,
        fs,
        swash,
        font_cache: &mut *font_cache,
        text_cache,
        theme,
        scale,
        size,
        is_focused,
        label,
        placeholder,
        state,
        error_msg,
        is_password,
        input_state,
        cursor_visible,
        shows_interaction_effects,
        is_multiline,
        leading_text_inset,
        direction,
    });
    let radius = (theme.font_body * 0.2).clamp(3.0, 3.5);
    let horizontal_padding = theme.spacing * 2.0;
    let center = Point::new(horizontal_padding / 2.0, size.1 / 2.0 - radius * 0.325);
    draw_search_magnifier(canvas, center, radius, Theme::alpha(theme.on_surface, 160));
}

#[allow(clippy::too_many_arguments)]
fn draw_text_input_runs<'a>(
    canvas: &Canvas,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    theme: &Theme,
    scale: f32,
    size: (f32, f32),
    pad_y: f32,
    line_height: f32,
    is_focused: bool,
    cursor_visible: bool,
    shows_interaction_effects: bool,
    is_multiline: bool,
    cursor: Cursor,
    selection_state: &InputWidgetState,
    is_password: bool,
    runs: Vec<LayoutRun<'a>>,
) {
    let inner_height = (size.1 - pad_y * 2.0).max(0.0);
    let vertical_offset = if is_multiline {
        0.0
    } else {
        let run_height = runs
            .first()
            .map(|run| run.line_height)
            .unwrap_or(line_height);
        ((inner_height - run_height).max(0.0)) / 2.0
    };

    let mut cx = 0.0;
    let mut cy = vertical_offset;
    let mut cursor_h = line_height;

    for run in runs.iter() {
        if let Some(run_x) = cursor_x_in_run(cursor, run) {
            cx = run_x;
            cy = vertical_offset + run.line_top;
            cursor_h = run.line_height;
            break;
        }
    }

    if shows_interaction_effects
        && let Some(selection) = selection_state
            .selection
            .filter(|selection| !selection.is_empty())
    {
        for run in runs.iter() {
            let Some(selection) =
                selection_state.selection_in_display_line(selection, run.line_i, is_password)
            else {
                continue;
            };
            let (a, b) = selection.normalized();
            let mut x_start = None;
            let mut x_end = None;
            for glyph in run.glyphs.iter() {
                if glyph.start >= a && glyph.start < b {
                    if x_start.is_none() {
                        x_start = Some(glyph.x);
                    }
                    x_end = Some(glyph.x + glyph.w);
                }
            }
            if let (Some(xs), Some(xe)) = (x_start, x_end) {
                let mut sp = Paint::default();
                sp.set_color(Theme::alpha(theme.primary, 60));
                sp.set_anti_alias(true);
                canvas.draw_rect(
                    SkiaRect::from_xywh(
                        xs,
                        vertical_offset + run.line_top,
                        (xe - xs).max(0.0),
                        run.line_height,
                    ),
                    &sp,
                );
            }
        }
    }

    if is_focused && cursor_visible {
        let mut cp = Paint::default();
        cp.set_color(theme.primary);
        cp.set_anti_alias(true);
        canvas.draw_rect(SkiaRect::from_xywh(cx, cy, 1.5, cursor_h), &cp);
    }

    crate::render::pipeline::render_text_runs(
        canvas,
        runs.into_iter(),
        Point::new(0.0, vertical_offset),
        theme.on_surface,
        fs,
        swash,
        scale,
    );
}

pub(super) struct AccordionHeaderRenderInput<'a> {
    canvas: &'a Canvas,
    title: &'a str,
    direction: LayoutDirection,
    expanded: bool,
    is_focused: bool,
    size: (f32, f32),
    mouse: Point,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    theme: &'a Theme,
}

#[derive(Clone, Copy)]
struct AccordionBodyCornerFill {
    body_shape: RRect,
    top_strip: SkiaRect,
    color: SkiaColor,
}

fn accordion_body_corner_fill<Msg>(
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    child: &Widget<Msg>,
) -> Option<AccordionBodyCornerFill> {
    let Widget::Container {
        color: Some(color),
        radius,
        ..
    } = child
    else {
        return None;
    };
    let layout = taffy.layout(node).ok()?;
    let radius = (*radius)
        .min(layout.size.width / 2.0)
        .min(layout.size.height / 2.0);
    (radius.is_finite() && radius > 0.0).then(|| {
        let body = SkiaRect::from_xywh(
            layout.location.x,
            layout.location.y,
            layout.size.width,
            layout.size.height,
        );
        AccordionBodyCornerFill {
            body_shape: RRect::new_rect_xy(body, radius, radius),
            top_strip: SkiaRect::from_xywh(body.left, body.top, body.width(), radius),
            color: *color,
        }
    })
}

fn draw_accordion_body_top_corners(canvas: &Canvas, fill: AccordionBodyCornerFill) {
    // Fill only the body's transparent upper corners after its rounded Container is drawn.
    canvas.save();
    canvas.clip_rect(fill.top_strip, None, false);
    canvas.clip_rrect(fill.body_shape, Some(ClipOp::Difference), true);
    let mut paint = Paint::default();
    paint.set_color(fill.color);
    paint.set_anti_alias(true);
    canvas.draw_rect(fill.top_strip, &paint);
    canvas.restore();
}

fn accordion_header_shape(rect: SkiaRect, radius: f32, expanded: bool) -> RRect {
    let lower_radius = if expanded { 0.0 } else { radius };
    RRect::new_rect_radii(
        rect,
        &[
            Vector::new(radius, radius),
            Vector::new(radius, radius),
            Vector::new(lower_radius, lower_radius),
            Vector::new(lower_radius, lower_radius),
        ],
    )
}

pub(super) fn draw_accordion_header(input: AccordionHeaderRenderInput<'_>) {
    let AccordionHeaderRenderInput {
        canvas,
        title,
        direction,
        expanded,
        is_focused,
        size,
        mouse,
        font_cache,
        theme,
    } = input;
    let header_h = ACCORDION_HEADER_H.min(size.1.max(ACCORDION_HEADER_H));
    let rect = SkiaRect::from_xywh(0.0, 0.0, size.0, header_h);
    let header_shape = accordion_header_shape(rect, theme.radius_sm, expanded);
    let hovered = rect.contains(mouse);

    let mut bg = Paint::default();
    bg.set_color(if hovered {
        Theme::alpha(theme.on_surface, 15)
    } else {
        Theme::alpha(theme.on_surface, 8)
    });
    bg.set_anti_alias(true);
    canvas.draw_rrect(header_shape, &bg);

    let mut border = Paint::default();
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.0);
    border.set_color(Theme::alpha(theme.on_surface, 28));
    border.set_anti_alias(true);
    canvas.draw_rrect(header_shape, &border);
    if is_focused {
        draw_focus_outline(
            canvas,
            SkiaRect::from_xywh(1.0, 1.0, (size.0 - 2.0).max(0.0), (header_h - 2.0).max(0.0)),
            theme.radius_sm,
            theme,
        );
    }

    let caret_direction = if expanded {
        ControlChevronDirection::Down
    } else if direction == LayoutDirection::Rtl {
        ControlChevronDirection::Left
    } else {
        ControlChevronDirection::Right
    };
    let inset = crate::spacing::LG;
    let caret_bounds = draw_control_chevron(
        canvas,
        Point::new(
            direction.inline_x(size.0, size.0 - inset, 0.0),
            header_h / 2.0,
        ),
        4.0,
        caret_direction,
        theme.on_surface,
    );
    let (left, right) = match direction {
        LayoutDirection::Ltr => (inset, caret_bounds.left - CONTROL_ICON_TEXT_GAP),
        LayoutDirection::Rtl => (caret_bounds.right + CONTROL_ICON_TEXT_GAP, size.0 - inset),
    };
    field::draw_annotation(
        canvas,
        title,
        SkiaRect::from_xywh(left, 0.0, (right - left).max(0.0), header_h),
        theme.font_body,
        theme.on_surface,
        direction,
        font_cache,
    );
}

fn draw_progress_bar(
    canvas: &Canvas,
    value: f32,
    indeterminate: bool,
    anim_offset: f32,
    size: (f32, f32),
    theme: &Theme,
    direction: LayoutDirection,
) {
    let h = 4.0_f32;
    let y = (size.1 - h) / 2.0;
    let track = SkiaRect::from_xywh(0.0, y, size.0, h);
    let mut tp = Paint::default();
    tp.set_color(Theme::alpha(theme.primary, 30));
    tp.set_anti_alias(true);
    canvas.draw_rrect(RRect::new_rect_xy(track, h / 2.0, h / 2.0), &tp);
    let mut fp = Paint::default();
    fp.set_color(theme.primary);
    fp.set_anti_alias(true);

    if indeterminate {
        let w = size.0 * 0.30;
        let start = anim_offset * (size.0 + w) - w;
        let clip_start = start.max(0.0);
        let clip_end = (start + w).min(size.0);
        let visible_w = (clip_end - clip_start).max(0.0);
        if visible_w > 0.0 {
            canvas.save();
            canvas.clip_rect(track, None, true);
            canvas.draw_rrect(
                RRect::new_rect_xy(
                    SkiaRect::from_xywh(
                        direction.inline_x(size.0, clip_start, visible_w),
                        y,
                        visible_w,
                        h,
                    ),
                    h / 2.0,
                    h / 2.0,
                ),
                &fp,
            );
            canvas.restore();
        }
    } else {
        let fw = (value.clamp(0.0, 1.0) * size.0).max(0.0);
        canvas.draw_rrect(
            RRect::new_rect_xy(
                SkiaRect::from_xywh(direction.inline_x(size.0, 0.0, fw), y, fw, h),
                h / 2.0,
                h / 2.0,
            ),
            &fp,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_modal<Msg>(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    child: &Widget<Msg>,
    fs: &mut FontSystem,
    swash: &mut SwashCache,
    mouse_pos: Point,
    focus: PaintFocus,
    shows_interaction_effects: bool,
    input_states: &HashMap<u64, InputWidgetState>,
    widget_states: &HashMap<u64, WidgetState>,
    custom_widget_states: &HashMap<u64, CustomWidgetState>,
    font_cache: &mut HashMap<(String, u32), Font>,
    text_cache: &mut TextBufferCache,
    image_cache: &mut ImageRenderCache,
    cursor_visible: bool,
    theme: &Theme,
    scale: f32,
    size: (f32, f32),
    backdrop_alpha: u8,
    path: &mut Vec<usize>,
) {
    let mut bp = Paint::default();
    bp.set_color(Theme::alpha(SkiaColor::BLACK, backdrop_alpha));
    bp.set_anti_alias(true);
    canvas.draw_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), &bp);

    let ids = taffy.children(node).unwrap();
    let child_layout = taffy.layout(ids[0]).unwrap();
    let card = modal_card_rect(child_layout.size.height, size);
    let card_w = card.width();
    let card_h = card.height();
    let card_x = card.left;
    let card_y = card.top;

    let mut card_p = Paint::default();
    card_p.set_color(theme.surface);
    card_p.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(card_x, card_y, card_w, card_h),
            theme.radius_md,
            theme.radius_md,
        ),
        &card_p,
    );

    let mut shadow_p = Paint::default();
    shadow_p.set_style(paint::Style::Stroke);
    shadow_p.set_stroke_width(1.0);
    shadow_p.set_color(Theme::alpha(theme.on_surface, 20));
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(card_x, card_y, card_w, card_h),
            theme.radius_md,
            theme.radius_md,
        ),
        &shadow_p,
    );

    canvas.save();
    canvas.translate((card_x, card_y));
    path.push(0);
    draw_widgets_impl(
        canvas,
        taffy,
        ids[0],
        child,
        fs,
        swash,
        Point::new(mouse_pos.x - card_x, mouse_pos.y - card_y),
        focus,
        shows_interaction_effects,
        input_states,
        widget_states,
        custom_widget_states,
        font_cache,
        text_cache,
        image_cache,
        cursor_visible,
        theme,
        scale,
        path,
    );
    path.pop();
    canvas.restore();
}

struct DialogRenderInput<'a> {
    canvas: &'a Canvas,
    title: &'a str,
    message: &'a str,
    confirm_label: &'a str,
    cancel_label: &'a str,
    position: DialogPosition,
    size: (f32, f32),
    focused_id: Option<u64>,
    confirm_focus_id: Option<u64>,
    cancel_focus_id: Option<u64>,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    text_cache: &'a mut TextBufferCache,
    theme: &'a Theme,
    fs: &'a mut FontSystem,
    swash: &'a mut SwashCache,
    scale: f32,
}

fn draw_dialog(input: DialogRenderInput<'_>) {
    let DialogRenderInput {
        canvas,
        title,
        message,
        confirm_label,
        cancel_label,
        position,
        size,
        focused_id,
        confirm_focus_id,
        cancel_focus_id,
        font_cache,
        text_cache,
        theme,
        fs,
        swash,
        scale,
    } = input;
    let mut bp = Paint::default();
    bp.set_color(Theme::alpha(SkiaColor::BLACK, 180));
    bp.set_anti_alias(true);
    canvas.draw_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), &bp);

    let card = dialog_card_rect(position, size);
    let card_w = card.width();
    let card_h = card.height();
    let card_x = card.left;
    let card_y = card.top;

    let mut card_p = Paint::default();
    card_p.set_color(theme.surface);
    card_p.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(card_x, card_y, card_w, card_h),
            theme.radius_md,
            theme.radius_md,
        ),
        &card_p,
    );

    let tf = get_cached_font(font_cache, "sans-serif", 18.0);
    let mut tp = Paint::default();
    tp.set_color(theme.on_surface);
    tp.set_anti_alias(true);
    draw_single_line_text(canvas, title, (card_x + 24.0, card_y + 40.0), &tf, &tp);

    text_cache.with_shaped(
        fs,
        TextShapeRequest::new(message, 14.0, 20.0)
            .with_bounds(Some(card_w - 48.0), None)
            .with_wrap(Wrap::WordOrGlyph),
        |buffer, font_system| {
            crate::render::pipeline::render_text_runs(
                canvas,
                buffer.layout_runs(),
                Point::new(card_x + 24.0, card_y + 60.0),
                Theme::alpha(theme.on_surface, 180),
                font_system,
                swash,
                scale,
            );
        },
    );

    let mf = get_cached_font(font_cache, "sans-serif", 14.0);

    let cancel_w = 100.0;
    let confirm_w = 100.0;
    let btn_h = 36.0;
    let cancel_rect = SkiaRect::from_xywh(
        card_x + card_w - 24.0 - confirm_w - 12.0 - cancel_w,
        card_y + card_h - 24.0 - btn_h,
        cancel_w,
        btn_h,
    );
    let mut cancel_p = Paint::default();
    cancel_p.set_color(Theme::alpha(theme.on_surface, 20));
    cancel_p.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(cancel_rect, theme.radius_sm, theme.radius_sm),
        &cancel_p,
    );
    let mut cancel_tp = Paint::default();
    cancel_tp.set_color(theme.on_surface);
    cancel_tp.set_anti_alias(true);
    let cw = measure_single_line_text(&mf, cancel_label, &cancel_tp);
    draw_single_line_text(
        canvas,
        cancel_label,
        (
            cancel_rect.left + (cancel_w - cw) / 2.0,
            cancel_rect.top + 24.0,
        ),
        &mf,
        &cancel_tp,
    );

    let confirm_rect = SkiaRect::from_xywh(
        card_x + card_w - 24.0 - confirm_w,
        card_y + card_h - 24.0 - btn_h,
        confirm_w,
        btn_h,
    );
    let mut confirm_p = Paint::default();
    confirm_p.set_color(theme.primary);
    confirm_p.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(confirm_rect, theme.radius_sm, theme.radius_sm),
        &confirm_p,
    );
    if focused_id == cancel_focus_id {
        draw_focus_outline_with_colors(
            canvas,
            cancel_rect,
            theme.radius_sm,
            Theme::alpha(theme.on_surface, 180),
            theme.surface,
        );
    }
    let mut confirm_tp = Paint::default();
    confirm_tp.set_color(theme.on_primary);
    confirm_tp.set_anti_alias(true);
    let cw2 = measure_single_line_text(&mf, confirm_label, &confirm_tp);
    draw_single_line_text(
        canvas,
        confirm_label,
        (
            confirm_rect.left + (confirm_w - cw2) / 2.0,
            confirm_rect.top + 24.0,
        ),
        &mf,
        &confirm_tp,
    );
    if focused_id == confirm_focus_id {
        draw_focus_outline_with_colors(
            canvas,
            confirm_rect,
            theme.radius_sm,
            theme.primary,
            theme.surface,
        );
    }
}

struct ToastRenderInput<'a> {
    canvas: &'a Canvas,
    message: &'a str,
    kind: ToastKind,
    position: crate::widget::ToastPosition,
    progress: f32,
    size: (f32, f32),
    index: usize,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    theme: &'a Theme,
}

fn draw_toast(input: ToastRenderInput<'_>) {
    let ToastRenderInput {
        canvas,
        message,
        kind,
        position,
        progress,
        size,
        index,
        font_cache,
        theme,
    } = input;
    let accent = match kind {
        ToastKind::Info => theme.primary,
        ToastKind::Success => theme.success,
        ToastKind::Warning => SkiaColor::from_rgb(204, 160, 0),
        ToastKind::Error => theme.error,
    };

    let pad = 16.0_f32;
    let h = 48.0_f32;
    let toast_w = 320.0_f32;

    let x = match position {
        crate::widget::ToastPosition::TopLeft | crate::widget::ToastPosition::BottomLeft => pad,
        crate::widget::ToastPosition::TopRight | crate::widget::ToastPosition::BottomRight => {
            size.0 - toast_w - pad
        }
    };

    let y = match position {
        crate::widget::ToastPosition::TopLeft | crate::widget::ToastPosition::TopRight => {
            pad + (h + pad) * index as f32
        }
        crate::widget::ToastPosition::BottomLeft | crate::widget::ToastPosition::BottomRight => {
            size.1 - (h + pad) * (index as f32 + 1.0)
        }
    };

    let rect = SkiaRect::from_xywh(x, y, toast_w, h);

    let mut bg = Paint::default();
    bg.set_color(Theme::alpha(SkiaColor::from_rgb(30, 30, 30), 240));
    bg.set_anti_alias(true);
    canvas.draw_rrect(RRect::new_rect_xy(rect, 8.0, 8.0), &bg);

    let mut strip = Paint::default();
    strip.set_color(accent);
    strip.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(SkiaRect::from_xywh(x, y, 4.0, h), 2.0, 2.0),
        &strip,
    );

    let f = get_cached_font(font_cache, "sans-serif", theme.font_body);
    let mut tp = Paint::default();
    tp.set_color(SkiaColor::from_rgb(230, 230, 230));
    tp.set_anti_alias(true);
    let ty = y + h / 2.0 + theme.font_body / 3.0;
    draw_single_line_text(canvas, message, (x + 16.0, ty), &f, &tp);

    if progress > 0.0 && progress < 1.0 {
        let bar_w = toast_w * progress;
        let mut pp = Paint::default();
        pp.set_color(Theme::alpha(accent, 100));
        pp.set_anti_alias(true);
        canvas.draw_rect(SkiaRect::from_xywh(x, y + h - 3.0, bar_w, 3.0), &pp);
    }
}

fn draw_popover_surface(canvas: &Canvas, rect: SkiaRect, theme: &Theme) {
    let shadow_rect = SkiaRect::from_xywh(rect.left, rect.top + 3.0, rect.width(), rect.height());
    let mut shadow = Paint::default();
    shadow.set_color(Theme::alpha(SkiaColor::BLACK, 42));
    shadow.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(shadow_rect, theme.radius_md, theme.radius_md),
        &shadow,
    );

    let mut bg = Paint::default();
    bg.set_color(theme.surface);
    bg.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(rect, theme.radius_md, theme.radius_md),
        &bg,
    );

    let mut border = Paint::default();
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.0);
    border.set_color(Theme::alpha(theme.on_surface, 38));
    border.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(rect, theme.radius_md, theme.radius_md),
        &border,
    );
}

struct VirtualListRenderInput<'a> {
    canvas: &'a Canvas,
    item_height: f32,
    item_count: usize,
    items: &'a dyn Fn(usize) -> Option<String>,
    scroll_y: f32,
    selection: VirtualSelectionPaint<'a>,
    hovered: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    theme: &'a Theme,
}

fn draw_virtual_list(input: VirtualListRenderInput<'_>) {
    let VirtualListRenderInput {
        canvas,
        item_height: ih,
        item_count: count,
        items,
        scroll_y,
        selection,
        hovered,
        size,
        mouse,
        font_cache,
        theme,
    } = input;
    let mut bg = Paint::default();
    bg.set_color(theme.surface);
    bg.set_anti_alias(true);
    canvas.draw_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), &bg);

    canvas.save();
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);

    let first = (scroll_y / ih).floor() as usize;
    let vis = (size.1 / ih).ceil() as usize + 1;
    let last = (first + vis).min(count);

    for i in first..last {
        let y = i as f32 * ih - scroll_y;
        let rect = SkiaRect::from_xywh(0.0, y, size.0 - SCROLLBAR_W - 4.0, ih);
        let is_sel = selection.is_selected(i);
        let is_hov = hovered == Some(i) || SkiaRect::from_xywh(0.0, y, size.0, ih).contains(mouse);

        if is_sel || is_hov {
            let bg_c = if is_sel {
                Theme::alpha(theme.primary, 40)
            } else {
                Theme::alpha(theme.on_surface, 12)
            };
            let mut ip = Paint::default();
            ip.set_color(bg_c);
            ip.set_anti_alias(true);
            canvas.draw_rect(rect, &ip);
        }

        if let Some(text) = items(i) {
            let f = get_cached_font(font_cache, "sans-serif", theme.font_body);
            let tc = if is_sel {
                theme.primary
            } else {
                theme.on_surface
            };
            let mut tp = Paint::default();
            tp.set_color(tc);
            tp.set_anti_alias(true);
            let ty = y + ih / 2.0 + theme.font_body / 3.0;
            draw_single_line_text(canvas, &text, (12.0, ty), &f, &tp);
        }

        draw_virtual_item_focus(canvas, rect, selection.is_active(i), 0.0, theme);

        let mut sep = Paint::default();
        sep.set_color(Theme::alpha(theme.on_surface, 15));
        sep.set_style(paint::Style::Stroke);
        sep.set_stroke_width(0.5);
        canvas.draw_line((0.0, y + ih - 0.5), (size.0, y + ih - 0.5), &sep);
    }

    canvas.restore();
    draw_virtual_collection_focus(canvas, selection, size, theme);

    let total_h = ih * count as f32;
    if total_h > size.1 {
        let (ratio, thumb_y) = fallback_scrollbar_metrics(scroll_y, total_h, size.1);
        draw_virtual_scrollbar(canvas, size, ratio, thumb_y, theme);
    }
}

struct VirtualItemDrawContext<'a> {
    fs: &'a mut FontSystem,
    swash: &'a mut SwashCache,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    text_cache: &'a mut TextBufferCache,
    image_cache: &'a mut ImageRenderCache,
    layout_direction: LayoutDirection,
    cursor_visible: bool,
    shows_interaction_effects: bool,
    scale: f32,
    input_states: &'a HashMap<u64, InputWidgetState>,
    widget_states: &'a HashMap<u64, WidgetState>,
    custom_widget_states: &'a HashMap<u64, CustomWidgetState>,
}

struct CarouselViewPaintState<'a>(Option<usize>, (f32, f32), Point, bool, &'a Theme);

#[derive(Clone, Copy)]
struct VirtualSelectionPaint<'a> {
    selected: &'a BTreeSet<usize>,
    active: Option<usize>,
    focused: bool,
}

impl VirtualSelectionPaint<'_> {
    fn is_selected(self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    fn is_active(self, index: usize) -> bool {
        self.focused && self.active == Some(index)
    }
}

fn legacy_virtual_selection(selected: Option<usize>) -> BTreeSet<usize> {
    selected.into_iter().collect()
}

fn configured_virtual_selection<Msg>(
    widget: &Widget<'_, Msg>,
    item_count: usize,
    single_selected: Option<usize>,
) -> BTreeSet<usize> {
    match widget.virtual_selection().unwrap() {
        VirtualSelectionWith::Single(_) => legacy_virtual_selection(single_selected),
        VirtualSelectionWith::Multiple { selected, .. } => selected
            .iter()
            .copied()
            .filter(|index| *index < item_count)
            .collect(),
    }
}

fn draw_carousel_view<'w, Msg>(
    canvas: &Canvas,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    frames: &[CarouselItemFrame],
    paint_state: CarouselViewPaintState<'_>,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let CarouselViewPaintState(selected, size, mouse, is_focused, theme) = paint_state;
    let visible_selection = visible_carousel_selection(selected, frames, size);
    draw_virtual_background(canvas, size, theme);
    canvas.save();
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);
    draw_carousel_items(
        canvas,
        items,
        keyed_items,
        frames,
        selected,
        mouse,
        is_focused,
        size.1,
        theme,
        ctx,
        path,
    );
    canvas.restore();
    draw_unselected_carousel_focus(canvas, visible_selection, is_focused, size, theme);
}

fn visible_carousel_selection(
    selected: Option<usize>,
    frames: &[CarouselItemFrame],
    viewport_size: (f32, f32),
) -> Option<usize> {
    selected.filter(|selected| {
        frames
            .iter()
            .find(|frame| frame.index == *selected)
            .is_some_and(|frame| carousel_focus_intersects_viewport(*frame, viewport_size))
    })
}

fn carousel_focus_intersects_viewport(frame: CarouselItemFrame, viewport_size: (f32, f32)) -> bool {
    let focus = inset_rect(carousel_card_rect(frame, viewport_size.1), 1.0);
    focus.left < viewport_size.0
        && focus.right > 0.0
        && focus.top < viewport_size.1
        && focus.bottom > 0.0
}

#[allow(clippy::too_many_arguments)]
fn draw_carousel_items<'w, Msg>(
    canvas: &Canvas,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    frames: &[CarouselItemFrame],
    selected: Option<usize>,
    mouse: Point,
    is_focused: bool,
    height: f32,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    for frame in frames.iter().copied() {
        draw_carousel_item(
            canvas,
            items,
            keyed_items,
            frame,
            selected,
            mouse,
            is_focused,
            height,
            theme,
            ctx,
            path,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_carousel_item<'w, Msg>(
    canvas: &Canvas,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    frame: CarouselItemFrame,
    selected: Option<usize>,
    mouse: Point,
    is_focused: bool,
    viewport_height: f32,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let rect = carousel_card_rect(frame, viewport_height);
    let is_selected = selected == Some(frame.index);
    draw_virtual_grid_cell_frame(canvas, rect, is_selected, rect.contains(mouse), theme);
    draw_carousel_item_focus(canvas, rect, is_selected && is_focused, theme);
    draw_carousel_item_content(
        canvas,
        items,
        keyed_items,
        frame.index,
        rect,
        mouse,
        theme,
        ctx,
        path,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_carousel_item_content<'w, Msg>(
    canvas: &Canvas,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    index: usize,
    rect: SkiaRect,
    mouse: Point,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    if let Some(item) = items(index) {
        let origin = (rect.left, rect.top);
        let item_size = rect_size(rect);
        push_virtual_item_path(path, index, keyed_items);
        draw_virtual_item_widget(canvas, &item, origin, item_size, mouse, theme, ctx, path);
        pop_virtual_item_path(path, keyed_items);
    }
}

pub(crate) fn node_layout_direction(
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
) -> LayoutDirection {
    match taffy.style(node).map(|style| style.direction) {
        Ok(Direction::Rtl) => LayoutDirection::Rtl,
        _ => LayoutDirection::Ltr,
    }
}

fn rich_text_node_direction(taffy: &TaffyTree<RutterContext>, node: NodeId) -> RichTextDirection {
    match taffy.style(node).map(|style| style.direction) {
        Ok(Direction::Rtl) => RichTextDirection::RightToLeft,
        Ok(Direction::Ltr) | Err(_) => RichTextDirection::LeftToRight,
    }
}

fn draw_rich_text_content(
    canvas: &Canvas,
    layout: &taffy::Layout,
    content: &OwnedRichTextSpec,
    fallback_color: SkiaColor,
    direction: RichTextDirection,
    renderer: &RichTextRenderer,
    offset: (f32, f32),
) {
    let size = (layout.content_box_width(), layout.content_box_height());
    let origin = (
        layout.border.left + layout.padding.left,
        layout.border.top + layout.padding.top,
    );
    canvas.save();
    canvas.translate(origin);
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);
    canvas.translate(offset);
    renderer.draw(canvas, content, size, fallback_color, direction);
    canvas.restore();
}

fn draw_plain_text_content(
    canvas: &Canvas,
    layout: &taffy::Layout,
    content: &str,
    font_size: f32,
    color: SkiaColor,
    direction: RichTextDirection,
    renderer: &RichTextRenderer,
) {
    canvas.save();
    canvas.translate((
        layout.border.left + layout.padding.left,
        layout.border.top + layout.padding.top,
    ));
    renderer.draw_plain(
        canvas,
        content,
        font_size,
        (layout.content_box_width(), layout.content_box_height()),
        color,
        direction,
    );
    canvas.restore();
}

fn draw_kbd_content(
    canvas: &Canvas,
    taffy: &TaffyTree<RutterContext>,
    node: NodeId,
    keys: crate::Kbd<'_>,
    image_cache: &ImageRenderCache,
    theme: &Theme,
) {
    let layout = taffy.layout(node).unwrap();
    let bounds = SkiaRect::from_xywh(
        layout.border.left + layout.padding.left,
        layout.border.top + layout.padding.top,
        layout.content_box_width() - layout.scrollbar_size.width,
        layout.content_box_height() - layout.scrollbar_size.height,
    );
    if bounds.is_empty() {
        return;
    }
    let direction = node_layout_direction(taffy, node);
    let renderer = image_cache.rich_text_renderer();
    // Plan at the same precision as layout so a rounded width cannot change
    // the wrap threshold. Clip to the final, rounded allocation when painting.
    let unrounded = taffy.unrounded_layout(node);
    let max_width = unrounded.content_box_width() - unrounded.scrollbar_size.width;
    let keycaps = kbd::KbdLayout::new(renderer, keys, direction, max_width);
    let start = direction.inline_x(bounds.width(), 0.0, keycaps.width);
    canvas.save();
    canvas.clip_rect(bounds, None, false);
    keycaps.paint(canvas, renderer, (bounds.left + start, bounds.top), theme);
    canvas.restore();
}

fn carousel_card_rect(frame: CarouselItemFrame, viewport_height: f32) -> SkiaRect {
    const GAP: f32 = 8.0;
    let horizontal = (GAP * 0.5).min(frame.width * 0.2);
    let vertical = (GAP * 0.5).min(viewport_height * 0.2);
    SkiaRect::from_xywh(
        frame.x + horizontal,
        vertical,
        (frame.width - horizontal * 2.0).max(1.0),
        (viewport_height - vertical * 2.0).max(1.0),
    )
}

fn draw_carousel_item_focus(canvas: &Canvas, rect: SkiaRect, focused: bool, theme: &Theme) {
    if !focused {
        return;
    }
    draw_focus_outline(canvas, inset_rect(rect, 1.0), theme.radius_sm, theme);
}

fn draw_unselected_carousel_focus(
    canvas: &Canvas,
    selected: Option<usize>,
    focused: bool,
    size: (f32, f32),
    theme: &Theme,
) {
    if !focused || selected.is_some() {
        return;
    }
    let rect = SkiaRect::from_xywh(2.0, 2.0, (size.0 - 4.0).max(0.0), (size.1 - 4.0).max(0.0));
    draw_focus_outline(canvas, rect, theme.radius_sm, theme);
}

#[allow(clippy::too_many_arguments)]
fn draw_virtual_list_content<'w, Msg>(
    canvas: &Canvas,
    item_height: &f32,
    item_count: &usize,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    scroll_y: f32,
    selection: VirtualSelectionPaint<'_>,
    hovered: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let ih = *item_height;
    let count = *item_count;
    draw_virtual_background(canvas, size, theme);
    canvas.save();
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);
    for i in visible_virtual_rows(scroll_y, ih, size.1, count) {
        draw_virtual_list_content_row(
            canvas,
            items,
            keyed_items,
            i,
            ih,
            scroll_y,
            selection,
            hovered,
            size,
            mouse,
            theme,
            ctx,
            path,
        );
    }
    canvas.restore();
    draw_virtual_collection_focus(canvas, selection, size, theme);
    draw_list_scrollbar_if_needed(canvas, scroll_y, ih * count as f32, size, theme);
}

#[allow(clippy::too_many_arguments)]
fn draw_virtual_list_content_row<'w, Msg>(
    canvas: &Canvas,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    index: usize,
    item_height: f32,
    scroll_y: f32,
    selection: VirtualSelectionPaint<'_>,
    hovered: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let y = index as f32 * item_height - scroll_y;
    let rect = SkiaRect::from_xywh(0.0, y, size.0 - SCROLLBAR_W - 4.0, item_height);
    let is_hovered =
        hovered == Some(index) || SkiaRect::from_xywh(0.0, y, size.0, item_height).contains(mouse);
    draw_virtual_item_highlight(
        canvas,
        rect,
        selection.is_selected(index),
        is_hovered,
        theme,
    );
    if let Some(item) = items(index) {
        push_virtual_item_path(path, index, keyed_items);
        draw_virtual_item_widget(
            canvas,
            &item,
            (0.0, y),
            rect_size(rect),
            mouse,
            theme,
            ctx,
            path,
        );
        pop_virtual_item_path(path, keyed_items);
    }
    draw_virtual_item_focus(canvas, rect, selection.is_active(index), 0.0, theme);
    draw_virtual_row_separator(canvas, y, item_height, size.0, theme);
}

fn visible_virtual_rows(
    scroll_y: f32,
    item_height: f32,
    viewport_h: f32,
    count: usize,
) -> std::ops::Range<usize> {
    let first = (scroll_y / item_height).floor() as usize;
    let visible = (viewport_h / item_height).ceil() as usize + 1;
    first..(first + visible).min(count)
}

fn draw_list_scrollbar_if_needed(
    canvas: &Canvas,
    scroll_y: f32,
    total_h: f32,
    size: (f32, f32),
    theme: &Theme,
) {
    if total_h > size.1 {
        let (ratio, thumb_y) = fallback_scrollbar_metrics(scroll_y, total_h, size.1);
        draw_virtual_scrollbar(canvas, size, ratio, thumb_y, theme);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_virtual_grid(
    canvas: &Canvas,
    columns: &usize,
    item_height: &f32,
    item_count: &usize,
    items: &dyn Fn(usize) -> Option<String>,
    state: Option<&VirtualGridState>,
    scroll_y: f32,
    selection: VirtualSelectionPaint<'_>,
    hovered: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    font_cache: &mut HashMap<(String, u32), Font>,
    theme: &Theme,
) {
    let columns = normalize_virtual_grid_columns(*columns);
    let row_h = *item_height;
    let count = *item_count;
    let row_count = virtual_grid_row_count(count, columns);
    let cell_w = virtual_grid_cell_width(size.0, columns);

    let mut bg = Paint::default();
    bg.set_color(theme.surface);
    bg.set_anti_alias(true);
    canvas.draw_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), &bg);

    canvas.save();
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);

    let first_row = (scroll_y / row_h).floor() as usize;
    let vis_rows = (size.1 / row_h).ceil() as usize + 1;
    let last_row = (first_row + vis_rows).min(row_count);

    for row in first_row..last_row {
        let y = row as f32 * row_h - scroll_y;
        let cell_h = (row_h - VIRTUAL_GRID_GAP).max(12.0);
        let cell_y = y + VIRTUAL_GRID_GAP * 0.5;

        for col in 0..columns {
            let index = row * columns + col;
            if index >= count {
                break;
            }

            let cell_x = virtual_grid_cell_left(col, size.0, columns);
            let rect = SkiaRect::from_xywh(cell_x, cell_y, cell_w, cell_h);
            let is_sel = selection.is_selected(index);
            let is_hov = hovered == Some(index) || rect.contains(mouse);

            let fill = if is_sel {
                Theme::alpha(theme.primary, 36)
            } else if is_hov {
                Theme::alpha(theme.on_surface, 12)
            } else {
                Theme::alpha(theme.on_surface, 6)
            };
            let border = if is_sel {
                Theme::alpha(theme.primary, 130)
            } else {
                Theme::alpha(theme.on_surface, 22)
            };

            let mut cell_bg = Paint::default();
            cell_bg.set_color(fill);
            cell_bg.set_anti_alias(true);
            canvas.draw_rrect(
                RRect::new_rect_xy(rect, theme.radius_sm, theme.radius_sm),
                &cell_bg,
            );

            let mut cell_border = Paint::default();
            cell_border.set_style(paint::Style::Stroke);
            cell_border.set_stroke_width(1.0);
            cell_border.set_color(border);
            cell_border.set_anti_alias(true);
            canvas.draw_rrect(
                RRect::new_rect_xy(rect, theme.radius_sm, theme.radius_sm),
                &cell_border,
            );

            draw_virtual_item_focus(
                canvas,
                rect,
                selection.is_active(index),
                theme.radius_sm,
                theme,
            );

            if let Some(text) = items(index) {
                let f = get_cached_font(font_cache, "sans-serif", theme.font_body);
                let tc = if is_sel {
                    theme.primary
                } else {
                    theme.on_surface
                };
                let mut tp = Paint::default();
                tp.set_color(tc);
                tp.set_anti_alias(true);
                let text_x = rect.left + 12.0;
                let text_y = rect.top + rect.height() / 2.0 + theme.font_body / 3.0;
                draw_single_line_text(canvas, &text, (text_x, text_y), &f, &tp);
            }
        }
    }

    canvas.restore();

    draw_virtual_collection_focus(canvas, selection, size, theme);

    if let Some((ratio, thumb_y)) =
        virtual_grid_scrollbar_metrics(state, scroll_y, row_h, count, columns, row_count, size.1)
    {
        draw_virtual_scrollbar(canvas, size, ratio, thumb_y, theme);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_virtual_grid_content<'w, Msg>(
    canvas: &Canvas,
    columns: &usize,
    item_height: &f32,
    item_count: &usize,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    state: Option<&VirtualGridState>,
    scroll_y: f32,
    selection: VirtualSelectionPaint<'_>,
    hovered: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let columns = normalize_virtual_grid_columns(*columns);
    let row_h = *item_height;
    let count = *item_count;
    let row_count = virtual_grid_row_count(count, columns);
    draw_virtual_background(canvas, size, theme);
    canvas.save();
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);
    let geometry = crate::engine::grid_geometry::GridGeometry::new(
        count,
        columns,
        row_h,
        keyed_items.and_then(|items| items.grid_sections()),
    );
    if let Some(sections) = keyed_items.and_then(|items| items.grid_sections()) {
        let font = get_cached_font(ctx.font_cache, "sans-serif", theme.font_body);
        let mut paint = Paint::default();
        paint.set_color(theme.on_surface);
        paint.set_anti_alias(true);
        for section in geometry.visible_headers(scroll_y, size.1) {
            draw_bounded_single_line_text(
                canvas,
                sections.sections()[section].label,
                geometry.header_rect(section, size.0, scroll_y),
                &font,
                &paint,
                BoundedTextAlignment::InlineStart(ctx.layout_direction),
            );
        }
    }
    for index in geometry.visible_items(scroll_y, size.1) {
        let (column, y) = geometry.item_position(index);
        draw_virtual_grid_content_cell(
            canvas,
            items,
            keyed_items,
            index,
            column,
            y - scroll_y,
            geometry.item_height(),
            columns,
            selection,
            hovered,
            size,
            mouse,
            theme,
            ctx,
            path,
        );
    }
    canvas.restore();
    draw_virtual_collection_focus(canvas, selection, size, theme);
    if keyed_items.is_some() {
        if let Some((_, thumb_y, thumb_h)) = geometry.scrollbar(scroll_y, size.1) {
            draw_virtual_scrollbar_bounds(canvas, size, thumb_y, thumb_h, theme);
        }
    } else if let Some((ratio, thumb_y)) =
        virtual_grid_scrollbar_metrics(state, scroll_y, row_h, count, columns, row_count, size.1)
    {
        draw_virtual_scrollbar(canvas, size, ratio, thumb_y, theme);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_virtual_grid_content_cell<'w, Msg>(
    canvas: &Canvas,
    items: &dyn Fn(usize) -> Option<Widget<'w, Msg>>,
    keyed_items: Option<&KeyedVirtualItems<'w, Msg>>,
    index: usize,
    col: usize,
    y: f32,
    row_h: f32,
    columns: usize,
    selection: VirtualSelectionPaint<'_>,
    hovered: Option<usize>,
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let rect = virtual_grid_cell_rect(col, y, row_h, size.0, columns);
    let is_hovered = hovered == Some(index) || rect.contains(mouse);
    draw_virtual_grid_cell_frame(
        canvas,
        rect,
        selection.is_selected(index),
        is_hovered,
        theme,
    );
    draw_virtual_item_focus(
        canvas,
        rect,
        selection.is_active(index),
        theme.radius_sm,
        theme,
    );
    if let Some(item) = items(index) {
        push_virtual_item_path(path, index, keyed_items);
        draw_virtual_item_widget(
            canvas,
            &item,
            (rect.left, rect.top),
            rect_size(rect),
            mouse,
            theme,
            ctx,
            path,
        );
        pop_virtual_item_path(path, keyed_items);
    }
}

fn virtual_grid_scrollbar_metrics(
    state: Option<&VirtualGridState>,
    scroll_y: f32,
    item_height: f32,
    item_count: usize,
    columns: usize,
    row_count: usize,
    viewport_h: f32,
) -> Option<(f32, f32)> {
    let total_h = item_height * row_count as f32;
    if total_h <= viewport_h {
        return None;
    }
    Some(match state.filter(|s| s.viewport_h > 0.0) {
        Some(s) => (
            s.thumb_ratio(item_height, item_count, columns),
            s.thumb_y(item_height, item_count, columns),
        ),
        None => fallback_scrollbar_metrics(scroll_y, total_h, viewport_h),
    })
}

fn fallback_scrollbar_metrics(scroll_y: f32, total_h: f32, viewport_h: f32) -> (f32, f32) {
    let max_scroll = (total_h - viewport_h).max(1.0);
    let ratio = (viewport_h / total_h).clamp(0.0, 1.0);
    let thumb_h = (viewport_h * ratio).max(20.0);
    (ratio, (scroll_y / max_scroll) * (viewport_h - thumb_h))
}

#[allow(clippy::too_many_arguments)]
fn draw_virtual_item_widget<'w, Msg>(
    canvas: &Canvas,
    item: &Widget<'w, Msg>,
    origin: (f32, f32),
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
    ctx: &mut VirtualItemDrawContext<'_>,
    path: &mut Vec<usize>,
) {
    let mut taffy = TaffyTree::new();
    let isolated_input_states = HashMap::new();
    let isolated_widget_states = HashMap::new();
    let isolated_custom_widget_states = HashMap::new();
    let interactive = is_interactive_virtual_item_path(path);
    let input_states = if interactive {
        ctx.input_states
    } else {
        &isolated_input_states
    };
    let widget_states = if interactive {
        ctx.widget_states
    } else {
        &isolated_widget_states
    };
    let custom_widget_states = if interactive {
        ctx.custom_widget_states
    } else {
        &isolated_custom_widget_states
    };
    let root = build_layout_tree(&mut taffy, item, ctx.layout_direction);
    compute_layout_with_renderer(
        &mut taffy,
        root,
        physical_size(size),
        ctx.image_cache.rich_text_renderer(),
    );
    canvas.save();
    canvas.translate(origin);
    canvas.clip_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), None, true);
    draw_widgets_impl(
        canvas,
        &taffy,
        root,
        item,
        ctx.fs,
        ctx.swash,
        Point::new(mouse.x - origin.0, mouse.y - origin.1),
        None.into(),
        ctx.shows_interaction_effects,
        input_states,
        widget_states,
        custom_widget_states,
        ctx.font_cache,
        ctx.text_cache,
        ctx.image_cache,
        ctx.cursor_visible,
        theme,
        ctx.scale,
        path,
    );
    canvas.restore();
}

fn push_virtual_item_path<Msg>(
    path: &mut Vec<usize>,
    index: usize,
    keyed_items: Option<&KeyedVirtualItems<'_, Msg>>,
) {
    if let Some(key) = keyed_items.and_then(|items| items.key_at(index)) {
        push_interactive_virtual_item_path(path, key);
        return;
    }
    path.push(index);
}

fn pop_virtual_item_path<Msg>(
    path: &mut Vec<usize>,
    keyed_items: Option<&KeyedVirtualItems<'_, Msg>>,
) {
    if keyed_items.is_some() {
        pop_interactive_virtual_item_path(path);
        return;
    }
    path.pop();
}

fn physical_size(size: (f32, f32)) -> PhysicalSize<u32> {
    PhysicalSize::new(size.0.max(1.0).ceil() as u32, size.1.max(1.0).ceil() as u32)
}

fn draw_virtual_background(canvas: &Canvas, size: (f32, f32), theme: &Theme) {
    let mut bg = Paint::default();
    bg.set_color(theme.surface);
    bg.set_anti_alias(true);
    canvas.draw_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), &bg);
}

fn draw_virtual_item_focus(
    canvas: &Canvas,
    rect: SkiaRect,
    focused: bool,
    radius: f32,
    theme: &Theme,
) {
    if focused {
        draw_focus_outline(canvas, inset_rect(rect, 1.0), radius, theme);
    }
}

fn draw_virtual_collection_focus(
    canvas: &Canvas,
    selection: VirtualSelectionPaint<'_>,
    size: (f32, f32),
    theme: &Theme,
) {
    if !selection.focused || selection.active.is_some() {
        return;
    }
    let rect = SkiaRect::from_xywh(2.0, 2.0, (size.0 - 4.0).max(0.0), (size.1 - 4.0).max(0.0));
    draw_focus_outline(canvas, rect, theme.radius_sm, theme);
}

fn draw_virtual_item_highlight(
    canvas: &Canvas,
    rect: SkiaRect,
    selected: bool,
    hovered: bool,
    theme: &Theme,
) {
    if !selected && !hovered {
        return;
    }
    let mut paint = Paint::default();
    paint.set_color(virtual_item_fill(selected, theme));
    paint.set_anti_alias(true);
    canvas.draw_rect(rect, &paint);
}

fn virtual_item_fill(selected: bool, theme: &Theme) -> SkiaColor {
    if selected {
        Theme::alpha(theme.primary, 40)
    } else {
        Theme::alpha(theme.on_surface, 12)
    }
}

fn draw_virtual_row_separator(
    canvas: &Canvas,
    y: f32,
    item_height: f32,
    width: f32,
    theme: &Theme,
) {
    let mut sep = Paint::default();
    sep.set_color(Theme::alpha(theme.on_surface, 15));
    sep.set_style(paint::Style::Stroke);
    sep.set_stroke_width(0.5);
    canvas.draw_line(
        (0.0, y + item_height - 0.5),
        (width, y + item_height - 0.5),
        &sep,
    );
}

fn virtual_grid_cell_rect(col: usize, y: f32, row_h: f32, width: f32, columns: usize) -> SkiaRect {
    let cell_h = (row_h - VIRTUAL_GRID_GAP).max(12.0);
    SkiaRect::from_xywh(
        virtual_grid_cell_left(col, width, columns),
        y + VIRTUAL_GRID_GAP * 0.5,
        virtual_grid_cell_width(width, columns),
        cell_h,
    )
}

fn draw_virtual_grid_cell_frame(
    canvas: &Canvas,
    rect: SkiaRect,
    selected: bool,
    hovered: bool,
    theme: &Theme,
) {
    let mut cell_bg = Paint::default();
    cell_bg.set_color(virtual_grid_cell_fill(selected, hovered, theme));
    cell_bg.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(rect, theme.radius_sm, theme.radius_sm),
        &cell_bg,
    );
    draw_virtual_grid_cell_border(canvas, rect, selected, theme);
}

fn draw_virtual_grid_cell_border(canvas: &Canvas, rect: SkiaRect, selected: bool, theme: &Theme) {
    let mut border = Paint::default();
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.0);
    border.set_color(if selected {
        Theme::alpha(theme.primary, 130)
    } else {
        Theme::alpha(theme.on_surface, 22)
    });
    border.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(rect, theme.radius_sm, theme.radius_sm),
        &border,
    );
}

fn virtual_grid_cell_fill(selected: bool, hovered: bool, theme: &Theme) -> SkiaColor {
    if selected {
        Theme::alpha(theme.primary, 36)
    } else if hovered {
        Theme::alpha(theme.on_surface, 12)
    } else {
        Theme::alpha(theme.on_surface, 6)
    }
}

fn inset_rect(rect: SkiaRect, inset: f32) -> SkiaRect {
    SkiaRect::from_xywh(
        rect.left + inset,
        rect.top + inset,
        (rect.width() - inset * 2.0).max(0.0),
        (rect.height() - inset * 2.0).max(0.0),
    )
}

fn rect_size(rect: SkiaRect) -> (f32, f32) {
    (rect.width(), rect.height())
}

fn draw_virtual_scrollbar(
    canvas: &Canvas,
    size: (f32, f32),
    thumb_ratio: f32,
    thumb_y: f32,
    theme: &Theme,
) {
    let thumb_h = (size.1 * thumb_ratio).max(20.0);
    draw_virtual_scrollbar_bounds(canvas, size, thumb_y, thumb_h, theme);
}

fn draw_virtual_scrollbar_bounds(
    canvas: &Canvas,
    size: (f32, f32),
    thumb_y: f32,
    thumb_h: f32,
    theme: &Theme,
) {
    let sb_x = size.0 - SCROLLBAR_W - 2.0;
    draw_virtual_scrollbar_track(canvas, sb_x, size.1, theme);
    draw_virtual_scrollbar_thumb(canvas, sb_x, thumb_y, thumb_h, theme);
}

fn draw_virtual_scrollbar_track(canvas: &Canvas, sb_x: f32, height: f32, theme: &Theme) {
    let mut track = Paint::default();
    track.set_color(Theme::alpha(theme.on_surface, 20));
    track.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(sb_x, 0.0, SCROLLBAR_W, height),
            4.0,
            4.0,
        ),
        &track,
    );
}

fn draw_virtual_scrollbar_thumb(
    canvas: &Canvas,
    sb_x: f32,
    thumb_y: f32,
    thumb_h: f32,
    theme: &Theme,
) {
    let mut thumb = Paint::default();
    thumb.set_color(Theme::alpha(theme.on_surface, 70));
    thumb.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(sb_x, thumb_y, SCROLLBAR_W, thumb_h),
            4.0,
            4.0,
        ),
        &thumb,
    );
}

struct TextButtonRenderInput<'a> {
    canvas: &'a Canvas,
    text: &'a str,
    color: Option<SkiaColor>,
    variant: ButtonVariant,
    is_focused: bool,
    size: (f32, f32),
    mouse: Point,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    theme: &'a Theme,
}

fn draw_text_button(input: TextButtonRenderInput<'_>) {
    let TextButtonRenderInput {
        canvas,
        text,
        color,
        variant,
        is_focused,
        size,
        mouse,
        font_cache,
        theme,
    } = input;
    let hovered = button_hovered(size, mouse);
    let text_color = button_text_color(color, variant, hovered, theme);
    draw_button_frame(canvas, color, variant, is_focused, size, mouse, theme);
    let font = get_cached_font(font_cache, "sans-serif", theme.font_body);
    let mut paint = Paint::default();
    paint.set_color(text_color);
    paint.set_anti_alias(true);
    let pad_x = theme.spacing * 2.0;
    let pad_y = theme.spacing;
    draw_bounded_single_line_text(
        canvas,
        text,
        SkiaRect::from_xywh(
            pad_x,
            pad_y,
            (size.0 - pad_x * 2.0).max(0.0),
            (size.1 - pad_y * 2.0).max(0.0),
        ),
        &font,
        &paint,
        BoundedTextAlignment::Center,
    );
}

fn draw_button_frame(
    canvas: &Canvas,
    color: Option<SkiaColor>,
    variant: ButtonVariant,
    is_focused: bool,
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
) {
    let hovered = button_hovered(size, mouse);
    let accent = color.unwrap_or(theme.primary);
    draw_button_surface(canvas, variant, hovered, accent, size, theme);
    if is_focused {
        draw_focus_outline_with_colors(
            canvas,
            SkiaRect::from_xywh(1.5, 1.5, (size.0 - 3.0).max(0.0), (size.1 - 3.0).max(0.0)),
            theme.radius_sm,
            accent,
            theme.surface,
        );
    }
}

fn draw_button_surface(
    canvas: &Canvas,
    variant: ButtonVariant,
    hovered: bool,
    accent: SkiaColor,
    size: (f32, f32),
    theme: &Theme,
) {
    match variant {
        ButtonVariant::Primary => draw_primary_button_surface(canvas, hovered, accent, size, theme),
        ButtonVariant::Ghost => draw_ghost_button_surface(canvas, hovered, accent, size, theme),
        ButtonVariant::Text => {}
    }
}

fn draw_primary_button_surface(
    canvas: &Canvas,
    hovered: bool,
    accent: SkiaColor,
    size: (f32, f32),
    theme: &Theme,
) {
    let fill = if hovered {
        Theme::darken(accent, 0.15)
    } else {
        accent
    };
    let mut paint = Paint::default();
    paint.set_color(fill);
    paint.set_anti_alias(true);
    canvas.draw_rrect(rrect(size, theme.radius_sm), &paint);
}

fn draw_ghost_button_surface(
    canvas: &Canvas,
    hovered: bool,
    accent: SkiaColor,
    size: (f32, f32),
    theme: &Theme,
) {
    if hovered {
        draw_button_hover_fill(canvas, size, theme);
    }
    draw_button_border(canvas, hovered, accent, size, theme);
}

fn draw_button_hover_fill(canvas: &Canvas, size: (f32, f32), theme: &Theme) {
    let mut bg = Paint::default();
    bg.set_color(Theme::alpha(theme.on_surface, 20));
    bg.set_anti_alias(true);
    canvas.draw_rrect(rrect(size, theme.radius_sm), &bg);
}

fn draw_button_border(
    canvas: &Canvas,
    hovered: bool,
    accent: SkiaColor,
    size: (f32, f32),
    theme: &Theme,
) {
    let mut border = Paint::default();
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.0);
    border.set_color(button_border_color(hovered, accent, theme));
    border.set_anti_alias(true);
    canvas.draw_rrect(rrect(size, theme.radius_sm), &border);
}

fn button_hovered(size: (f32, f32), mouse: Point) -> bool {
    SkiaRect::from_xywh(0.0, 0.0, size.0, size.1).contains(mouse)
}

fn button_text_color(
    color: Option<SkiaColor>,
    variant: ButtonVariant,
    hovered: bool,
    theme: &Theme,
) -> SkiaColor {
    let accent = color.unwrap_or(theme.primary);
    match variant {
        ButtonVariant::Primary => theme.on_primary,
        ButtonVariant::Ghost if hovered => accent,
        ButtonVariant::Ghost => theme.on_surface,
        ButtonVariant::Text if hovered => accent,
        ButtonVariant::Text => Theme::alpha(theme.on_surface, 180),
    }
}

fn button_border_color(hovered: bool, accent: SkiaColor, theme: &Theme) -> SkiaColor {
    if hovered {
        accent
    } else {
        Theme::alpha(theme.on_surface, 100)
    }
}

struct LabeledControlRenderInput<'a> {
    canvas: &'a Canvas,
    label: &'a str,
    direction: LayoutDirection,
    is_focused: bool,
    size: (f32, f32),
    mouse: Point,
    font_cache: &'a mut HashMap<(String, u32), Font>,
    theme: &'a Theme,
}

fn draw_checkbox(checked: bool, input: LabeledControlRenderInput<'_>) {
    let LabeledControlRenderInput {
        canvas,
        label,
        direction,
        is_focused,
        size,
        mouse,
        font_cache,
        theme,
    } = input;
    let box_size = 18.0_f32;
    let box_rect = SkiaRect::from_xywh(
        direction.inline_x(size.0, 0.0, box_size),
        (size.1 - box_size) / 2.0,
        box_size,
        box_size,
    );
    let hovered = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1).contains(mouse);
    let fill = if checked {
        theme.primary
    } else if hovered {
        Theme::alpha(theme.on_surface, 15)
    } else {
        SkiaColor::TRANSPARENT
    };
    if fill != SkiaColor::TRANSPARENT {
        let mut p = Paint::default();
        p.set_color(fill);
        p.set_anti_alias(true);
        canvas.draw_rrect(RRect::new_rect_xy(box_rect, 3.0, 3.0), &p);
    }
    let mut border = Paint::default();
    border.set_style(paint::Style::Stroke);
    border.set_stroke_width(1.5);
    border.set_color(if checked {
        theme.primary
    } else {
        Theme::alpha(theme.on_surface, 120)
    });
    border.set_anti_alias(true);
    // A centered stroke must fit inside the same 18px body as the fill.
    canvas.draw_rrect(
        RRect::new_rect_xy(inset_rect(box_rect, 0.75), 2.25, 2.25),
        &border,
    );
    if checked {
        let cx = box_rect.left + box_size / 2.0;
        let cy = box_rect.top + box_size / 2.0;
        let mut p = Paint::default();
        p.set_color(theme.on_primary);
        p.set_style(paint::Style::Stroke);
        p.set_stroke_width(2.0);
        p.set_anti_alias(true);
        p.set_stroke_cap(paint::Cap::Round);
        p.set_stroke_join(paint::Join::Round);
        canvas.draw_line((cx - 4.5, cy), (cx - 1.5, cy + 3.5), &p);
        canvas.draw_line((cx - 1.5, cy + 3.5), (cx + 4.5, cy - 3.5), &p);
    }
    if !label.is_empty() {
        field::draw_annotation(
            canvas,
            label,
            SkiaRect::from_xywh(
                direction.inline_x(
                    size.0,
                    box_size + crate::spacing::SM,
                    (size.0 - box_size - crate::spacing::SM).max(0.0),
                ),
                0.0,
                (size.0 - box_size - 8.0).max(0.0),
                size.1,
            ),
            theme.font_body,
            Theme::alpha(theme.on_surface, 220),
            direction,
            font_cache,
        );
    }
    if is_focused {
        let focus_w = if label.is_empty() {
            box_size
        } else {
            let f = get_cached_font(font_cache, "sans-serif", theme.font_body);
            let mut p = Paint::default();
            p.set_anti_alias(true);
            box_size + 8.0 + measure_single_line_text(&f, label, &p)
        };
        let focus_h = box_size.max(theme.font_body);
        draw_focus_outline(
            canvas,
            SkiaRect::from_xywh(
                direction.inline_x(size.0, -4.0, focus_w.min(size.0) + 8.0),
                (size.1 - focus_h) / 2.0 - 4.0,
                focus_w.min(size.0) + 8.0,
                focus_h + 8.0,
            ),
            theme.radius_sm,
            theme,
        );
    }
}

fn draw_switch(
    canvas: &Canvas,
    checked: bool,
    is_focused: bool,
    size: (f32, f32),
    mouse: Point,
    theme: &Theme,
    direction: LayoutDirection,
) {
    let track_w = 40.0_f32;
    let track_h = 22.0_f32;
    let thumb_r = 9.0_f32;
    let ty = (size.1 - track_h) / 2.0;
    let hov = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1).contains(mouse);
    let mut tp = Paint::default();
    tp.set_color(if checked {
        theme.primary
    } else if hov {
        Theme::alpha(theme.on_surface, 50)
    } else {
        Theme::alpha(theme.on_surface, 30)
    });
    tp.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(
                direction.inline_x(size.0, 0.0, track_w),
                ty,
                track_w,
                track_h,
            ),
            track_h / 2.0,
            track_h / 2.0,
        ),
        &tp,
    );
    let thumb_x = if checked {
        track_w - thumb_r - 3.0
    } else {
        thumb_r + 3.0
    };
    let mut bp = Paint::default();
    bp.set_color(if checked {
        theme.on_primary
    } else {
        theme.on_surface
    });
    bp.set_anti_alias(true);
    canvas.draw_circle(
        (direction.inline_x(size.0, thumb_x, 0.0), ty + track_h / 2.0),
        thumb_r,
        &bp,
    );
    if is_focused {
        draw_focus_outline_with_colors(
            canvas,
            SkiaRect::from_xywh(
                direction.inline_x(size.0, -3.0, track_w + 6.0),
                ty - 3.0,
                track_w + 6.0,
                track_h + 6.0,
            ),
            track_h / 2.0,
            if checked {
                theme.primary
            } else {
                Theme::alpha(theme.on_surface, 150)
            },
            theme.surface,
        );
    }
}

fn draw_radio(selected: bool, input: LabeledControlRenderInput<'_>) {
    let LabeledControlRenderInput {
        canvas,
        label,
        direction,
        is_focused,
        size,
        mouse,
        font_cache,
        theme,
    } = input;
    let r = 9.0_f32;
    let cx = direction.inline_x(size.0, r, 0.0);
    let cy = size.1 / 2.0;
    let hov = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1).contains(mouse);
    let mut bp = Paint::default();
    bp.set_style(paint::Style::Stroke);
    bp.set_stroke_width(2.0);
    bp.set_color(if selected {
        theme.primary
    } else {
        Theme::alpha(theme.on_surface, 120)
    });
    bp.set_anti_alias(true);
    // Keep the 2px stroke inside the 18px body, including at a viewport edge.
    canvas.draw_circle((cx, cy), r - 1.0, &bp);
    if selected {
        let mut dp = Paint::default();
        dp.set_color(theme.primary);
        dp.set_anti_alias(true);
        canvas.draw_circle((cx, cy), r * 0.5, &dp);
    } else if hov {
        let mut hp = Paint::default();
        hp.set_color(Theme::alpha(theme.primary, 40));
        hp.set_anti_alias(true);
        canvas.draw_circle((cx, cy), r * 0.5, &hp);
    }
    if !label.is_empty() {
        field::draw_annotation(
            canvas,
            label,
            SkiaRect::from_xywh(
                direction.inline_x(
                    size.0,
                    r * 2.0 + crate::spacing::SM,
                    (size.0 - r * 2.0 - crate::spacing::SM).max(0.0),
                ),
                0.0,
                (size.0 - r * 2.0 - 8.0).max(0.0),
                size.1,
            ),
            theme.font_body,
            theme.on_surface,
            direction,
            font_cache,
        );
    }
    if is_focused {
        let focus_w = if label.is_empty() {
            r * 2.0
        } else {
            let f = get_cached_font(font_cache, "sans-serif", theme.font_body);
            let mut p = Paint::default();
            p.set_anti_alias(true);
            r * 2.0 + 8.0 + measure_single_line_text(&f, label, &p)
        };
        let focus_h = (r * 2.0).max(theme.font_body);
        draw_focus_outline(
            canvas,
            SkiaRect::from_xywh(
                direction.inline_x(size.0, -4.0, focus_w.min(size.0) + 8.0),
                (size.1 - focus_h) / 2.0 - 4.0,
                focus_w.min(size.0) + 8.0,
                focus_h + 8.0,
            ),
            theme.radius_sm,
            theme,
        );
    }
}

/// The physical track inset and width, shared by paint, press and drag.
pub(crate) fn slider_track(width: f32) -> (f32, f32) {
    let pad = 16.0_f32.min(width / 2.0);
    (pad, width - pad * 2.0)
}

struct SliderRenderInput<'a> {
    canvas: &'a Canvas,
    value: f32,
    min: f32,
    max: f32,
    direction: LayoutDirection,
    is_focused: bool,
    size: (f32, f32),
    mouse: Point,
    is_dragging: bool,
    theme: &'a Theme,
}

fn draw_slider(input: SliderRenderInput<'_>) {
    let SliderRenderInput {
        canvas,
        value,
        min,
        max,
        direction,
        is_focused,
        size,
        mouse,
        is_dragging,
        theme,
    } = input;
    let track_y = size.1 / 2.0;
    let track_h = 4.0_f32;
    let thumb_r = 8.0_f32;
    let norm = ((value - min) / (max - min).max(f32::EPSILON)).clamp(0.0, 1.0);
    let (pad, track_w) = slider_track(size.0);
    let active_w = norm * track_w;
    let inactive_w = track_w - active_w;
    let thumb_x = pad + direction.inline_x(track_w, active_w, 0.0);
    let hovered = SkiaRect::from_xywh(0.0, 0.0, size.0, size.1).contains(mouse);

    let mut tp = Paint::default();
    tp.set_color(Theme::alpha(theme.on_surface, 40));
    tp.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(
                pad + direction.inline_x(track_w, active_w, inactive_w),
                track_y - track_h / 2.0,
                inactive_w,
                track_h,
            ),
            track_h / 2.0,
            track_h / 2.0,
        ),
        &tp,
    );
    let mut ap = Paint::default();
    ap.set_color(theme.primary);
    ap.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(
                pad + direction.inline_x(track_w, 0.0, active_w),
                track_y - track_h / 2.0,
                active_w,
                track_h,
            ),
            track_h / 2.0,
            track_h / 2.0,
        ),
        &ap,
    );
    let tr = if hovered || is_dragging {
        thumb_r + 2.0
    } else {
        thumb_r
    };
    let tc = if is_dragging {
        Theme::darken(theme.primary, 0.15)
    } else {
        theme.primary
    };
    let mut thp = Paint::default();
    thp.set_color(tc);
    thp.set_anti_alias(true);
    canvas.draw_circle((thumb_x, track_y), tr, &thp);
    if hovered || is_dragging {
        let mut hp = Paint::default();
        hp.set_color(Theme::alpha(theme.primary, 30));
        hp.set_anti_alias(true);
        canvas.draw_circle((thumb_x, track_y), tr + 4.0, &hp);
    }
    if is_focused {
        draw_focus_outline(
            canvas,
            SkiaRect::from_xywh(1.0, 1.0, (size.0 - 2.0).max(0.0), (size.1 - 2.0).max(0.0)),
            theme.radius_sm,
            theme,
        );
    }
}

fn draw_spinner(canvas: &Canvas, angle_deg: f32, size: (f32, f32), theme: &Theme) {
    let cx = size.0 / 2.0;
    let cy = size.1 / 2.0;
    let r = (size.0.min(size.1) / 2.0 - 3.0).max(4.0);
    draw_spinner_arc(canvas, angle_deg, Point::new(cx, cy), r, 3.0, theme.primary);
}

fn draw_spinner_arc(
    canvas: &Canvas,
    angle_deg: f32,
    center: Point,
    r: f32,
    stroke: f32,
    color: SkiaColor,
) {
    canvas.save();
    canvas.translate(center);
    let mut tp = Paint::default();
    tp.set_style(paint::Style::Stroke);
    tp.set_stroke_width(stroke);
    tp.set_color(Theme::alpha(color, 30));
    tp.set_anti_alias(true);
    canvas.draw_circle((0.0, 0.0), r, &tp);
    let arc = SkiaRect::from_xywh(-r, -r, r * 2.0, r * 2.0);
    let mut ap = Paint::default();
    ap.set_style(paint::Style::Stroke);
    ap.set_stroke_width(stroke);
    ap.set_color(color);
    ap.set_anti_alias(true);
    ap.set_stroke_cap(paint::Cap::Round);
    canvas.draw_arc(arc, angle_deg - 90.0, 270.0, false, &ap);
    canvas.restore();
}

fn draw_divider(canvas: &Canvas, orientation: Orientation, size: (f32, f32), theme: &Theme) {
    let mut p = Paint::default();
    p.set_color(Theme::alpha(theme.on_surface, 30));
    p.set_stroke_width(1.0);
    p.set_style(paint::Style::Stroke);
    match orientation {
        Orientation::Horizontal => {
            canvas.draw_line((0.0, size.1 / 2.0), (size.0, size.1 / 2.0), &p)
        }
        Orientation::Vertical => canvas.draw_line((size.0 / 2.0, 0.0), (size.0 / 2.0, size.1), &p),
    };
}

fn draw_image(
    canvas: &Canvas,
    data: &[u8],
    size: (f32, f32),
    radius: f32,
    scale: f32,
    cache: &mut ImageRenderCache,
) {
    use skia_safe::Matrix;
    if data.len() > MAX_ENCODED_IMAGE_BYTES {
        return;
    }
    if is_svg_image(data) {
        draw_svg_image(canvas, data, size, radius, scale, cache);
        return;
    }

    let Some(decoded) = cached_raster_image(data, cache) else {
        return;
    };

    let iw = decoded.width;
    let ih = decoded.height;
    if iw <= 0 || ih <= 0 {
        return;
    }

    if radius > 0.0 {
        canvas.save();
        canvas.clip_rrect(
            RRect::new_rect_xy(
                SkiaRect::from_xywh(0.0, 0.0, size.0, size.1),
                radius,
                radius,
            ),
            None,
            true,
        );
    }
    let m = Matrix::scale((size.0 / iw as f32, size.1 / ih as f32));
    canvas.save();
    canvas.concat(&m);
    canvas.draw_image(&decoded.image, (0.0_f32, 0.0_f32), Some(&Paint::default()));
    canvas.restore();
    if radius > 0.0 {
        canvas.restore();
    }
}

fn cached_raster_image(
    data: &[u8],
    cache: &mut ImageRenderCache,
) -> Option<crate::render::image::RutterDecodedImage> {
    let key = stable_bytes_hash(data);
    if let Some(decoded) = cache.raster_image(key) {
        return Some(decoded);
    }
    let decoded = decode_rutter_image(data).ok()?;
    cache.insert_raster_image(key, decoded.clone());
    Some(decoded)
}

fn draw_svg_image(
    canvas: &Canvas,
    data: &[u8],
    size: (f32, f32),
    radius: f32,
    scale: f32,
    cache: &mut ImageRenderCache,
) {
    if !validate_svg_source(data) || checked_svg_raster_size(size, scale).is_none() {
        return;
    }
    let key = svg_cache_key(data, size, scale);
    let Some(image) = cached_svg_image(data, size, scale, key, cache) else {
        return;
    };

    clip_image_radius(canvas, size, radius);
    draw_cached_svg_image(canvas, &image, size);
    if radius > 0.0 {
        canvas.restore();
    }
}

fn cached_svg_image(
    data: &[u8],
    size: (f32, f32),
    scale: f32,
    key: SvgImageCacheKey,
    cache: &mut ImageRenderCache,
) -> Option<skia_safe::Image> {
    if let Some(image) = cache.svg_image(key) {
        return Some(image);
    }
    let image = rasterize_svg_image(data, size, scale)?;
    cache.insert_svg_image(key, image.clone());
    Some(image)
}

fn rasterize_svg_image(data: &[u8], size: (f32, f32), scale: f32) -> Option<skia_safe::Image> {
    use skia_safe::{Color, FontMgr, Size, svg::Dom};

    if !validate_svg_source(data) {
        return None;
    }
    let image_size = checked_svg_raster_size(size, scale)?;
    let Ok(mut dom) = Dom::from_bytes(data, FontMgr::empty()) else {
        return None;
    };
    let svg_size = svg_intrinsic_size(data).unwrap_or(size);
    let fit_scale = svg_fit_scale(svg_size, size);
    let offset = centered_svg_offset(svg_size, size, fit_scale);
    let mut surface = skia_safe::surfaces::raster_n32_premul(image_size)?;
    surface.canvas().clear(Color::TRANSPARENT);
    surface.canvas().scale((scale, scale));
    surface.canvas().translate(offset);
    surface.canvas().scale((fit_scale, fit_scale));

    dom.set_container_size(Size::new(svg_size.0, svg_size.1));
    dom.render(surface.canvas());
    Some(surface.image_snapshot())
}

fn svg_intrinsic_size(data: &[u8]) -> Option<(f32, f32)> {
    let source = std::str::from_utf8(data).ok()?;
    let tag = source.split('>').next()?;
    let width = svg_number_attr(tag, "width")?;
    let height = svg_number_attr(tag, "height")?;
    Some((width, height))
}

fn svg_number_attr(tag: &str, name: &str) -> Option<f32> {
    let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let rest = tag.get(start..)?;
    let value = rest.split('"').next()?;
    value.parse::<f32>().ok().filter(|size| *size > 0.0)
}

fn svg_fit_scale(svg_size: (f32, f32), target_size: (f32, f32)) -> f32 {
    let sx = target_size.0 / svg_size.0.max(1.0);
    let sy = target_size.1 / svg_size.1.max(1.0);
    sx.min(sy)
}

fn centered_svg_offset(svg_size: (f32, f32), target_size: (f32, f32), scale: f32) -> (f32, f32) {
    (
        (target_size.0 - svg_size.0 * scale) * 0.5,
        (target_size.1 - svg_size.1 * scale) * 0.5,
    )
}

fn draw_cached_svg_image(canvas: &Canvas, image: &skia_safe::Image, size: (f32, f32)) {
    let sx = size.0 / image.width().max(1) as f32;
    let sy = size.1 / image.height().max(1) as f32;
    canvas.save();
    canvas.scale((sx, sy));
    canvas.draw_image(image, (0.0_f32, 0.0_f32), Some(&Paint::default()));
    canvas.restore();
}

fn svg_cache_key(data: &[u8], size: (f32, f32), scale: f32) -> SvgImageCacheKey {
    SvgImageCacheKey {
        data_hash: stable_bytes_hash(data),
        width: size.0.ceil() as u32,
        height: size.1.ceil() as u32,
        scale_bits: scale.to_bits(),
    }
}

fn clip_image_radius(canvas: &Canvas, size: (f32, f32), radius: f32) {
    if radius <= 0.0 {
        return;
    }
    canvas.save();
    canvas.clip_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(0.0, 0.0, size.0, size.1),
            radius,
            radius,
        ),
        None,
        true,
    );
}

fn is_svg_image(data: &[u8]) -> bool {
    let Ok(source) = std::str::from_utf8(data) else {
        return false;
    };
    let trimmed = source.trim_start();
    trimmed.starts_with("<svg") || trimmed.starts_with("<?xml") && trimmed.contains("<svg")
}

pub(crate) struct SelectTriggerRenderInput<'a> {
    pub(crate) canvas: &'a Canvas,
    pub(crate) options: &'a [&'a str],
    pub(crate) selected_index: usize,
    pub(crate) is_open: bool,
    pub(crate) label: &'a str,
    pub(crate) placeholder: &'a str,
    pub(crate) is_focused: bool,
    pub(crate) size: (f32, f32),
    pub(crate) mouse: Point,
    pub(crate) font_cache: &'a mut HashMap<(String, u32), Font>,
    pub(crate) theme: &'a Theme,
    pub(crate) direction: LayoutDirection,
}

pub(crate) fn draw_select_trigger(input: SelectTriggerRenderInput<'_>) {
    let body = crate::layout::field::FieldInsets::new(input.label, None).body(input.size);
    let canvas = input.canvas;
    canvas.save();
    canvas.clip_rect(
        SkiaRect::from_xywh(0.0, 0.0, input.size.0, input.size.1),
        None,
        false,
    );
    field::draw_annotations(
        canvas,
        input.size,
        input.label,
        None,
        input.is_focused || input.is_open,
        input.direction,
        input.font_cache,
        input.theme,
    );
    canvas.translate((body.left, body.top));
    if body.width() > 0.0 && body.height() > 0.0 {
        draw_select_trigger_body(SelectTriggerRenderInput {
            size: (body.width(), body.height()),
            mouse: Point::new(input.mouse.x - body.left, input.mouse.y - body.top),
            label: "",
            ..input
        });
    }
    canvas.restore();
}

fn draw_select_trigger_body(input: SelectTriggerRenderInput<'_>) {
    let SelectTriggerRenderInput {
        canvas,
        options,
        selected_index,
        is_open,
        label: _,
        placeholder,
        is_focused,
        size,
        mouse,
        font_cache,
        theme,
        direction,
    } = input;
    let closed_h = size.1;
    let hovered = SkiaRect::from_xywh(0.0, 0.0, size.0, closed_h).contains(mouse);
    let mut bg = Paint::default();
    bg.set_color(if hovered {
        Theme::alpha(theme.on_surface, 10)
    } else {
        theme.surface
    });
    bg.set_anti_alias(true);
    canvas.draw_rrect(rrect((size.0, closed_h), theme.radius_sm), &bg);
    let mut brd = Paint::default();
    brd.set_style(paint::Style::Stroke);
    brd.set_stroke_width(1.0);
    brd.set_color(if is_open || is_focused {
        theme.primary
    } else {
        Theme::alpha(theme.on_surface, 80)
    });
    brd.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            inset_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, closed_h), 0.5),
            (theme.radius_sm - 0.5).max(0.0),
            (theme.radius_sm - 0.5).max(0.0),
        ),
        &brd,
    );
    let chevron_direction = if is_open {
        ControlChevronDirection::Up
    } else {
        ControlChevronDirection::Down
    };
    let chevron_x = match direction {
        LayoutDirection::Ltr => size.0 - 15.0,
        LayoutDirection::Rtl => 15.0,
    };
    let chevron_bounds = draw_control_chevron(
        canvas,
        Point::new(chevron_x, closed_h / 2.0),
        4.0,
        chevron_direction,
        Theme::alpha(theme.on_surface, 160),
    );
    let display = options.get(selected_index).copied().unwrap_or(placeholder);
    let text_color = if display == placeholder {
        Theme::alpha(theme.on_surface, 100)
    } else {
        theme.on_surface
    };
    let font = get_cached_font(font_cache, "sans-serif", theme.font_body);
    let mut text_paint = Paint::default();
    text_paint.set_color(text_color);
    text_paint.set_anti_alias(true);
    let display_width = measure_single_line_text(&font, display, &text_paint);
    let text_clip = match direction {
        LayoutDirection::Ltr => SkiaRect::from_ltrb(
            8.0,
            0.0,
            (chevron_bounds.left - CONTROL_ICON_TEXT_GAP).max(8.0),
            closed_h,
        ),
        LayoutDirection::Rtl => SkiaRect::from_ltrb(
            (chevron_bounds.right + CONTROL_ICON_TEXT_GAP).min(size.0 - 8.0),
            0.0,
            size.0 - 8.0,
            closed_h,
        ),
    };
    canvas.save();
    canvas.clip_rect(text_clip, None, true);
    draw_single_line_text(
        canvas,
        display,
        (
            inline_text_x(direction, size.0, display_width, 8.0),
            closed_h / 2.0 + theme.font_body / 3.0,
        ),
        &font,
        &text_paint,
    );
    canvas.restore();
    if is_focused {
        draw_focus_outline(
            canvas,
            // The shared outline extends 1.75px beyond its path. Keep the
            // complete ring and its antialias fringe inside the clipped body.
            inset_rect(SkiaRect::from_xywh(0.0, 0.0, size.0, closed_h), 2.5),
            theme.radius_sm,
            theme,
        );
    }
}

fn inline_text_x(direction: LayoutDirection, width: f32, text_width: f32, padding: f32) -> f32 {
    match direction {
        LayoutDirection::Ltr => padding,
        LayoutDirection::Rtl => (width - text_width - padding).max(padding),
    }
}

fn draw_tooltip_popup(
    canvas: &Canvas,
    text: &str,
    mouse: Point,
    font_cache: &mut HashMap<(String, u32), Font>,
    theme: &Theme,
) {
    let f = get_cached_font(font_cache, "sans-serif", theme.font_small);
    let mut tp = Paint::default();
    tp.set_color(theme.on_primary);
    tp.set_anti_alias(true);
    let tw = measure_single_line_text(&f, text, &tp);
    let pad = 6.0_f32;
    let tt_w = tw + pad * 2.0;
    let tt_h = theme.font_small + pad * 2.0;
    let mut bg = Paint::default();
    bg.set_color(Theme::alpha(theme.on_surface, 220));
    bg.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(mouse.x + 12.0, mouse.y - tt_h - 4.0, tt_w, tt_h),
            3.0,
            3.0,
        ),
        &bg,
    );
    draw_single_line_text(
        canvas,
        text,
        (mouse.x + 12.0 + pad, mouse.y - 4.0 - pad),
        &f,
        &tp,
    );
}

fn draw_scrollbar(
    canvas: &Canvas,
    size: (f32, f32),
    state: Option<&crate::engine::widget_state::ScrollState>,
    theme: &Theme,
) {
    let Some(s) = state else {
        return;
    };
    if s.content_height <= s.viewport_h {
        return;
    }
    let ratio = s.thumb_ratio();
    let thumb_h = (size.1 * ratio).max(20.0);
    let sb_x = size.0 - SCROLLBAR_W - 2.0;
    let mut tp = Paint::default();
    tp.set_color(Theme::alpha(theme.on_surface, 20));
    tp.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(sb_x, 0.0, SCROLLBAR_W, size.1),
            SCROLLBAR_W / 2.0,
            SCROLLBAR_W / 2.0,
        ),
        &tp,
    );
    let mut sp = Paint::default();
    sp.set_color(Theme::alpha(theme.on_surface, 80));
    sp.set_anti_alias(true);
    canvas.draw_rrect(
        RRect::new_rect_xy(
            SkiaRect::from_xywh(sb_x, s.thumb_y(), SCROLLBAR_W, thumb_h),
            SCROLLBAR_W / 2.0,
            SCROLLBAR_W / 2.0,
        ),
        &sp,
    );
}

fn rrect(size: (f32, f32), r: f32) -> RRect {
    RRect::new_rect_xy(SkiaRect::from_xywh(0.0, 0.0, size.0, size.1), r, r)
}

#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        collections::{BTreeSet, HashMap},
        rc::Rc,
    };

    use cosmic_text::{FontSystem, SwashCache};
    use skia_safe::{
        Canvas, Color, Font, Point, Rect as SkiaRect, Surface, Vector, rrect::Corner, surfaces,
    };
    use taffy::prelude::{Dimension, NodeId, Size, Style, TaffyTree};
    use winit::dpi::PhysicalSize;

    use super::{
        ImageRenderCache, RichTextRenderer, VirtualSelectionPaint, accordion_header_shape,
        draw_image, draw_virtual_grid, draw_widgets, is_svg_image, svg_cache_key,
        virtual_grid_scrollbar_metrics, visible_carousel_selection,
    };
    use crate::engine::widget_state::VirtualGridState;
    use crate::layout::{SCROLLBAR_W, build_taffy_tree, compute_layout};
    use crate::render::text::TextBufferCache;
    use crate::theme::Theme;
    use crate::widget::Widget;
    use crate::widgets::carousel::geometry::CarouselItemFrame;

    fn grid_item(index: usize) -> Option<String> {
        Some(format!("Item {index}"))
    }

    #[test]
    fn offscreen_carousel_selection_uses_collection_focus_fallback() {
        let frames = [CarouselItemFrame {
            index: 4,
            x: 0.0,
            width: 200.0,
        }];
        assert_eq!(
            visible_carousel_selection(Some(4), &frames, (200.0, 100.0)),
            Some(4)
        );
        assert_eq!(
            visible_carousel_selection(Some(2), &frames, (200.0, 100.0)),
            None
        );
        let overscan = [CarouselItemFrame {
            index: 5,
            x: 200.0,
            width: 200.0,
        }];
        assert_eq!(
            visible_carousel_selection(Some(5), &overscan, (200.0, 100.0)),
            None
        );
        let leading_overscan = [CarouselItemFrame {
            index: 3,
            x: -200.0,
            width: 200.0,
        }];
        assert_eq!(
            visible_carousel_selection(Some(3), &leading_overscan, (200.0, 100.0)),
            None
        );
        let trailing_sliver = [CarouselItemFrame {
            index: 6,
            x: 199.0,
            width: 200.0,
        }];
        assert_eq!(
            visible_carousel_selection(Some(6), &trailing_sliver, (200.0, 100.0)),
            None
        );
        let leading_sliver = [CarouselItemFrame {
            index: 2,
            x: -199.0,
            width: 200.0,
        }];
        assert_eq!(
            visible_carousel_selection(Some(2), &leading_sliver, (200.0, 100.0)),
            None
        );
    }

    #[test]
    fn image_detection_accepts_svg_sources() {
        assert!(is_svg_image(
            br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#
        ));
        assert!(is_svg_image(
            br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"></svg>"#
        ));
        assert!(!is_svg_image(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn rounded_container_clip_keeps_child_out_of_corner_pixels() {
        let widget = rounded_container_widget();
        let widget_states = HashMap::new();
        let layout_fonts = Rc::new(RefCell::new(FontSystem::new()));
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, layout_fonts.clone(), &widget_states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(20, 20),
            layout_fonts,
            &RichTextRenderer::default(),
        );
        let mut surface = surfaces::raster_n32_premul((20, 20)).unwrap();
        surface.canvas().clear(Color::TRANSPARENT);
        draw_test_widget_tree(surface.canvas(), &taffy, root, &widget, &widget_states);

        assert_eq!(pixel_at(&mut surface, 0, 0), Color::TRANSPARENT);
        assert_eq!(pixel_at(&mut surface, 10, 10), Color::BLUE);
    }

    #[test]
    fn expanded_accordion_body_uses_its_taffy_header_offset_once() {
        let mut surface = rendered_expanded_colored_accordion(0.0);

        assert_eq!(pixel_at(&mut surface, 50, 50), Color::BLUE);
        assert_eq!(pixel_at(&mut surface, 50, 94), Color::TRANSPARENT);
    }

    #[test]
    fn expanded_accordion_body_squares_only_top_container_corners() {
        let mut surface = rendered_expanded_colored_accordion(8.0);

        assert_eq!(pixel_at(&mut surface, 1, 45), Color::BLUE);
        assert_eq!(pixel_at(&mut surface, 98, 45), Color::BLUE);
        assert_eq!(pixel_at(&mut surface, 1, 62), Color::TRANSPARENT);
        assert_eq!(pixel_at(&mut surface, 98, 62), Color::TRANSPARENT);
    }

    #[test]
    fn expanded_accordion_header_squares_only_lower_corners() {
        let expanded =
            accordion_header_shape(SkiaRect::from_xywh(0.0, 0.0, 100.0, 44.0), 8.0, true);
        let collapsed =
            accordion_header_shape(SkiaRect::from_xywh(0.0, 0.0, 100.0, 44.0), 8.0, false);

        assert_eq!(expanded.radii(Corner::UpperLeft), Vector::new(8.0, 8.0));
        assert_eq!(expanded.radii(Corner::UpperRight), Vector::new(8.0, 8.0));
        assert_eq!(expanded.radii(Corner::LowerRight), Vector::new(0.0, 0.0));
        assert_eq!(expanded.radii(Corner::LowerLeft), Vector::new(0.0, 0.0));
        assert_eq!(collapsed.radii(Corner::LowerRight), Vector::new(8.0, 8.0));
        assert_eq!(collapsed.radii(Corner::LowerLeft), Vector::new(8.0, 8.0));
    }

    #[test]
    fn float_counter_renders_fractional_text_and_guards_invalid_steps() {
        let style = Style {
            size: Size::from_lengths(160.0, 40.0),
            ..Style::default()
        };
        let mut integer = rendered_counter(&Widget::counter(
            1,
            0,
            2,
            1,
            |_| (),
            style.clone(),
            "Amount",
        ));
        let mut fractional = rendered_counter(&Widget::counter(
            1.25,
            0.0,
            2.0,
            0.25,
            |_| (),
            style.clone(),
            "Amount",
        ));
        let mut invalid = rendered_counter(&Widget::counter(
            1.25,
            0.0,
            2.0,
            f64::NAN,
            |_| (),
            style,
            "Amount",
        ));

        let integer_pixels = integer.peek_pixels().unwrap();
        let fractional_pixels = fractional.peek_pixels().unwrap();
        assert!((40..120).any(|x| {
            (0..40).any(|y| integer_pixels.get_color((x, y)) != fractional_pixels.get_color((x, y)))
        }));
        assert_ne!(
            pixel_at(&mut fractional, 10, 10),
            pixel_at(&mut invalid, 10, 10)
        );
        assert_ne!(
            pixel_at(&mut fractional, 150, 10),
            pixel_at(&mut invalid, 150, 10)
        );
    }

    fn rendered_counter(widget: &Widget<'_, ()>) -> Surface {
        let widget_states = HashMap::new();
        let layout_fonts = Rc::new(RefCell::new(FontSystem::new()));
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, widget, layout_fonts.clone(), &widget_states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(160, 40),
            layout_fonts,
            &RichTextRenderer::default(),
        );
        let mut surface = surfaces::raster_n32_premul((160, 40)).unwrap();
        surface.canvas().clear(Color::TRANSPARENT);
        draw_test_widget_tree(surface.canvas(), &taffy, root, widget, &widget_states);
        surface
    }

    fn rounded_container_widget() -> Widget<'static, ()> {
        Widget::Container {
            child: Box::new(Widget::Container {
                child: Box::new(Widget::Spacer {
                    style: fixed_style(),
                }),
                style: fixed_style(),
                color: Some(Color::BLUE),
                radius: 0.0,
            }),
            style: fixed_style(),
            color: Some(Color::RED),
            radius: 8.0,
        }
    }

    fn expanded_colored_accordion(radius: f32) -> Widget<'static, ()> {
        let body_style = Style {
            size: Size::from_lengths(100.0, 20.0),
            ..Style::default()
        };
        Widget::Accordion {
            id: 17,
            title: "Details",
            expanded: true,
            on_toggle: (),
            child: Box::new(Widget::Container {
                child: Box::new(Widget::Spacer {
                    style: body_style.clone(),
                }),
                style: body_style,
                color: Some(Color::BLUE),
                radius,
            }),
            style: Style {
                size: Size {
                    width: Dimension::length(100.0),
                    height: Dimension::auto(),
                },
                ..Style::default()
            },
        }
    }

    fn rendered_expanded_colored_accordion(radius: f32) -> Surface {
        let widget = expanded_colored_accordion(radius);
        let widget_states = HashMap::new();
        let layout_fonts = Rc::new(RefCell::new(FontSystem::new()));
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, layout_fonts.clone(), &widget_states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(100, 120),
            layout_fonts,
            &RichTextRenderer::default(),
        );
        let mut surface = surfaces::raster_n32_premul((100, 120)).unwrap();
        surface.canvas().clear(Color::TRANSPARENT);
        draw_test_widget_tree(surface.canvas(), &taffy, root, &widget, &widget_states);
        surface
    }

    fn fixed_style() -> Style {
        Style {
            size: Size {
                width: Dimension::length(20.0),
                height: Dimension::length(20.0),
            },
            ..Style::default()
        }
    }

    fn draw_test_widget_tree(
        canvas: &Canvas,
        taffy: &TaffyTree<crate::layout::RutterContext>,
        root: NodeId,
        widget: &Widget<'_, ()>,
        widget_states: &HashMap<u64, crate::engine::widget_state::WidgetState>,
    ) {
        let mut fonts = FontSystem::new();
        let mut swash = SwashCache::new();
        let mut font_cache = HashMap::<(String, u32), Font>::new();
        let mut text_cache = TextBufferCache::default();
        draw_widgets(
            canvas,
            taffy,
            root,
            widget,
            &mut fonts,
            &mut swash,
            Point::new(-1.0, -1.0),
            None,
            &HashMap::new(),
            widget_states,
            &mut font_cache,
            &mut text_cache,
            true,
            &Theme::default(),
            1.0,
        );
    }

    #[test]
    fn draw_image_renders_svg_data() {
        let mut surface = surfaces::raster_n32_premul((12, 12)).unwrap();
        let mut image_cache = ImageRenderCache::default();
        draw_image(
            surface.canvas(),
            red_svg(),
            (12.0, 12.0),
            0.0,
            1.0,
            &mut image_cache,
        );

        assert_ne!(pixel_at(&mut surface, 6, 6), Color::TRANSPARENT);
    }

    #[test]
    fn draw_image_reuses_svg_cache_entry() {
        let mut surface = surfaces::raster_n32_premul((12, 12)).unwrap();
        let mut image_cache = ImageRenderCache::default();

        draw_test_svg(&mut surface, &mut image_cache);
        draw_test_svg(&mut surface, &mut image_cache);

        assert!(
            image_cache
                .svg_image(svg_cache_key(red_svg(), (12.0, 12.0), 1.0))
                .is_some()
        );
    }

    #[test]
    fn draw_image_scales_intrinsic_svg_size_without_clipping() {
        let mut surface = surfaces::raster_n32_premul((24, 24)).unwrap();
        let mut image_cache = ImageRenderCache::default();
        draw_image(
            surface.canvas(),
            large_red_svg(),
            (24.0, 24.0),
            0.0,
            1.0,
            &mut image_cache,
        );

        assert_ne!(pixel_at(&mut surface, 20, 20), Color::TRANSPARENT);
    }

    #[test]
    fn draw_image_rejects_svg_raster_output_above_pixel_budget() {
        let mut surface = surfaces::raster_n32_premul((12, 12)).unwrap();
        let mut image_cache = ImageRenderCache::default();

        draw_image(
            surface.canvas(),
            red_svg(),
            (4097.0, 4096.0),
            0.0,
            1.0,
            &mut image_cache,
        );

        assert!(
            image_cache
                .svg_image(svg_cache_key(red_svg(), (4097.0, 4096.0), 1.0))
                .is_none()
        );
    }

    #[test]
    fn virtual_grid_scrollbar_metrics_use_grid_state_methods() {
        let state = grid_state();
        let metrics = virtual_grid_scrollbar_metrics(Some(&state), 0.0, 20.0, 60, 3, 20, 80.0);

        assert_eq!(
            metrics,
            Some((state.thumb_ratio(20.0, 60, 3), state.thumb_y(20.0, 60, 3)))
        );
    }

    #[test]
    fn draw_virtual_grid_renders_scrollbar_thumb() {
        let theme = Theme::dark();
        let state = grid_state();
        let selected = BTreeSet::new();
        let mut surface = surfaces::raster_n32_premul((120, 80)).unwrap();
        let mut font_cache = HashMap::new();

        draw_virtual_grid(
            surface.canvas(),
            &3,
            &20.0,
            &60,
            &grid_item,
            Some(&state),
            state.scroll_y,
            VirtualSelectionPaint {
                selected: &selected,
                active: None,
                focused: false,
            },
            None,
            (120.0, 80.0),
            Point::new(-1.0, -1.0),
            &mut font_cache,
            &theme,
        );

        assert_ne!(
            pixel_at(&mut surface, scrollbar_x(), 18),
            pixel_at(&mut surface, scrollbar_x(), 70)
        );
    }

    fn grid_state() -> VirtualGridState {
        VirtualGridState {
            scroll_y: 40.0,
            viewport_w: 120.0,
            viewport_h: 80.0,
            selected_item: None,
            hovered_item: None,
        }
    }

    fn scrollbar_x() -> i32 {
        (120.0 - SCROLLBAR_W - 2.0 + SCROLLBAR_W / 2.0) as i32
    }

    fn red_svg() -> &'static [u8] {
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12">
<rect width="12" height="12" fill="#ff0000"/>
</svg>"##
    }

    fn large_red_svg() -> &'static [u8] {
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">
<rect width="48" height="48" fill="#ff0000"/>
</svg>"##
    }

    fn draw_test_svg(surface: &mut Surface, image_cache: &mut ImageRenderCache) {
        draw_image(
            surface.canvas(),
            red_svg(),
            (12.0, 12.0),
            0.0,
            1.0,
            image_cache,
        );
    }

    fn pixel_at(surface: &mut Surface, x: i32, y: i32) -> Color {
        surface.peek_pixels().unwrap().get_color((x, y))
    }
}
