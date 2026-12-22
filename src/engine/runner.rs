// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

// ============================================================
// Rutter Framework — engine/runner.rs
// ============================================================

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use cosmic_text::{Action, Edit, FontSystem, Motion};
use skia_safe::{Contains, Point, Rect as SkiaRect};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{
        ButtonSource, ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, PointerKind,
        PointerSource, StartCause, WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{WindowAttributes, WindowId},
};
use zeroize::Zeroize;

use super::gpu::{BackendType, GraphicsError};
use super::run_error::RutterRunError;
use super::{InputRuntime, RutterEngine, validate_runtime_reconstruction};
use crate::app::AppLogic;
use crate::engine::widget_state::WidgetState;
use crate::i18n::LayoutDirection;
use crate::input_limits::{
    InputLimitError, InputLimits, copy_text_with_reserve, validate_clipboard_source, validate_text,
    validate_utf8_range,
};
use crate::input_state::InputWidgetState;
use crate::render::dropdown_menu_overlay::{
    DropdownMenuOverlayHit, hit_test_dropdown_menu_overlay,
};
use crate::render::hit_test::{
    HitResult, PopoverOverlayHit, ScrollbarAxis, find_context_menu_target_with_metadata,
    find_scroll_focus, find_scroll_focus_with_motion, find_scrollbar_drag_hit,
    hit_test_context_menu_overlay_with_direction,
};
#[cfg(test)]
use crate::render::hit_test::{hit_test, hit_test_popover_overlay};
use crate::render::search_overlay::{
    SearchOverlayHit, SearchOverlayHitInput, hit_test_search_overlay,
};
use crate::render::select_overlay::collector::{
    collect_open_dropdown_overlays_with_resources as collect_open_dropdown_overlays,
    collect_open_select_overlays,
};
use crate::render::select_overlay::hit_test_select_overlay;
use crate::render::slider_track;
use crate::text_controls::{TextControlNormalizer, TextControlPolicy};
use crate::widget::{CustomPoint, CustomPointerEvent, CustomSize};

mod accessibility_actions;
#[cfg(test)]
mod avatar_tests;
#[cfg(test)]
mod badge_tests;
#[cfg(test)]
mod breadcrumb_tests;
#[cfg(test)]
mod captured_composed_tests;
#[cfg(test)]
mod captured_native_tests;
#[cfg(test)]
mod menubar_tests;

#[cfg(test)]
mod captured_search_tests;

#[cfg(test)]
#[path = "../../tests/unit/carousel_runner_unit_tests.rs"]
mod carousel_regressions;
mod counter;
mod custom;
#[cfg(test)]
mod direction_provider_tests;
mod drawer;
#[cfg(test)]
mod drawer_tests;
mod dropdown_keyboard;
mod dropdown_pointer;
#[cfg(test)]
mod dynamic_island_demo_tests;
mod file_tree;
#[cfg(test)]
mod input_navigation_tests;
#[cfg(test)]
#[path = "../../examples/widgets/layout.rs"]
#[expect(
    dead_code,
    reason = "Runner regressions reuse page composition, not every layout helper"
)]
mod layout;
mod menubar;
#[cfg(all(test, target_os = "linux"))]
mod native_integration;
mod native_menu;
mod pointer_region;
#[cfg(test)]
#[path = "../../examples/widgets/theme_selector.rs"]
mod theme_selector;

mod popup_coordination;
mod scroll_navigation;
#[cfg(test)]
mod scroll_regressions;
mod search;
mod secondary_pointer;
mod shortcut;
mod table;
#[cfg(test)]
mod vgrid_demo_tests;
#[cfg(test)]
mod virtual_search_tests;
mod virtual_selection;

use self::secondary_pointer::{SecondaryPointerBlockers, has_visible_blocking_overlay};

/// Wheel-scroll target floating above the page: suggestions and Select
/// popups scroll their own rows instead of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WheelPopupTarget {
    Select(u64),
    Search(u64),
}

const ANIMATION_FRAME_INTERVAL: Duration = Duration::from_millis(16);

fn is_bidi_override_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

fn skip_ansi_escape(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    match chars.peek().copied() {
        Some('[') => {
            chars.next();
            for ch in chars.by_ref() {
                if ('@'..='~').contains(&ch) {
                    break;
                }
            }
        }
        Some(']') => {
            chars.next();
            let mut saw_escape = false;
            for ch in chars.by_ref() {
                if ch == '\u{0007}' {
                    break;
                }
                if saw_escape && ch == '\\' {
                    break;
                }
                saw_escape = ch == '\u{001B}';
            }
        }
        Some(_) => {
            chars.next();
        }
        None => {}
    }
}

fn sanitize_input_text(
    text: &str,
    allow_newlines: bool,
    limits: InputLimits,
) -> Result<String, InputLimitError> {
    validate_clipboard_source(text, limits)?;
    let mut sanitized = reserve_clipboard_text(text.len())?;
    append_sanitized_clipboard(text, allow_newlines, &mut sanitized);
    if let Err(error) = validate_text(&sanitized, limits) {
        sanitized.zeroize();
        return Err(error);
    }
    Ok(sanitized)
}

fn sanitize_clipboard_text(
    text: &str,
    allow_newlines: bool,
    limits: InputLimits,
) -> Result<String, InputLimitError> {
    sanitize_input_text(text, allow_newlines, limits)
}

fn reserve_clipboard_text(bytes: usize) -> Result<String, InputLimitError> {
    let mut sanitized = String::new();
    sanitized
        .try_reserve(bytes)
        .map_err(|_| InputLimitError::AllocationFailed {
            requested_bytes: bytes,
            operation: "sanitized clipboard text",
        })?;
    Ok(sanitized)
}

fn append_sanitized_clipboard(text: &str, allow_newlines: bool, sanitized: &mut String) {
    let mut chars = text.chars().peekable();
    let policy = TextControlPolicy::from_allows_line_breaks(allow_newlines);
    let mut normalizer = TextControlNormalizer::new(policy);

    while let Some(ch) = chars.next() {
        if ch == '\u{001B}' {
            skip_ansi_escape(&mut chars);
            continue;
        }

        if is_bidi_override_char(ch) {
            continue;
        }

        normalizer.append_character(ch, sanitized);
    }
}

fn copy_input_text(
    state: &InputWidgetState,
    limits: InputLimits,
) -> Result<String, InputLimitError> {
    let text_bytes = state.text_byte_len();
    if text_bytes > limits.max_bytes {
        return Err(InputLimitError::BytesExceeded {
            actual: text_bytes,
            max: limits.max_bytes,
        });
    }

    let text = state.text();
    let Some(selection) = state.selection.filter(|selection| !selection.is_empty()) else {
        return Ok(text);
    };
    let (start, end) = selection.normalized();
    validate_utf8_range(&text, start, end)?;
    let selected = text
        .get(start..end)
        .ok_or(InputLimitError::InvalidUtf8Range {
            start,
            end,
            text_bytes: text.len(),
        })?;
    copy_text_with_reserve(selected, "clipboard copy")
}

fn update_shift_selection(
    state: &mut InputWidgetState,
    key: &Key,
    ctrl: bool,
    font_system: &mut FontSystem,
    page_height: Option<f32>,
) {
    let Ok(before) = state.try_cursor_byte_index() else {
        state.clear_selection();
        return;
    };
    state.selection_anchor.get_or_insert(before);
    move_input_cursor(state, key, ctrl, font_system, page_height);
    update_selection_after_motion(state);
}

fn move_input_cursor(
    state: &mut InputWidgetState,
    key: &Key,
    ctrl: bool,
    fonts: &mut FontSystem,
    page_height: Option<f32>,
) {
    state.normalize_cursor();
    match key {
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight) if ctrl => {
            state.move_word_start(fonts, *key == Key::Named(NamedKey::ArrowRight));
        }
        Key::Named(NamedKey::PageUp | NamedKey::PageDown) => {
            if let Some(height) = page_height {
                state.move_page(fonts, height, *key == Key::Named(NamedKey::PageDown));
            }
        }
        _ => {
            if let Some(action) = map_key(key, ctrl) {
                state.editor.action(fonts, action);
            }
        }
    }
    state.normalize_cursor();
}

fn update_selection_after_motion(state: &mut InputWidgetState) {
    let Some(anchor) = state.selection_anchor else {
        return;
    };
    let Ok(end) = state.try_cursor_byte_index() else {
        state.clear_selection();
        return;
    };
    state.selection = Some(crate::input_state::TextSelection { start: anchor, end });
}

fn sensitive_delete_action(
    state: &mut InputWidgetState,
    key: &Key,
    font_system: &mut FontSystem,
) -> Result<bool, InputLimitError> {
    match key {
        Key::Named(NamedKey::Backspace) => state.try_delete_before_cursor(font_system),
        Key::Named(NamedKey::Delete) => state.try_delete_after_cursor(font_system),
        _ => Ok(false),
    }
}

fn zeroize_sensitive_text(is_sensitive: bool, text: &mut String) {
    if is_sensitive {
        text.zeroize();
    }
}

fn map_key(key: &Key, ctrl: bool) -> Option<Action> {
    match key {
        Key::Named(NamedKey::ArrowUp) if ctrl => Some(Action::Motion(Motion::ParagraphStart)),
        Key::Named(NamedKey::ArrowDown) if ctrl => Some(Action::Motion(Motion::ParagraphEnd)),
        Key::Named(NamedKey::Home) if ctrl => Some(Action::Motion(Motion::BufferStart)),
        Key::Named(NamedKey::End) if ctrl => Some(Action::Motion(Motion::BufferEnd)),
        Key::Named(NamedKey::ArrowLeft) => Some(Action::Motion(Motion::Left)),
        Key::Named(NamedKey::ArrowRight) => Some(Action::Motion(Motion::Right)),
        Key::Named(NamedKey::ArrowUp) => Some(Action::Motion(Motion::Up)),
        Key::Named(NamedKey::ArrowDown) => Some(Action::Motion(Motion::Down)),
        Key::Named(NamedKey::Home) => Some(Action::Motion(Motion::Home)),
        Key::Named(NamedKey::End) => Some(Action::Motion(Motion::End)),
        Key::Named(NamedKey::Backspace) => Some(Action::Backspace),
        Key::Named(NamedKey::Delete) => Some(Action::Delete),
        Key::Named(NamedKey::Enter) => Some(Action::Enter),
        _ => None,
    }
}

fn is_activation_key(key: &Key) -> bool {
    matches!(key, Key::Named(NamedKey::Enter)) || matches!(key, Key::Character(ch) if ch == " ")
}

fn inline_arrow_forward(key: &Key, direction: LayoutDirection) -> Option<bool> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(direction == LayoutDirection::Rtl),
        Key::Named(NamedKey::ArrowRight) => Some(direction == LayoutDirection::Ltr),
        _ => None,
    }
}

fn collect_toast_runtime_state(widget_states: &HashMap<u64, WidgetState>) -> (Vec<u64>, bool) {
    let mut expired_toasts = Vec::new();
    let mut has_active_timed_toasts = false;

    for (id, ws) in widget_states {
        let Some(toast) = ws.as_toast() else {
            continue;
        };
        if !toast.visible {
            continue;
        }
        if toast.is_expired() {
            expired_toasts.push(*id);
        } else if toast.duration_ms > 0 {
            has_active_timed_toasts = true;
        }
    }

    (expired_toasts, has_active_timed_toasts)
}

fn collect_open_popover_dismissals<Msg: Clone>(
    widget_states: &HashMap<u64, WidgetState>,
    dismiss_callbacks: &HashMap<u64, Msg>,
) -> Vec<Msg> {
    let mut dismissals = widget_states
        .iter()
        .filter(|(_, state)| state.as_popover().is_some_and(|popover| popover.is_open))
        .filter_map(|(id, _)| {
            dismiss_callbacks
                .get(id)
                .cloned()
                .map(|message| (*id, message))
        })
        .collect::<Vec<_>>();
    dismissals.sort_by_key(|(id, _)| *id);
    dismissals.into_iter().map(|(_, message)| message).collect()
}

fn input_copy_is_blocked<Msg: Clone>(
    runtime: Option<&InputRuntime<Msg>>,
    state: Option<&InputWidgetState>,
) -> bool {
    runtime.is_some_and(|input| input.is_password)
        || state.is_some_and(InputWidgetState::is_sensitive)
}

pub fn snap_to_step(value: f32, min: f32, max: f32, step: f32) -> f32 {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || min > max {
        return if min.is_finite() { min } else { 0.0 };
    }
    if !step.is_finite() || step <= 0.0 {
        return value.clamp(min, max);
    }
    let snapped = (((value - min) / step).round() * step + min).clamp(min, max);
    let decimals = (-step.log10().floor()).max(0.0) as i32;
    let factor = 10_f32.powi(decimals);
    (snapped * factor).round() / factor
}

fn slider_value_at(
    cursor_x: f32,
    track: (f32, f32),
    min: f32,
    max: f32,
    step: f32,
    direction: LayoutDirection,
) -> Option<f32> {
    let (track_left, track_width) = track;
    if track_width <= 0.0 {
        return None;
    }
    let offset = direction.inline_x(track_width, cursor_x - track_left, 0.0);
    let norm = (offset / track_width).clamp(0.0, 1.0);
    Some(snap_to_step(min + norm * (max - min), min, max, step))
}

fn wheel_deltas(delta: MouseScrollDelta, scale: f32) -> (f32, f32) {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => (-x * 40.0, -y * 40.0),
        MouseScrollDelta::PixelDelta(point) => (-point.x as f32 / scale, -point.y as f32 / scale),
        _ => (0.0, 0.0),
    }
}

fn wheel_select_index(current: usize, option_count: usize, delta_y: f32) -> Option<usize> {
    if option_count == 0 || delta_y.abs() <= f32::EPSILON {
        return None;
    }
    let next = if delta_y > 0.0 {
        (current + 1).min(option_count - 1)
    } else {
        current.saturating_sub(1)
    };
    (next != current).then_some(next)
}

fn carousel_key_index(
    key: &Key,
    current: usize,
    item_count: usize,
    direction: LayoutDirection,
) -> Option<usize> {
    if item_count == 0 {
        return None;
    }
    if is_activation_key(key) {
        return Some(current.min(item_count - 1));
    }
    carousel_navigation_index(key, current, item_count, direction).filter(|next| *next != current)
}

fn carousel_navigation_index(
    key: &Key,
    current: usize,
    item_count: usize,
    direction: LayoutDirection,
) -> Option<usize> {
    let backward = current.saturating_sub(1);
    let forward = current.saturating_add(1).min(item_count - 1);
    match (key, direction) {
        (Key::Named(NamedKey::ArrowLeft), LayoutDirection::Ltr) => Some(backward),
        (Key::Named(NamedKey::ArrowRight), LayoutDirection::Ltr) => Some(forward),
        (Key::Named(NamedKey::ArrowLeft), LayoutDirection::Rtl) => Some(forward),
        (Key::Named(NamedKey::ArrowRight), LayoutDirection::Rtl) => Some(backward),
        (Key::Named(NamedKey::Home), _) => Some(0),
        (Key::Named(NamedKey::End), _) => Some(item_count - 1),
        _ => None,
    }
}

fn carousel_wheel_delta(delta_x: f32, delta_y: f32, direction: LayoutDirection) -> f32 {
    if delta_x.abs() <= delta_y.abs() {
        return delta_y;
    }
    match direction {
        LayoutDirection::Ltr => delta_x,
        LayoutDirection::Rtl => -delta_x,
    }
}

// Outer None means the key belongs elsewhere; inner None means a navigation
// key reached the end of the enabled tabs.
fn tab_navigation<Msg>(
    tabs: &super::TabRuntime<Msg>,
    key: &Key,
    current: usize,
    direction: LayoutDirection,
) -> Option<Option<usize>> {
    let enabled = |index: &usize| !tabs.disabled[*index];
    let mut all = 0..tabs.tab_count;
    let forward = match key {
        Key::Named(NamedKey::Home) => return Some(all.find(enabled)),
        Key::Named(NamedKey::End) => return Some(all.rev().find(enabled)),
        _ if is_activation_key(key) => return Some(Some(current).filter(enabled)),
        Key::Named(NamedKey::ArrowUp) => false,
        Key::Named(NamedKey::ArrowDown) => true,
        _ if tabs.orientation == crate::TabOrientation::Horizontal => {
            inline_arrow_forward(key, direction)?
        }
        _ => return None,
    };
    Some(if forward {
        (current + 1..tabs.tab_count).find(enabled)
    } else {
        (0..current).rev().find(enabled)
    })
}

fn virtual_multi_pointer_index<Msg>(id: u64, hit: Option<HitResult<Msg>>) -> Option<usize> {
    match hit {
        Some(HitResult::VListSelect { id: hit_id, index })
        | Some(HitResult::VGridSelect { id: hit_id, index })
            if hit_id == id =>
        {
            Some(index)
        }
        _ => None,
    }
}

fn apply_scrollbar_drag_offset(widget_state: &mut WidgetState, offset: f32, axis: ScrollbarAxis) {
    if let Some(table_state) = widget_state.as_table_mut() {
        match axis {
            ScrollbarAxis::Horizontal => table_state.set_scroll_x(offset),
            ScrollbarAxis::Vertical => table_state.set_scroll_y(offset),
        }
        return;
    }
    if axis == ScrollbarAxis::Horizontal {
        return;
    }
    if let Some(scroll_state) = widget_state.as_scroll_mut() {
        scroll_state.offset_y = offset;
        return;
    }
    if let Some(tree_state) = widget_state.as_file_tree_mut() {
        tree_state.scroll.set_offset(offset);
        return;
    }
    if let Some(list_state) = widget_state.as_vlist_mut() {
        list_state.scroll_y = offset;
        return;
    }
    if let Some(grid_state) = widget_state.as_vgrid_mut() {
        grid_state.scroll_y = offset;
    }
}

fn clock_tick_delay(nanoseconds: u32) -> Duration {
    Duration::from_secs(1).saturating_sub(Duration::from_nanos(u64::from(nanoseconds)))
}

fn animation_frame_deadline(
    now: Instant,
    animation_changed: bool,
    timed_toasts: bool,
    smooth_scroll_pending: bool,
) -> Option<Instant> {
    (animation_changed || timed_toasts || smooth_scroll_pending)
        .then_some(now + ANIMATION_FRAME_INTERVAL)
}

fn next_clock_tick_at() -> Instant {
    let nanoseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    Instant::now() + clock_tick_delay(nanoseconds)
}

#[derive(Debug, Clone)]
pub(super) struct ScrollDrag {
    pub(super) id: u64,
    axis: ScrollbarAxis,
    reversed: bool,
    start_pointer: f32,
    start_offset: f32,
    viewport_extent: f32,
    content_extent: f32,
    painted_thumb_extent: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowEventDestination {
    ActiveWindow,
    Discard,
}

fn classify_window_event<Identifier: Eq>(
    active_window_id: Option<&Identifier>,
    received_window_id: &Identifier,
) -> WindowEventDestination {
    match active_window_id {
        Some(active_window_id) if active_window_id == received_window_id => {
            WindowEventDestination::ActiveWindow
        }
        Some(_) | None => WindowEventDestination::Discard,
    }
}

fn logical_cursor_position(physical: PhysicalPosition<f64>, scale_factor: f32) -> Point {
    let scale_factor = f64::from(scale_factor);
    Point::new(
        (physical.x / scale_factor) as f32,
        (physical.y / scale_factor) as f32,
    )
}

fn is_double_click(
    now: Instant,
    last_click_time: Instant,
    cursor: Point,
    last_click_pos: Point,
    last_click_was_double: bool,
) -> bool {
    !last_click_was_double
        && now.duration_since(last_click_time) < Duration::from_millis(300)
        && within_click_distance(cursor, last_click_pos)
}

fn within_click_distance(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 5.0 && (a.y - b.y).abs() < 5.0
}

pub struct RutterRunner<A: AppLogic> {
    last_file_tree_press: Option<(u64, crate::FileTreeKey)>,
    engine: RutterEngine<A>,
    active_window_id: Option<WindowId>,
    native_menu: Option<native_menu::NativeMenuSurface>,
    native_menus_unavailable: bool,
    cursor_pos: Point,
    cursor_physical: PhysicalPosition<f64>,
    virtual_multi_pointer_capture: Option<u64>,
    virtual_multi_click: Option<virtual_selection::VirtualMultiClick>,
    custom_pointer_capture: Option<custom::CustomPointerCapture>,
    pointer_region_capture: Option<pointer_region::PointerRegionCapture<A::Message>>,
    pointer_region_hovered: std::collections::HashSet<u64>,
    pending_selected_text_drag: Option<pointer_region::PendingSelectedTextDrag<A::Message>>,
    counter_hold_repeat: Option<counter::CounterHoldRepeat>,
    mouse_down: bool,
    last_click_time: std::time::Instant,
    last_click_pos: Point,
    last_click_was_double: bool,
    focused_input_rect: Option<SkiaRect>,
    clock_redraw_at: Option<Instant>,
    fatal_error: Option<RutterRunError>,
    completion_error: Option<Rc<RefCell<Option<RutterRunError>>>>,
}

impl<A: AppLogic + 'static> RutterRunner<A> {
    #[cfg(test)]
    pub(super) fn test_layout_cache_state(&self) -> (bool, u64) {
        (self.engine.layout_dirty, self.engine.layout_revision)
    }

    #[cfg(test)]
    pub(super) fn with_active_test_engine(engine: RutterEngine<A>) -> Self {
        let native = engine.window.as_ref().expect("test native window").id();
        let mut runner = Self::with_engine(engine);
        runner.active_window_id = Some(native);
        runner
    }

    pub(crate) fn with_engine(engine: RutterEngine<A>) -> Self {
        Self {
            engine,
            active_window_id: None,
            native_menu: None,
            native_menus_unavailable: false,
            cursor_pos: Point::new(0.0, 0.0),
            cursor_physical: PhysicalPosition::new(0.0, 0.0),
            virtual_multi_pointer_capture: None,
            virtual_multi_click: None,
            custom_pointer_capture: None,
            pointer_region_capture: None,
            pointer_region_hovered: std::collections::HashSet::new(),
            pending_selected_text_drag: None,
            counter_hold_repeat: None,
            mouse_down: false,
            last_click_time: Instant::now(),
            last_click_pos: Point::new(0.0, 0.0),
            last_click_was_double: false,
            last_file_tree_press: None,
            focused_input_rect: None,
            clock_redraw_at: None,
            fatal_error: None,
            completion_error: None,
        }
    }

    fn update_cursor_position(&mut self, position: PhysicalPosition<f64>) {
        self.cursor_physical = position;
        self.cursor_pos = Point::new(position.x as f32, position.y as f32);
        self.engine.last_mouse_pos = logical_cursor_position(position, self.engine.scale_factor);
    }

    /// Runs the application and reports startup failures to standard error.
    ///
    /// Use [`Self::try_run`] when the caller needs to inspect failures.
    pub fn run() {
        if let Err(error) = Self::try_run() {
            eprintln!("Rutter application failed: {error}");
        }
    }

    /// Runs the application and returns controlled event-loop or widget-ID failures.
    ///
    /// # Example
    /// ```no_run
    /// # use rutter::{AppLogic, RutterRunner};
    /// # fn launch<A: AppLogic + 'static>() {
    /// RutterRunner::<A>::try_run().expect("Rutter application failed");
    /// # }
    /// ```
    pub fn try_run() -> Result<(), RutterRunError> {
        let el = EventLoop::new().map_err(RutterRunError::from)?;
        el.set_control_flow(ControlFlow::Wait);
        let mut r = Self::with_engine(RutterEngine::new()?);
        r.engine.set_accessibility_waker(el.create_proxy());
        let completion_error = Rc::new(RefCell::new(None));
        r.completion_error = Some(completion_error.clone());
        let event_result = el.run_app(r);
        if let Some(error) = completion_error.borrow_mut().take() {
            return Err(error);
        }
        event_result.map_err(RutterRunError::from)
    }
}

impl<A: AppLogic> Drop for RutterRunner<A> {
    fn drop(&mut self) {
        // Popup raw handles refer to the parent; destroy them before engine fields.
        self.native_menu = None;
        if let Some(completion_error) = &self.completion_error {
            *completion_error.borrow_mut() = self.fatal_error.take();
        }
    }
}

impl<A: AppLogic + 'static> ApplicationHandler for RutterRunner<A> {
    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.refresh_async_toasts();
        self.process_accessibility_actions();
        if self.fatal_error.is_some() {
            event_loop.exit();
        }
    }

    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        if self.active_window_id.is_some() {
            return;
        }
        match self.resume_surface(el, None, None) {
            Ok(_) => {}
            Err(error) => self.terminate_for_error(el, error.into()),
        }
    }

    fn destroy_surfaces(&mut self, _: &dyn ActiveEventLoop) {
        self.release_surface();
    }

    fn new_events(&mut self, el: &dyn ActiveEventLoop, _: StartCause) {
        if self.fatal_error.is_some() {
            el.exit();
            return;
        }
        match self.process_scheduled_work() {
            Some(deadline) => el.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => el.set_control_flow(ControlFlow::Wait),
        }
    }

    fn about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        if self.fatal_error.is_some() {
            return;
        }
        if let Err(error) = self.sync_native_menu(el) {
            self.terminate_for_error(el, error);
            return;
        }
        // Input handlers run after `new_events`, so this schedules a newly started scroll.
        let deadline = self
            .next_redraw_deadline(Instant::now())
            .into_iter()
            .chain(self.pending_native_menu_deadline())
            .min();
        if let Some(deadline) = deadline {
            el.set_control_flow(ControlFlow::WaitUntil(deadline));
        }
    }

    fn window_event(&mut self, el: &dyn ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        if self.fatal_error.is_some() {
            el.exit();
            return;
        }
        if self
            .native_menu
            .as_ref()
            .is_some_and(|popup| popup.id() == window_id)
        {
            self.native_menu_event(el, event);
            return;
        }
        if classify_window_event(self.active_window_id.as_ref(), &window_id)
            == WindowEventDestination::Discard
        {
            // Failed backend probes can leave queued events for a provisional window.
            return;
        }
        self.engine.process_accessibility_event(&event);
        self.process_accessibility_actions();
        if self.fatal_error.is_some() {
            el.exit();
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.cancel_drawer_capture();
                self.native_menu = None;
                self.engine.cancel_slider_drag();
                self.cancel_pointer_region_capture(crate::DragCancelReason::SurfaceClosed);
                el.exit();
            }
            WindowEvent::SurfaceResized(size) => {
                self.virtual_multi_click = None;
                self.cancel_drawer_capture();
                if size.width == 0 || size.height == 0 {
                    return;
                }
                if let Err(error) = self.engine.handle_resize(size) {
                    self.terminate_for_error(el, error.into());
                }
                self.redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.virtual_multi_click = None;
                self.cancel_drawer_capture();
                self.engine.update_scale(scale_factor);
                self.redraw();
            }
            WindowEvent::ModifiersChanged(m) => {
                if !m.state().is_empty() {
                    self.virtual_multi_click = None;
                }
                self.engine.modifiers = m;
            }
            WindowEvent::Ime(Ime::Commit(text)) if self.engine.drawer_capture.is_none() => {
                if let Err(error) = self.refresh_layout_before_keyboard_input() {
                    self.terminate_for_error(el, error);
                    return;
                }
                self.insert_text_commit(&text);
            }
            WindowEvent::PointerMoved {
                position,
                source: PointerSource::Mouse,
                ..
            } => {
                self.update_cursor_position(position);
                self.cancel_virtual_multi_click_on_motion();
                if self.engine.drawer_capture.is_some() {
                    self.move_drawer_capture(PointerKind::Mouse, position);
                    return;
                }
                let was_scroll_dragging = self.engine.scroll_drag.is_some();
                if let Err(error) = self.refresh_pointer_region_hover(false) {
                    self.terminate_for_error(el, error.into());
                    return;
                }

                if was_scroll_dragging {
                    if self.engine.layout_dirty
                        && let Err(error) = self.refresh_layout_before_keyboard_input()
                    {
                        self.terminate_for_error(el, error);
                        return;
                    }
                    if self.engine.scroll_drag.is_none() {
                        self.mouse_down = false;
                        return;
                    }
                }
                if let Some(drag) = &self.engine.scroll_drag {
                    let id = drag.id;
                    if self
                        .engine
                        .widget_states
                        .get(&id)
                        .and_then(WidgetState::as_file_tree)
                        .is_some()
                        && !self.engine.runtime_caches.file_trees.contains_key(&id)
                    {
                        self.engine.scroll_drag = None;
                        return;
                    }
                    let pointer = match drag.axis {
                        ScrollbarAxis::Horizontal => self.cursor_pos.x,
                        ScrollbarAxis::Vertical => self.cursor_pos.y,
                    };
                    let pointer_delta = pointer / self.engine.scale_factor - drag.start_pointer;
                    let signed_delta = if drag.reversed {
                        -pointer_delta
                    } else {
                        pointer_delta
                    };
                    let scrollable = (drag.content_extent - drag.viewport_extent).max(1.0);
                    let thumb = drag.painted_thumb_extent.unwrap_or_else(|| {
                        (drag.viewport_extent / drag.content_extent * drag.viewport_extent)
                            .max(20.0)
                    });
                    let track = drag.viewport_extent - thumb;
                    let ratio = scrollable / track.max(1.0);
                    let new_offset = if drag.painted_thumb_extent.is_some() && track <= f32::EPSILON
                    {
                        // A thumb filling a short viewport has no draggable travel.
                        drag.start_offset
                    } else {
                        (drag.start_offset + signed_delta * ratio).clamp(0.0, scrollable)
                    };
                    if let Some(ws) = self.engine.widget_states.get_mut(&id) {
                        apply_scrollbar_drag_offset(ws, new_offset, drag.axis);
                    }
                    self.redraw();
                    return;
                }

                if let Some(sid) = self.engine.drag_slider_id {
                    if let Err(error) = self.update_slider_drag(sid, self.engine.last_mouse_pos.x) {
                        self.terminate_for_error(el, error);
                    }
                    return;
                }

                if self.mouse_down {
                    match self.advance_pending_selected_text_drag() {
                        Ok(true) => {
                            self.redraw();
                            return;
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.terminate_for_error(el, error.into());
                            return;
                        }
                    }
                    if self.pointer_region_capture.is_some() {
                        match self.dispatch_captured_pointer_region_move() {
                            Ok(true) => {
                                self.redraw();
                                return;
                            }
                            Ok(false) => {}
                            Err(error) => {
                                self.terminate_for_error(el, error.into());
                                return;
                            }
                        }
                    }
                    match self.extend_virtual_multi_pointer_capture() {
                        Ok(true) => {
                            self.redraw();
                            return;
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.terminate_for_error(el, error);
                            return;
                        }
                    }
                    if self.dispatch_captured_custom_move() {
                        return;
                    }
                    if self.engine.focused_input_id().is_some()
                        && let Err(error) = self.refresh_layout_before_keyboard_input()
                    {
                        self.terminate_for_error(el, error);
                        return;
                    }
                    if let Some(fid) = self.engine.focused_input_id()
                        && let Some(rect) = self.focused_input_rect
                    {
                        let local_x = self.cursor_pos.x / self.engine.scale_factor - rect.left;
                        let local_y = self.cursor_pos.y / self.engine.scale_factor - rect.top;
                        let theme = A::theme_for(&self.engine.app_state);
                        let pad_x = theme.spacing * 2.0;
                        let pad_y = theme.spacing;
                        let leading_text_inset = self
                            .engine
                            .runtime_caches
                            .inputs
                            .get(&fid)
                            .map(|input| input.leading_text_inset)
                            .unwrap_or(0.0);
                        if let Some(ist) = self.engine.input_states.get_mut(&fid) {
                            let click_x = mapped_input_pointer_x(
                                local_x,
                                pad_x,
                                leading_text_inset,
                                ist.scroll_x,
                            );
                            let click_y = ((local_y - pad_y) + ist.scroll_y).max(0.0);
                            let mut fs = self.engine.font_system.borrow_mut();
                            ist.editor.action(
                                &mut fs,
                                Action::Drag {
                                    x: click_x as i32,
                                    y: click_y as i32,
                                },
                            );
                            ist.normalize_cursor();
                            ist.sync_selection();
                            self.redraw();
                        }
                    }
                }
                if let Err(error) = self.refresh_dropdown_hover() {
                    self.terminate_for_error(el, error);
                    return;
                }
                self.redraw();
            }
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: ButtonSource::Mouse(button),
                position,
                ..
            } if matches!(
                button,
                winit::event::MouseButton::Left | winit::event::MouseButton::Right
            ) =>
            {
                self.update_cursor_position(position);
                let previous_virtual_click = self.virtual_multi_click.take();
                if self.engine.drawer_capture.is_some() {
                    return;
                }
                let previous_file_tree_press = self.last_file_tree_press.take();
                // A pointer press can retain focus (e.g. on blank scroll content).
                // Dismiss the focus-triggered hint without changing that focus.
                if std::mem::replace(&mut self.engine.shortcut_focus_hint, false) {
                    self.redraw();
                }
                self.mouse_down = button == winit::event::MouseButton::Left;
                if button == winit::event::MouseButton::Left {
                    self.counter_hold_repeat = None;
                }
                let now = std::time::Instant::now();
                let is_double = is_double_click(
                    now,
                    self.last_click_time,
                    self.cursor_pos,
                    self.last_click_pos,
                    self.last_click_was_double,
                );
                self.last_click_time = now;
                self.last_click_pos = self.cursor_pos;
                self.last_click_was_double = is_double;

                let size = self.engine.window.as_ref().unwrap().surface_size();
                if let Err(error) = self.engine.try_ensure_widget_states() {
                    self.terminate_for_error(el, error.into());
                    return;
                }
                if let Err(error) = self.engine.try_ensure_layout(size) {
                    self.terminate_for_error(el, error.into());
                    return;
                }

                let cursor = Point::new(
                    self.cursor_pos.x / self.engine.scale_factor,
                    self.cursor_pos.y / self.engine.scale_factor,
                );
                self.engine.last_mouse_pos = cursor;
                if self.handle_toast_pointer(cursor, button) {
                    self.mouse_down = false;
                    return;
                }
                let viewport_size = (
                    size.width as f32 / self.engine.scale_factor,
                    size.height as f32 / self.engine.scale_factor,
                );
                let theme = A::theme_for(&self.engine.app_state);
                let context_menu_was_open = self.engine.any_context_menu_open();
                let popover_was_open = self.engine.any_popover_open();
                let (
                    context_menu_overlay_hit,
                    dropdown_menu_overlay_hit,
                    select_overlay_hit,
                    search_overlay_hit,
                    popover_overlay_hit,
                    context_menu_target,
                    scroll_drag_hit,
                    active_scroll_id,
                    secondary_pointer_blockers,
                    mut hit,
                ) = {
                    let wt = A::view(&mut self.engine.app_state);
                    if let Err(error) = validate_runtime_reconstruction(
                        self.engine.widget_id_snapshot.as_ref(),
                        &wt,
                    ) {
                        drop(wt);
                        self.terminate_for_error(el, error.into());
                        return;
                    }
                    let context_menu_overlay_hit = if button == MouseButton::Left {
                        let font = crate::render::text::get_cached_font(
                            &mut self.engine.font_cache,
                            "sans-serif",
                            theme.font_body,
                        );
                        hit_test_context_menu_overlay_with_direction(
                            &wt,
                            cursor,
                            viewport_size,
                            &self.engine.widget_states,
                            &font,
                            A::locale().direction(),
                        )
                    } else {
                        None
                    };
                    let dropdown_menu_overlay_hit =
                        if matches!(button, MouseButton::Left | MouseButton::Right) {
                            let overlays = collect_open_dropdown_overlays(
                                &wt,
                                &self.engine.taffy,
                                self.engine.last_root_node,
                                &self.engine.widget_states,
                                viewport_size,
                                &crate::render::RichTextResources::new(Some(
                                    self.engine.image_cache.rich_text_renderer(),
                                )),
                            );
                            hit_test_dropdown_menu_overlay(&overlays, cursor, viewport_size)
                        } else {
                            None
                        };
                    let popover_overlay_hit = if button == MouseButton::Left {
                        crate::render::hit_test::hit_test_popover_overlay_with_resources(
                            &wt,
                            &self.engine.taffy,
                            self.engine.last_root_node,
                            cursor,
                            viewport_size,
                            &self.engine.widget_states,
                            &crate::render::RichTextResources::new(Some(
                                self.engine.image_cache.rich_text_renderer(),
                            )),
                        )
                        .or_else(|| {
                            self.engine
                                .runtime_caches
                                .viewport_geometry
                                .hidden_popovers
                                .iter()
                                .min()
                                .map(|&id| PopoverOverlayHit::Dismiss {
                                    id,
                                    on_dismiss: self
                                        .engine
                                        .runtime_caches
                                        .popover_dismiss
                                        .get(&id)
                                        .cloned(),
                                })
                        })
                    } else {
                        None
                    };
                    let select_overlay_hit = if button == MouseButton::Left {
                        hit_test_select_overlay(
                            &wt,
                            &self.engine.taffy,
                            self.engine.last_root_node,
                            &self.engine.widget_states,
                            cursor,
                            viewport_size,
                        )
                    } else {
                        None
                    };
                    let search_overlay_hit = if button == MouseButton::Left {
                        hit_test_search_overlay(SearchOverlayHitInput {
                            renderer: Some(self.engine.image_cache.rich_text_renderer()),
                            widget: &wt,
                            taffy: &self.engine.taffy,
                            root: self.engine.last_root_node,
                            widget_states: &self.engine.widget_states,
                            input_states: &self.engine.input_states,
                            focused_id: self.engine.focused_widget_id,
                            mouse: cursor,
                            viewport: viewport_size,
                        })
                    } else {
                        None
                    };
                    let secondary_pointer_blockers = if button == MouseButton::Right {
                        let select_popup_open = !collect_open_select_overlays(
                            &wt,
                            &self.engine.taffy,
                            self.engine.last_root_node,
                            &self.engine.widget_states,
                            viewport_size,
                        )
                        .is_empty();
                        let search_popup_open = !crate::render::select_overlay::collector::collect_open_search_overlays_with_resources(
                            &wt,
                            &self.engine.taffy,
                            self.engine.last_root_node,
                            &self.engine.widget_states,
                            &self.engine.input_states,
                            self.engine.focused_widget_id,
                            viewport_size,
                            &crate::render::RichTextResources::new(Some(self.engine.image_cache.rich_text_renderer())),
                        )
                        .is_empty();
                        // A suggestions popup is as much an interactive
                        // overlay as a Select popup: right-clicks over it
                        // must not leak into a context menu.
                        SecondaryPointerBlockers::new(
                            select_popup_open || search_popup_open,
                            context_menu_was_open,
                            popover_was_open,
                            has_visible_blocking_overlay(&wt),
                        )
                    } else {
                        SecondaryPointerBlockers::default()
                    };
                    let context_menu_target = if button == MouseButton::Right {
                        find_context_menu_target_with_metadata(
                            &wt,
                            &self.engine.taffy,
                            self.engine.last_root_node,
                            cursor,
                            Point::new(0.0, 0.0),
                            &self.engine.widget_states,
                        )
                    } else {
                        None
                    };
                    let scroll_drag_hit = if button == MouseButton::Left
                        && select_overlay_hit.is_none()
                        && search_overlay_hit.is_none()
                        && popover_overlay_hit.is_none()
                    {
                        find_scrollbar_drag_hit(
                            &wt,
                            &self.engine.taffy,
                            self.engine.last_root_node,
                            cursor,
                            Point::new(0.0, 0.0),
                            &self.engine.widget_states,
                        )
                    } else {
                        None
                    };
                    let active_scroll_id = find_scroll_focus(
                        &wt,
                        &self.engine.taffy,
                        self.engine.last_root_node,
                        cursor,
                        Point::new(0.0, 0.0),
                        &self.engine.widget_states,
                    );
                    let hit = crate::render::hit_test::hit_test_with_resources(
                        &wt,
                        &self.engine.taffy,
                        self.engine.last_root_node,
                        cursor,
                        Point::new(0.0, 0.0),
                        &self.engine.widget_states,
                        &crate::render::RichTextResources::new(Some(
                            self.engine.image_cache.rich_text_renderer(),
                        )),
                    );
                    (
                        context_menu_overlay_hit,
                        dropdown_menu_overlay_hit,
                        select_overlay_hit,
                        search_overlay_hit,
                        popover_overlay_hit,
                        context_menu_target,
                        scroll_drag_hit,
                        active_scroll_id,
                        secondary_pointer_blockers,
                        hit,
                    )
                };

                if let Some(menu_hit) = context_menu_overlay_hit {
                    self.close_all_selects();
                    self.close_all_dropdown_menus();
                    self.handle_context_menu_hit(menu_hit);
                    self.redraw();
                    return;
                }

                if search_overlay_hit.is_none()
                    && select_overlay_hit.is_none()
                    && popover_overlay_hit.is_none()
                    && self.menubar_scroll_click(&hit, dropdown_menu_overlay_hit.as_ref(), button)
                {
                    return;
                }

                if let Some(dropdown_hit) = dropdown_menu_overlay_hit {
                    self.close_all_selects();
                    let route_through_dropdown = button == MouseButton::Right
                        || (!self.menubar_sibling_click(&hit, &dropdown_hit)
                            && !matches!(dropdown_hit, DropdownMenuOverlayHit::Trigger { .. }));
                    if route_through_dropdown {
                        let consumed = self.handle_dropdown_pointer_hit(dropdown_hit, button);
                        if consumed {
                            self.redraw();
                            return;
                        }
                    }
                }

                let drawer_outside = if button == MouseButton::Left
                    && search_overlay_hit.is_none()
                    && select_overlay_hit.is_none()
                    && popover_overlay_hit.is_none()
                {
                    self.engine.runtime_caches.outside_drawer_at(cursor)
                } else {
                    None
                };
                if let Some(search_hit) = search_overlay_hit {
                    match search_hit {
                        SearchOverlayHit::Suggestion { id, index } => {
                            hit = Some(HitResult::SearchSuggestion { id, index });
                        }
                        SearchOverlayHit::Consume { .. } => {
                            self.redraw();
                            return;
                        }
                    }
                } else if let Some(select_hit) = select_overlay_hit {
                    hit = Some(HitResult::SelectOption {
                        id: select_hit.id,
                        index: select_hit.index,
                    });
                } else if let Some(popover_hit) = popover_overlay_hit {
                    match popover_hit {
                        PopoverOverlayHit::Content(content_hit) => {
                            hit = Some(content_hit);
                        }
                        PopoverOverlayHit::Consume => {
                            self.redraw();
                            return;
                        }
                        PopoverOverlayHit::Dismiss { id, on_dismiss } => {
                            self.close_all_selects();
                            if let Some(msg) = on_dismiss {
                                A::update(
                                    &mut self.engine.app_state,
                                    msg,
                                    &mut self.engine.clipboard,
                                );
                            } else if id == 0 {
                                self.engine.close_all_popovers();
                            } else {
                                self.engine.close_popover(id);
                            }
                            self.engine.layout_dirty = true;
                            self.redraw();
                            return;
                        }
                    }
                }

                if button == MouseButton::Right {
                    if let Err(error) = self.route_secondary_pointer_press(
                        secondary_pointer_blockers,
                        context_menu_target,
                    ) {
                        self.terminate_for_error(el, error);
                    }
                    return;
                } else if self.engine.any_context_menu_open() {
                    self.engine.close_all_context_menus();
                    self.redraw();
                    return;
                }

                if button == MouseButton::Left
                    && let Some(hit) = scroll_drag_hit
                {
                    self.close_all_selects();
                    self.begin_scroll_drag(hit);
                    if let Some(id) = drawer_outside {
                        self.send_drawer_event(
                            id,
                            crate::DrawerEvent::Dismiss(crate::DrawerDismissReason::OutsidePress),
                        );
                    }
                    return;
                }

                self.engine.active_scroll_id = active_scroll_id;

                let select_was_open = match &hit {
                    Some(HitResult::SelectToggle(id)) => self
                        .engine
                        .widget_states
                        .get(id)
                        .and_then(WidgetState::as_select)
                        .is_some_and(|state| state.is_open),
                    _ => false,
                };
                if let Some(hit) = hit {
                    self.close_all_selects();
                    match hit {
                        HitResult::Message { focus_id, msg } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(focus_id);
                                A::update(
                                    &mut self.engine.app_state,
                                    msg,
                                    &mut self.engine.clipboard,
                                );
                                self.engine.layout_dirty = true;
                            }
                        }
                        HitResult::InputFocus {
                            id,
                            local_x,
                            local_y,
                            width,
                            height,
                        } => {
                            if !self.engine.runtime_caches.drawer_allows_focus(Some(id)) {
                                if let Some(drawer) = drawer_outside {
                                    self.send_drawer_event(
                                        drawer,
                                        crate::DrawerEvent::Dismiss(
                                            crate::DrawerDismissReason::OutsidePress,
                                        ),
                                    );
                                }
                                return;
                            }
                            let selected_drag = button == MouseButton::Left
                                && !is_double
                                && self.arm_selected_text_drag(
                                    id,
                                    cursor,
                                    Point::new(local_x, local_y),
                                    width,
                                    height,
                                );
                            if !selected_drag {
                                // An armed selection stays highlighted until the pointer moves
                                // far enough to drag or the release collapses it to a caret.
                                let rect_left = cursor.x - local_x;
                                let rect_top = cursor.y - local_y;
                                self.focused_input_rect =
                                    Some(SkiaRect::from_xywh(rect_left, rect_top, width, height));
                                self.focus_input_at(id, local_x, local_y, width, height, is_double);
                            }
                        }
                        HitResult::SliderPress {
                            id,
                            cursor_x,
                            abs_track_x,
                            track_w,
                            min,
                            max,
                            step,
                        } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                self.engine.drag_slider_id = Some(id);
                                self.engine.drag_slider_generation = self
                                    .engine
                                    .runtime_caches
                                    .sliders
                                    .get(&id)
                                    .map(|s| s.generation);
                                if let Some(ws) = self.engine.widget_states.get_mut(&id)
                                    && let Some(s) = ws.as_slider_mut()
                                {
                                    s.dragging = true;
                                    s.track_abs_x = abs_track_x;
                                    s.track_width = track_w;
                                }
                                let cb = self
                                    .engine
                                    .runtime_caches
                                    .sliders
                                    .get(&id)
                                    .map(|s| s.on_change.clone());
                                if let Some(cb) = cb
                                    && let Some(val) = slider_value_at(
                                        cursor_x,
                                        (abs_track_x, track_w),
                                        min,
                                        max,
                                        step,
                                        self.engine.control_direction(id),
                                    )
                                {
                                    let msg = cb.call(val);
                                    A::update(
                                        &mut self.engine.app_state,
                                        msg,
                                        &mut self.engine.clipboard,
                                    );
                                    self.engine.layout_dirty = true;
                                }
                            }
                        }
                        HitResult::CounterAdjust { id, increment } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                self.begin_counter_hold(id, increment);
                            }
                        }
                        HitResult::CounterFocus(id) => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                            }
                        }
                        HitResult::SelectToggle(id) => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                if let Some(ws) = self.engine.widget_states.get_mut(&id)
                                    && let Some(s) = ws.as_select_mut()
                                {
                                    s.is_open = !select_was_open;
                                }
                                self.engine.layout_dirty = true;
                            }
                        }
                        HitResult::DropdownMenuToggle(id) => {
                            if button == winit::event::MouseButton::Left {
                                self.toggle_dropdown_menu(id, false);
                            }
                        }
                        HitResult::MenubarScroll { owner, forward } => {
                            if button == MouseButton::Left {
                                self.scroll_menubar(owner, forward);
                            }
                        }
                        HitResult::SelectOption { id, index } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                if let Some(ws) = self.engine.widget_states.get_mut(&id)
                                    && let Some(s) = ws.as_select_mut()
                                {
                                    s.is_open = false;
                                }
                                let select = self.engine.runtime_caches.selects.get(&id).cloned();
                                if let Some(select) = select {
                                    let msg = select.on_change.call(index);
                                    A::update(
                                        &mut self.engine.app_state,
                                        msg,
                                        &mut self.engine.clipboard,
                                    );
                                }
                                self.engine.layout_dirty = true;
                            }
                        }
                        HitResult::SearchSuggestion { id, index } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                self.activate_search_original_index(id, index);
                            }
                        }
                        HitResult::ScrollFocus(id) => {
                            self.engine.active_scroll_id = Some(id);
                        }
                        HitResult::TabPress {
                            id,
                            focus_id,
                            index,
                        } => {
                            if button == winit::event::MouseButton::Left {
                                self.activate_tab_item(id, index, focus_id);
                            }
                        }
                        HitResult::ModalDismiss(id) => {
                            if button == winit::event::MouseButton::Left {
                                if let Some(ws) = self.engine.widget_states.get_mut(&id)
                                    && let Some(m) = ws.as_modal_mut()
                                {
                                    m.close();
                                }
                                self.engine.layout_dirty = true;
                            }
                        }
                        HitResult::DrawerConsume => {}
                        HitResult::DrawerHandle(id) => {
                            self.begin_drawer_capture(id, PointerKind::Mouse, cursor);
                        }
                        HitResult::VListSelect { id, index } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                let is_multi_selection = self
                                    .engine
                                    .runtime_caches
                                    .virtual_multi_selections
                                    .contains_key(&id);
                                if is_multi_selection {
                                    self.press_virtual_multi_item(
                                        id,
                                        index,
                                        now,
                                        previous_virtual_click,
                                    );
                                } else {
                                    if let Some(ws) = self.engine.widget_states.get_mut(&id)
                                        && let Some(vl) = ws.as_vlist_mut()
                                    {
                                        vl.selected_row = Some(index);
                                    }
                                    let cb = self
                                        .engine
                                        .runtime_caches
                                        .vlists
                                        .get(&id)
                                        .map(|v| v.on_select.clone());
                                    if let Some(cb) = cb {
                                        let msg = cb.call(index);
                                        A::update(
                                            &mut self.engine.app_state,
                                            msg,
                                            &mut self.engine.clipboard,
                                        );
                                    }
                                    self.engine.layout_dirty = true;
                                }
                            }
                        }
                        HitResult::VGridSelect { id, index } => {
                            if button == winit::event::MouseButton::Left {
                                self.focus_widget(Some(id));
                                let is_multi_selection = self
                                    .engine
                                    .runtime_caches
                                    .virtual_multi_selections
                                    .contains_key(&id);
                                if is_multi_selection {
                                    self.press_virtual_multi_item(
                                        id,
                                        index,
                                        now,
                                        previous_virtual_click,
                                    );
                                } else {
                                    if let Some(ws) = self.engine.widget_states.get_mut(&id)
                                        && let Some(grid) = ws.as_vgrid_mut()
                                    {
                                        grid.selected_item = Some(index);
                                    }
                                    let cb = self
                                        .engine
                                        .runtime_caches
                                        .vgrids
                                        .get(&id)
                                        .map(|v| v.on_select.clone());
                                    if let Some(cb) = cb {
                                        let msg = cb.call(index);
                                        A::update(
                                            &mut self.engine.app_state,
                                            msg,
                                            &mut self.engine.clipboard,
                                        );
                                    }
                                    self.engine.layout_dirty = true;
                                }
                            }
                        }
                        HitResult::CarouselSelect { id, index } => {
                            if button == winit::event::MouseButton::Left {
                                self.activate_carousel_item(id, index);
                            }
                        }
                        HitResult::TableOfContentsActivate {
                            id,
                            focus_id,
                            target_y,
                            ..
                        } => {
                            if button == winit::event::MouseButton::Left {
                                self.activate_table_of_contents_entry(id, focus_id, target_y);
                            }
                        }
                        HitResult::TableActivate { id, target } => {
                            if button == winit::event::MouseButton::Left {
                                self.activate_table_target(id, target);
                            }
                        }
                        HitResult::FileTreePress {
                            id,
                            key,
                            disclosure,
                        } => {
                            if button == MouseButton::Left {
                                let double =
                                    is_double && previous_file_tree_press == Some((id, key));
                                if !disclosure && !double {
                                    self.last_file_tree_press = Some((id, key));
                                }
                                self.press_file_tree(id, key, disclosure, double);
                            }
                        }
                        HitResult::FileTreeConsume => {}
                        HitResult::CustomPointer {
                            id,
                            position,
                            bounds,
                            focuses_keyboard,
                        } => {
                            if button == winit::event::MouseButton::Left {
                                if focuses_keyboard {
                                    self.focus_widget(Some(id));
                                }
                                self.dispatch_custom_pointer(
                                    id,
                                    CustomPointerEvent::Press {
                                        position: CustomPoint {
                                            x: position.x,
                                            y: position.y,
                                        },
                                        bounds: CustomSize {
                                            width: bounds.0,
                                            height: bounds.1,
                                        },
                                    },
                                );
                            }
                        }
                        HitResult::PointerRegion(id) => {
                            if button == winit::event::MouseButton::Left
                                && !self.pointer_region_overlay_blocks()
                            {
                                self.dispatch_pointer_region_press(id);
                            }
                        }
                    }
                    self.redraw();
                } else {
                    self.focus_widget(None);
                    self.close_all_selects();
                    self.redraw();
                }
                if let Some(id) = drawer_outside {
                    self.send_drawer_event(
                        id,
                        crate::DrawerEvent::Dismiss(crate::DrawerDismissReason::OutsidePress),
                    );
                }
            }
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button: ButtonSource::Mouse(MouseButton::Left),
                position,
                ..
            } => {
                self.update_cursor_position(position);
                self.mouse_down = false;
                self.counter_hold_repeat = None;
                match self.release_drawer_capture(PointerKind::Mouse, position) {
                    Ok(true) => return,
                    Ok(false) => {}
                    Err(error) => {
                        self.terminate_for_error(el, error);
                        return;
                    }
                }
                if self.engine.drawer_capture.is_some() {
                    return;
                }
                let selected_text_clicked = self.release_pending_selected_text_drag();
                let pointer_region_released = match self.release_pointer_region_capture() {
                    Ok(released) => released,
                    Err(error) => {
                        self.terminate_for_error(el, error.into());
                        return;
                    }
                };
                self.dispatch_captured_custom_release();
                self.end_virtual_multi_pointer_capture();
                let virtual_activated = match self.release_virtual_multi_click() {
                    Ok(activated) => activated,
                    Err(error) => {
                        self.terminate_for_error(el, error);
                        return;
                    }
                };
                if self.engine.scroll_drag.take().is_some()
                    || pointer_region_released
                    || selected_text_clicked
                    || virtual_activated
                {
                    self.redraw();
                }
                if self.engine.drag_slider_id.is_some() {
                    self.engine.cancel_slider_drag();
                    self.redraw();
                }
            }
            WindowEvent::PointerButton {
                state,
                button: ButtonSource::Touch { finger_id, .. },
                position,
                ..
            } => {
                self.virtual_multi_click = None;
                let pointer = PointerKind::Touch(finger_id);
                let result = if state == ElementState::Pressed {
                    self.touch_drawer_press(pointer, position)
                } else {
                    self.release_drawer_capture(pointer, position).map(|_| ())
                };
                if let Err(error) = result {
                    self.terminate_for_error(el, error);
                }
            }
            WindowEvent::PointerMoved {
                position,
                source: PointerSource::Touch { finger_id, .. },
                ..
            } => {
                self.move_drawer_capture(PointerKind::Touch(finger_id), position);
            }
            WindowEvent::PointerLeft {
                kind: PointerKind::Touch(finger),
                ..
            } if self.drawer_has_pointer(PointerKind::Touch(finger)) => {
                self.cancel_drawer_capture();
            }
            WindowEvent::PointerLeft {
                kind: PointerKind::Mouse,
                ..
            } => {
                self.virtual_multi_click = None;
                if self.drawer_has_pointer(PointerKind::Mouse) {
                    self.cancel_drawer_capture();
                } else if self.engine.drawer_capture.is_some() {
                    return;
                }
                if let Err(error) = self.refresh_pointer_region_hover(true) {
                    self.terminate_for_error(el, error.into());
                    return;
                }
                self.mouse_down = false;
                self.pending_selected_text_drag = None;
                self.counter_hold_repeat = None;
                self.end_virtual_multi_pointer_capture();
                self.engine.scroll_drag = None;
                let had_slider_capture = self.engine.drag_slider_id.is_some();
                self.engine.cancel_slider_drag();
                let had_capture = self.pointer_region_capture.is_some() || had_slider_capture;
                self.cancel_pointer_region_capture(crate::DragCancelReason::CursorLeftSurface);
                if had_capture {
                    self.redraw();
                }
                self.custom_pointer_capture = None;
            }
            WindowEvent::Focused(false) => {
                self.virtual_multi_click = None;
                self.cancel_drawer_capture();
                self.mouse_down = false;
                self.pending_selected_text_drag = None;
                self.counter_hold_repeat = None;
                self.end_virtual_multi_pointer_capture();
                self.engine.scroll_drag = None;
                let had_slider_capture = self.engine.drag_slider_id.is_some();
                self.engine.cancel_slider_drag();
                let had_capture = self.pointer_region_capture.is_some() || had_slider_capture;
                self.cancel_pointer_region_capture(crate::DragCancelReason::FocusLost);
                if had_capture {
                    self.redraw();
                }
                self.custom_pointer_capture = None;
            }
            WindowEvent::MouseWheel { delta, .. } if self.engine.drawer_capture.is_none() => {
                self.virtual_multi_click = None;
                let (delta_x, delta_y) = wheel_deltas(delta, self.engine.scale_factor);
                let dropdown_target = match self.refresh_dropdown_scroll_target() {
                    Ok(target) => target,
                    Err(error) => {
                        self.terminate_for_error(el, error);
                        return;
                    }
                };
                let popup_target = match self.refresh_scroll_target_at_cursor((delta_x, delta_y)) {
                    Ok(popup_target) => popup_target,
                    Err(error) => {
                        self.terminate_for_error(el, error);
                        return;
                    }
                };
                if let Some(target) = dropdown_target {
                    let _ = self.scroll_open_dropdown(target, delta_y);
                    self.redraw();
                    return;
                }
                let select_changed = match popup_target {
                    Some(WheelPopupTarget::Search(id)) => self.scroll_open_search(id, delta_y),
                    Some(WheelPopupTarget::Select(id)) => self.scroll_open_select(id, delta_y),
                    None => false,
                };
                if select_changed || self.scroll_active_target(delta_x, delta_y) {
                    self.redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.virtual_multi_click = None;
                if self.engine.drawer_capture.is_some()
                    && event.logical_key != Key::Named(NamedKey::Escape)
                {
                    return;
                }
                if let Err(error) = self.refresh_layout_before_keyboard_input() {
                    self.terminate_for_error(el, error);
                    return;
                }
                if event.logical_key == Key::Named(NamedKey::Escape)
                    && !self.engine.runtime_caches.drawers.is_empty()
                {
                    self.handle_key(&event.logical_key, event.repeat);
                    return;
                }
                if self.handle_application_shortcut(&event) || self.handle_text_commit(&event) {
                    return;
                }
                self.handle_key(&event.logical_key, event.repeat);
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.engine.try_redraw_with_native_menu(
                    self.cursor_pos,
                    self.native_menu
                        .as_ref()
                        .filter(|popup| popup.ready)
                        .map(|popup| popup.kind),
                    self.native_menu_paint_owner(),
                ) {
                    self.terminate_for_error(el, error);
                }
            }
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                ..
            } => {
                self.virtual_multi_click = None;
            }
            _ => {}
        }
    }
}

impl<A: AppLogic + 'static> RutterRunner<A> {
    fn refresh_layout_before_keyboard_input(&mut self) -> Result<(), RutterRunError> {
        let Some(size) = self
            .engine
            .window
            .as_ref()
            .map(|window| window.surface_size())
        else {
            return Ok(());
        };
        self.engine.try_ensure_widget_states()?;
        self.engine.try_ensure_layout(size)?;
        self.focused_input_rect = self
            .engine
            .runtime_caches
            .viewport_geometry
            .focused_input_rect;
        Ok(())
    }

    pub(crate) fn resume_surface(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        attributes: Option<WindowAttributes>,
        required_backend: Option<BackendType>,
    ) -> Result<(WindowId, BackendType), GraphicsError> {
        match attributes {
            Some(attributes) => self.engine.handle_resumed_with_attributes(
                event_loop,
                attributes,
                required_backend,
            )?,
            None => self.engine.handle_resumed(event_loop)?,
        }
        self.register_resumed_window()
    }

    pub(crate) fn native_window(&self) -> Option<&dyn winit::window::Window> {
        self.engine.window.as_deref()
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn native_backend_for_test(&self) -> Option<BackendType> {
        self.engine.backend_type()
    }

    pub(crate) fn resume_surface_with_setup<E>(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        attributes: WindowAttributes,
        required_backend: Option<BackendType>,
        setup: impl FnOnce(&dyn winit::window::Window) -> Result<(), E>,
        graphics_error: impl Fn(GraphicsError) -> E,
    ) -> Result<(WindowId, BackendType), E> {
        self.engine.handle_resumed_with_setup(
            event_loop,
            attributes,
            required_backend,
            setup,
            &graphics_error,
        )?;
        self.register_resumed_window().map_err(graphics_error)
    }

    fn register_resumed_window(&mut self) -> Result<(WindowId, BackendType), GraphicsError> {
        let backend = self
            .engine
            .backend_type()
            .ok_or(GraphicsError::BackendUnavailable {
                operation: "retaining the resumed surface backend",
            })?;
        let window_id = self
            .engine
            .window
            .as_ref()
            .map(|window| window.id())
            .ok_or(GraphicsError::BackendUnavailable {
                operation: "registering a resumed native window",
            })?;
        self.active_window_id = Some(window_id);
        Ok((window_id, backend))
    }

    pub(crate) fn release_surface(&mut self) {
        self.virtual_multi_click = None;
        self.native_menu = None;
        self.native_menus_unavailable = false;
        self.engine.native_menu_layout = None;
        self.active_window_id = None;
        self.cancel_pointer_region_capture(crate::DragCancelReason::SurfaceClosed);
        self.engine.scroll_drag = None;
        self.end_virtual_multi_pointer_capture();
        self.counter_hold_repeat = None;
        self.mouse_down = false;
        self.engine.cancel_slider_drag();
        self.focused_input_rect = None;
        self.clock_redraw_at = None;
        self.engine.release_surface();
    }

    pub(crate) fn app_state_mut(&mut self) -> &mut A::State {
        &mut self.engine.app_state
    }

    pub(crate) fn deliver_message(&mut self, message: A::Message) {
        A::update(
            &mut self.engine.app_state,
            message,
            &mut self.engine.clipboard,
        );
    }

    pub(crate) fn invalidate_and_redraw(&mut self) {
        self.engine.layout_dirty = true;
        self.redraw();
    }

    pub(crate) fn set_surface_visible(&self, visible: bool) {
        if let Some(window) = self.engine.window.as_ref() {
            window.set_visible(visible);
        }
    }

    pub(crate) fn request_surface_redraw(&self) {
        self.redraw();
    }

    pub(crate) fn refresh_async_toasts(&mut self) {
        if self.engine.toast_wake.take() {
            self.invalidate_and_redraw();
        }
    }

    fn handle_toast_pointer(&mut self, cursor: Point, button: MouseButton) -> bool {
        let Some(frame) = self
            .engine
            .runtime_caches
            .toast_frames
            .iter()
            .rev()
            .find(|frame| frame.card.contains(cursor) && self.toast_owner_is_live(frame.id))
            .copied()
        else {
            return false;
        };
        if button == MouseButton::Left
            && let Some(id) = frame.target_at(cursor)
        {
            self.activate_toast_control(id);
        }
        // Even a disabled button or blank card area must not click through.
        true
    }

    fn toast_owner_is_live(&self, owner: u64) -> bool {
        self.engine
            .widget_states
            .get(&owner)
            .and_then(WidgetState::as_toast)
            .is_some_and(|state| state.visible && !state.is_expired())
    }

    fn toast_control_frame(&self, id: u64) -> Option<crate::render::toast::ToastFrame> {
        self.engine
            .runtime_caches
            .toast_frames
            .iter()
            .copied()
            .find(|frame| {
                frame.controls().any(|control| control == id) && self.toast_owner_is_live(frame.id)
            })
    }

    fn activate_toast_control(&mut self, id: u64) -> bool {
        let Some(frame) = self.toast_control_frame(id) else {
            return false;
        };
        let callbacks = &self.engine.runtime_caches;
        let message = if id == frame.control_id(true) {
            callbacks.toast_actions.get(&frame.id)
        } else {
            callbacks.toast_dismiss.get(&frame.id)
        }
        .cloned();
        self.engine.close_toast_from_control(frame.id);
        if let Some(message) = message {
            self.deliver_message(message);
        }
        self.invalidate_and_redraw();
        true
    }

    pub(crate) fn take_fatal_error(&mut self) -> Option<RutterRunError> {
        self.fatal_error.take()
    }

    pub(crate) fn process_scheduled_work(&mut self) -> Option<Instant> {
        self.engine.maybe_snapshot();
        let now = Instant::now();
        let counter_deadline = self.counter_hold_deadline(now);
        let timed_toasts = self.expire_timed_toasts();
        let frame_deadline = animation_frame_deadline(
            now,
            self.tick_surface_animations(),
            timed_toasts,
            self.engine.has_pending_smooth_scroll(),
        );
        if frame_deadline.is_some() {
            self.redraw();
        }
        counter_deadline
            .into_iter()
            .chain(frame_deadline)
            .chain(self.live_clock_deadline())
            .chain(self.focused_input_deadline())
            .min()
    }

    pub(crate) fn next_redraw_deadline(&self, now: Instant) -> Option<Instant> {
        animation_frame_deadline(now, false, false, self.engine.has_pending_smooth_scroll())
            .into_iter()
            .chain(
                self.engine
                    .has_live_clock
                    .then(|| self.clock_redraw_at.unwrap_or_else(next_clock_tick_at)),
            )
            .min()
    }

    fn live_clock_deadline(&mut self) -> Option<Instant> {
        if !self.engine.has_live_clock {
            self.clock_redraw_at = None;
            return None;
        }
        let deadline = self.clock_redraw_at.unwrap_or_else(next_clock_tick_at);
        if Instant::now() < deadline {
            self.clock_redraw_at = Some(deadline);
            return Some(deadline);
        }
        self.redraw();
        let next_deadline = next_clock_tick_at();
        self.clock_redraw_at = Some(next_deadline);
        Some(next_deadline)
    }

    fn expire_timed_toasts(&mut self) -> bool {
        let (expired, has_active) = collect_toast_runtime_state(&self.engine.widget_states);
        for id in expired.iter().copied() {
            self.dismiss_expired_toast(id);
        }
        if !expired.is_empty() {
            self.engine.layout_dirty = true;
            self.redraw();
        }
        has_active
    }

    fn dismiss_expired_toast(&mut self, id: u64) {
        if let Some(toast) = self
            .engine
            .widget_states
            .get_mut(&id)
            .and_then(|state| state.as_toast_mut())
        {
            toast.visible = false;
        }
        if let Some(message) = self.engine.runtime_caches.toast_dismiss.get(&id).cloned() {
            A::update(
                &mut self.engine.app_state,
                message,
                &mut self.engine.clipboard,
            );
        }
    }

    fn tick_surface_animations(&mut self) -> bool {
        let changed = self.engine.tick_animations();
        if changed {
            self.redraw();
        }
        changed
    }

    fn focused_input_deadline(&mut self) -> Option<Instant> {
        self.engine.focused_input_id()?;
        if self.engine.cursor_blink.tick() {
            self.redraw();
        }
        Some(self.engine.cursor_blink.next_tick_at())
    }

    fn terminate_for_error(&mut self, event_loop: &dyn ActiveEventLoop, error: RutterRunError) {
        if self.fatal_error.is_none() {
            self.fatal_error = Some(error);
        }
        event_loop.exit();
    }

    fn handle_text_commit(&mut self, event: &KeyEvent) -> bool {
        if self.engine.any_context_menu_open() {
            return false;
        }
        if self.engine.focused_input_id().is_none() || self.engine.modifiers.state().control_key() {
            return false;
        }

        let Some(text) = event.text.as_ref() else {
            return false;
        };

        if text.is_empty() || text.chars().all(char::is_control) {
            return false;
        }

        self.insert_text_commit(text.as_str());
        true
    }

    fn insert_text_commit(&mut self, text: &str) {
        if self.engine.any_context_menu_open() {
            return;
        }
        let Some(fid) = self.engine.focused_input_id() else {
            return;
        };

        let Some(input) = self.engine.runtime_caches.inputs.get(&fid).cloned() else {
            return;
        };

        let visible_w = input.visible_w;
        let visible_h = input.visible_h;
        let is_password = input.is_password;
        let is_multiline = input.is_multiline;
        let on_change = input.on_change;

        let mut sanitized = match sanitize_input_text(text, is_multiline, input.limits) {
            Ok(value) if !value.is_empty() => value,
            Ok(_) | Err(_) => return,
        };
        let full = self.try_insert_committed_text(
            fid,
            &sanitized,
            visible_w,
            visible_h,
            is_password,
            is_multiline,
        );
        if is_password {
            sanitized.zeroize();
        }
        let Some(full) = full else {
            return;
        };

        self.engine.cursor_blink.reset();
        self.engine.schedule_snapshot();
        self.refresh_search_suggestions_after_edit(fid);
        A::update(
            &mut self.engine.app_state,
            on_change.call(full),
            &mut self.engine.clipboard,
        );
        self.engine.layout_dirty = true;
        self.redraw();
    }

    fn try_insert_committed_text(
        &mut self,
        input_id: u64,
        text: &str,
        visible_width: f32,
        visible_height: f32,
        is_password: bool,
        is_multiline: bool,
    ) -> Option<String> {
        let theme = A::theme_for(&self.engine.app_state);
        let state = self.engine.input_states.get_mut(&input_id)?;
        let mut font_system = self.engine.font_system.borrow_mut();
        state.sync_layout(
            &mut font_system,
            visible_width,
            theme.font_body,
            is_multiline,
        );
        let changed = state.try_insert_text(&mut font_system, text).ok()?;
        if !changed {
            return None;
        }
        state.update_scroll(
            &mut font_system,
            visible_width,
            visible_height,
            theme.font_body,
            is_password,
            is_multiline,
        );
        Some(state.text())
    }

    fn redraw(&self) {
        if let Some(w) = self.engine.window.as_ref() {
            w.request_redraw();
        }
        if let Some(popup) = &self.native_menu {
            popup.backend.window().request_redraw();
        }
    }

    fn focus_widget(&mut self, focus_id: Option<u64>) {
        self.focus_widget_with_reveal(focus_id, true);
    }

    fn focus_widget_with_reveal(&mut self, focus_id: Option<u64>, reveal: bool) {
        if !self.engine.runtime_caches.drawer_allows_focus(focus_id) {
            return;
        }
        self.menubar_focus_changed(focus_id, reveal);
        let retained_menu = focus_id
            .and_then(|id| self.dropdown_focus_target(id))
            .map(|(id, _)| id);
        self.close_dropdowns_except(retained_menu);
        if self.engine.focused_widget_id == focus_id {
            if reveal
                && focus_id.is_some_and(|id| {
                    self.engine.runtime_caches.tab_items.contains_key(&id)
                        || self.engine.runtime_caches.file_trees.contains_key(&id)
                })
            {
                self.engine.pending_focus_reveal = true;
                self.engine.layout_dirty = true;
            }
            return;
        }
        self.engine.cancel_slider_drag();
        if let Some(previous) = self.engine.focused_widget_id
            && self
                .engine
                .runtime_caches
                .searches
                .get(&previous)
                .is_some_and(|runtime| runtime.combo_box)
            && let Some(state) = self
                .engine
                .widget_states
                .get_mut(&previous)
                .and_then(WidgetState::as_search_mut)
        {
            state.dismissed = true;
            state.hovered_option = None;
        }
        if self
            .engine
            .focused_widget_id
            .is_some_and(|id| self.engine.runtime_caches.selects.contains_key(&id))
        {
            self.close_all_selects();
        }

        if let Some(previous_input) = self.engine.focused_input_id()
            && let Some(state) = self.engine.input_states.get_mut(&previous_input)
        {
            state.snapshot();
        }

        self.engine.focused_widget_id = focus_id;
        self.engine.pending_focus_reveal = reveal && focus_id.is_some();
        if reveal
            && let Some(state) = focus_id
                .and_then(|id| self.engine.widget_states.get_mut(&id))
                .and_then(WidgetState::as_file_tree_mut)
            && let Some(index) = state.active_index
        {
            state.reveal(index);
        }
        if let Some(id) = focus_id {
            if self.engine.runtime_caches.inputs.contains_key(&id) {
                self.engine.ensure_input_state(id);
                self.engine.cursor_blink.reset();
            } else {
                self.focused_input_rect = None;
            }
        } else {
            self.focused_input_rect = None;
        }
        self.engine.layout_dirty = true;
    }

    fn activate_tab_item(&mut self, parent_id: u64, index: usize, focus_id: u64) {
        let Some(tab) = self.engine.runtime_caches.tabs.get(&parent_id) else {
            return;
        };
        if tab.disabled.get(index) != Some(&false)
            || !self
                .engine
                .runtime_caches
                .drawer_allows_focus(Some(focus_id))
        {
            return;
        }
        let on_change = tab.on_change.clone();
        let tab_count = tab.tab_count;
        self.focus_widget(Some(focus_id));
        A::update(
            &mut self.engine.app_state,
            on_change.call(index),
            &mut self.engine.clipboard,
        );
        if let Some(ws) = self.engine.widget_states.get_mut(&parent_id) {
            let size_ref = self
                .engine
                .window
                .as_ref()
                .map(|w| w.surface_size().width as f32 / self.engine.scale_factor)
                .unwrap_or(800.0);
            if let Some(state) = ws.as_tab_mut() {
                state.set_active(index, size_ref / tab_count.max(1) as f32);
            }
        }
        self.engine.layout_dirty = true;
    }

    fn activate_carousel_item(&mut self, id: u64, index: usize) {
        let Some(runtime) = self.engine.runtime_caches.carousels.get(&id).cloned() else {
            return;
        };
        self.focus_widget(Some(id));
        self.dispatch_carousel_selection(id, index, &runtime);
    }

    fn extend_virtual_multi_pointer_capture(&mut self) -> Result<bool, RutterRunError> {
        let Some(id) = self.virtual_multi_pointer_capture else {
            return Ok(false);
        };
        let Some(size) = self
            .engine
            .window
            .as_ref()
            .map(|window| window.surface_size())
        else {
            return Ok(false);
        };
        self.engine.try_ensure_widget_states()?;
        self.engine.try_ensure_layout(size)?;
        let index = self.virtual_multi_pointer_index_at_cursor(id)?;
        Ok(index.is_some_and(|index| self.extend_virtual_multi_pointer_selection(id, index)))
    }

    fn virtual_multi_pointer_index_at_cursor(
        &mut self,
        id: u64,
    ) -> Result<Option<usize>, RutterRunError> {
        if self.engine.any_context_menu_open() || self.any_dropdown_menu_open() {
            return Ok(None);
        }
        let widget = A::view(&mut self.engine.app_state);
        validate_runtime_reconstruction(self.engine.widget_id_snapshot.as_ref(), &widget)?;
        let size = self.engine.window.as_ref().unwrap().surface_size();
        let viewport = (
            size.width as f32 / self.engine.scale_factor,
            size.height as f32 / self.engine.scale_factor,
        );
        if collect_open_select_overlays(
            &widget,
            &self.engine.taffy,
            self.engine.last_root_node,
            &self.engine.widget_states,
            viewport,
        )
        .into_iter()
        .any(|overlay| {
            crate::render::select_overlay::select_popup_surface_contains(
                overlay,
                self.engine.last_mouse_pos,
                viewport,
            )
        }) || hit_test_search_overlay(SearchOverlayHitInput {
            renderer: Some(self.engine.image_cache.rich_text_renderer()),
            widget: &widget,
            taffy: &self.engine.taffy,
            root: self.engine.last_root_node,
            widget_states: &self.engine.widget_states,
            input_states: &self.engine.input_states,
            focused_id: self.engine.focused_widget_id,
            mouse: self.engine.last_mouse_pos,
            viewport,
        })
        .is_some()
        {
            return Ok(None);
        }
        let hit = crate::render::hit_test::hit_test_virtual_selection(
            &widget,
            &self.engine.taffy,
            self.engine.last_root_node,
            self.engine.last_mouse_pos,
            &self.engine.widget_states,
            id,
            &crate::render::RichTextResources::new(Some(
                self.engine.image_cache.rich_text_renderer(),
            )),
        );
        Ok(virtual_multi_pointer_index(id, hit))
    }

    fn end_virtual_multi_pointer_capture(&mut self) {
        let Some(id) = self.virtual_multi_pointer_capture.take() else {
            return;
        };
        self.end_virtual_multi_pointer_selection(id);
    }

    fn refresh_scroll_target_at_cursor(
        &mut self,
        wheel: (f32, f32),
    ) -> Result<Option<WheelPopupTarget>, RutterRunError> {
        let size = self.engine.window.as_ref().unwrap().surface_size();
        self.engine.try_ensure_widget_states()?;
        self.engine.try_ensure_layout(size)?;
        let widget = A::view(&mut self.engine.app_state);
        validate_runtime_reconstruction(self.engine.widget_id_snapshot.as_ref(), &widget)?;
        let viewport = (
            size.width as f32 / self.engine.scale_factor,
            size.height as f32 / self.engine.scale_factor,
        );
        // Suggestions are drawn above Select popups, so they win the target.
        let search_popup = hit_test_search_overlay(SearchOverlayHitInput {
            renderer: Some(self.engine.image_cache.rich_text_renderer()),
            widget: &widget,
            taffy: &self.engine.taffy,
            root: self.engine.last_root_node,
            widget_states: &self.engine.widget_states,
            input_states: &self.engine.input_states,
            focused_id: self.engine.focused_widget_id,
            mouse: self.engine.last_mouse_pos,
            viewport,
        })
        .map(|hit| match hit {
            SearchOverlayHit::Suggestion { id, .. } => WheelPopupTarget::Search(id),
            SearchOverlayHit::Consume { id } => WheelPopupTarget::Search(id),
        });
        if search_popup.is_some() {
            self.engine.active_scroll_id = None;
            return Ok(search_popup);
        }
        let select_popup = hit_test_select_overlay(
            &widget,
            &self.engine.taffy,
            self.engine.last_root_node,
            &self.engine.widget_states,
            self.engine.last_mouse_pos,
            viewport,
        )
        .map(|hit| WheelPopupTarget::Select(hit.id));
        if select_popup.is_some() {
            self.engine.active_scroll_id = None;
            return Ok(select_popup);
        }
        self.engine.active_scroll_id = find_scroll_focus_with_motion(
            &widget,
            &self.engine.taffy,
            self.engine.last_root_node,
            self.engine.last_mouse_pos,
            Point::new(0.0, 0.0),
            &self.engine.widget_states,
            Some(wheel),
        );
        Ok(None)
    }

    fn scroll_open_select(&mut self, id: u64, delta_y: f32) -> bool {
        let Some(select) = self.engine.runtime_caches.selects.get(&id).cloned() else {
            return false;
        };
        let Some(next) = wheel_select_index(select.selected_index, select.option_count, delta_y)
        else {
            return false;
        };
        if let Some(state) = self
            .engine
            .widget_states
            .get_mut(&id)
            .and_then(WidgetState::as_select_mut)
        {
            state.hovered_option = Some(next);
        }
        A::update(
            &mut self.engine.app_state,
            select.on_change.call(next),
            &mut self.engine.clipboard,
        );
        self.engine.layout_dirty = true;
        true
    }

    fn scroll_active_target(&mut self, delta_x: f32, delta_y: f32) -> bool {
        let Some(id) = self.engine.active_scroll_id else {
            return false;
        };
        if let Some(tab) = self.engine.runtime_caches.tabs.get(&id) {
            let delta = crate::widgets::tab_bar::wheel_delta(
                tab.orientation,
                self.engine.control_direction(id),
                (delta_x, delta_y),
            );
            return delta.is_finite()
                && self
                    .engine
                    .widget_states
                    .get_mut(&crate::widgets::tab_bar::viewport_id(id))
                    .and_then(WidgetState::as_scroll_mut)
                    .is_some_and(|state| {
                        let previous = state.offset_y;
                        state.scroll_by(delta);
                        state.offset_y != previous
                    });
        }
        if let Some(runtime) = self.engine.runtime_caches.carousels.get(&id).cloned() {
            return self.scroll_carousel(id, delta_x, delta_y, &runtime);
        }
        if self.engine.runtime_caches.tables.contains_key(&id) {
            return self.scroll_table(id, delta_x, delta_y);
        }
        if self.engine.runtime_caches.file_trees.contains_key(&id) && delta_y.is_finite() {
            return self
                .engine
                .widget_states
                .get_mut(&id)
                .and_then(WidgetState::as_file_tree_mut)
                .is_some_and(|state| {
                    let previous = state.scroll.offset_y;
                    state.scroll.scroll_by(delta_y);
                    state.scroll.offset_y != previous
                });
        }
        self.scroll_vertical_target(id, delta_y)
    }

    fn scroll_carousel(
        &mut self,
        id: u64,
        delta_x: f32,
        delta_y: f32,
        runtime: &super::CarouselRuntime<A::Message>,
    ) -> bool {
        let delta = carousel_wheel_delta(delta_x, delta_y, self.engine.control_direction(id));
        self.engine
            .widget_states
            .get_mut(&id)
            .and_then(WidgetState::as_carousel_mut)
            .is_some_and(|state| state.scroll_by_pixels(delta, &runtime.config, runtime.item_count))
    }

    fn scroll_vertical_target(&mut self, id: u64, delta_y: f32) -> bool {
        if !self.engine.scroll_target_is_live(id) {
            return false;
        }
        if self.scroll_virtual_multi_target(id, delta_y) {
            return true;
        }
        self.engine.cancel_smooth_scroll(id);
        let list = self.engine.runtime_caches.vlists.get(&id).cloned();
        let grid = self.engine.runtime_caches.vgrids.get(&id).cloned();
        let Some(state) = self.engine.widget_states.get_mut(&id) else {
            return false;
        };
        if let Some(scroll) = state.as_scroll_mut() {
            scroll.scroll_by(delta_y);
            return true;
        }
        if let (Some(list), Some(vlist)) = (list, state.as_vlist_mut()) {
            vlist.scroll_by(delta_y, list.item_height, list.item_count);
            return true;
        }
        if let (Some(grid), Some(vgrid)) = (grid, state.as_vgrid_mut()) {
            grid.geometry.scroll_by(vgrid, delta_y);
            return true;
        }
        false
    }

    fn close_all_selects(&mut self) {
        // Search keeps a separate dismissal latch because clicking its own
        // input must clear keyboard hover without suppressing the popup.
        for ws in self.engine.widget_states.values_mut() {
            if let Some(s) = ws.as_select_mut() {
                s.is_open = false;
                s.hovered_option = None;
            }
            if let Some(s) = ws.as_search_mut() {
                s.hovered_option = None;
            }
        }
        self.engine.layout_dirty = true;
    }

    fn dismiss_all_search_suggestions(&mut self) {
        latch_search_suggestion_dismissals(&mut self.engine.widget_states);
        self.engine.layout_dirty = true;
    }

    fn dismiss_open_popovers(&mut self) {
        let mut messages = collect_open_popover_dismissals(
            &self.engine.widget_states,
            &self.engine.runtime_caches.popover_dismiss,
        );
        messages.extend(
            self.engine
                .runtime_caches
                .viewport_geometry
                .hidden_popovers
                .iter()
                .filter_map(|id| self.engine.runtime_caches.popover_dismiss.get(id).cloned()),
        );
        self.engine.close_all_popovers();
        for message in messages {
            A::update(
                &mut self.engine.app_state,
                message,
                &mut self.engine.clipboard,
            );
            self.engine.layout_dirty = true;
        }
    }

    fn update_slider_drag(&mut self, sid: u64, cursor_x: f32) -> Result<(), RutterRunError> {
        self.refresh_layout_before_keyboard_input()?;
        let Some(slider) = self.engine.runtime_caches.sliders.get(&sid).cloned() else {
            self.engine.cancel_slider_drag();
            return Ok(());
        };
        if self.engine.drag_slider_id != Some(sid)
            || self.engine.drag_slider_generation != Some(slider.generation)
            || self.engine.focused_widget_id != Some(sid)
        {
            self.engine.cancel_slider_drag();
            return Ok(());
        }
        let Some(frame) = self
            .engine
            .runtime_caches
            .viewport_geometry
            .sliders
            .get(&sid)
        else {
            self.engine.cancel_slider_drag();
            return Ok(());
        };
        let (pad, track_width) = slider_track(frame.width());
        let Some(val) = slider_value_at(
            cursor_x,
            (frame.left + pad, track_width),
            slider.min,
            slider.max,
            slider.step,
            self.engine.control_direction(sid),
        ) else {
            return Ok(());
        };
        let msg = slider.on_change.call(val);
        A::update(&mut self.engine.app_state, msg, &mut self.engine.clipboard);
        self.engine.layout_dirty = true;
        self.redraw();
        Ok(())
    }

    fn begin_scroll_drag(&mut self, hit: crate::render::hit_test::ScrollbarDragHit) {
        self.engine.cancel_smooth_scroll(hit.id);
        if let Some(widget_state) = self.engine.widget_states.get_mut(&hit.id) {
            apply_scrollbar_drag_offset(widget_state, hit.start_offset, hit.axis);
        }
        let start_pointer = match hit.axis {
            ScrollbarAxis::Horizontal => self.cursor_pos.x,
            ScrollbarAxis::Vertical => self.cursor_pos.y,
        } / self.engine.scale_factor;
        self.engine.scroll_drag = Some(ScrollDrag {
            id: hit.id,
            axis: hit.axis,
            reversed: hit.reversed,
            start_pointer,
            start_offset: hit.start_offset,
            viewport_extent: hit.viewport_extent,
            content_extent: hit.content_extent,
            painted_thumb_extent: self
                .engine
                .runtime_caches
                .vgrids
                .get(&hit.id)
                .filter(|grid| grid.keyed)
                .and_then(|grid| {
                    grid.geometry
                        .scrollbar(hit.start_offset, hit.viewport_extent)
                        .map(|(_, _, height)| height)
                })
                .or_else(|| {
                    self.engine
                        .runtime_caches
                        .virtual_multi_selections
                        .get(&hit.id)
                        .and_then(|grid| grid.geometry.as_ref())
                        .and_then(|geometry| {
                            geometry.scrollbar(hit.start_offset, hit.viewport_extent)
                        })
                        .map(|(_, _, height)| height)
                })
                .or_else(|| {
                    self.engine
                        .runtime_caches
                        .viewport_geometry
                        .card_thumb_extents
                        .get(&hit.id)
                        .copied()
                }),
        });
        self.engine.active_scroll_id = Some(hit.id);
        self.redraw();
    }

    fn activate_table_of_contents_entry(&mut self, table_id: u64, focus_id: u64, target_y: f32) {
        self.focus_widget(Some(focus_id));
        self.engine.active_scroll_id = Some(table_id);
        self.engine
            .start_smooth_scroll(table_id, target_y, Instant::now());
    }

    fn focus_input_at(
        &mut self,
        id: u64,
        local_x: f32,
        local_y: f32,
        width: f32,
        height: f32,
        is_double: bool,
    ) {
        self.focus_widget(Some(id));
        self.engine.ensure_input_state(id);

        let theme = A::theme_for(&self.engine.app_state);
        let pad_x = theme.spacing * 2.0;
        let pad_y = theme.spacing;
        let input = self.engine.runtime_caches.inputs.get(&id).cloned();
        if self
            .engine
            .runtime_caches
            .searches
            .get(&id)
            .is_some_and(|runtime| runtime.combo_box)
            && let Some(state) = self
                .engine
                .widget_states
                .get_mut(&id)
                .and_then(WidgetState::as_search_mut)
        {
            let toggle =
                crate::combo_box::toggle_rect(skia_safe::Rect::from_xywh(0.0, 0.0, width, height));
            let toggle =
                skia_safe::Contains::contains(&toggle, skia_safe::Point::new(local_x, local_y));
            state.dismissed = if toggle { !state.dismissed } else { false };
            state.hovered_option = None;
            self.engine.layout_dirty = true;
            if toggle {
                self.focused_input_rect = None;
                return;
            }
        }
        let leading_text_inset = input
            .as_ref()
            .map(|input| input.leading_text_inset)
            .unwrap_or(0.0);
        if let Some(ist) = self.engine.input_states.get_mut(&id) {
            let mut fs = self.engine.font_system.borrow_mut();
            if let Some(input) = input.as_ref() {
                ist.sync_layout(
                    &mut fs,
                    input.visible_w,
                    theme.font_body,
                    input.is_multiline,
                );
            } else {
                ist.set_metrics(&mut fs, theme.font_body);
            }
            ist.clear_selection();
            let click_x = mapped_input_pointer_x(local_x, pad_x, leading_text_inset, ist.scroll_x);
            let click_y = ((local_y - pad_y) + ist.scroll_y).max(0.0);

            if is_double {
                ist.double_click_word(&mut fs, click_x as i32, click_y as i32);
            } else {
                ist.editor.action(
                    &mut fs,
                    Action::Click {
                        x: click_x as i32,
                        y: click_y as i32,
                    },
                );
            }
            ist.normalize_cursor();
            ist.sync_selection();

            let visible_w = input
                .as_ref()
                .map(|input| input.visible_w)
                .unwrap_or_else(|| (width - pad_x * 2.0 - leading_text_inset).max(24.0));
            let visible_h = input
                .as_ref()
                .map(|input| input.visible_h)
                .unwrap_or_else(|| (height - pad_y * 2.0).max(18.0));
            let is_password = input
                .as_ref()
                .map(|input| input.is_password)
                .unwrap_or(false);
            let is_multiline = input
                .as_ref()
                .map(|input| input.is_multiline)
                .unwrap_or(false);
            ist.update_scroll(
                &mut fs,
                visible_w,
                visible_h,
                theme.font_body,
                is_password,
                is_multiline,
            );
        }
    }

    fn handle_focused_widget_key(&mut self, key: &Key, repeat: bool) -> bool {
        let Some(fid) = self.engine.focused_widget_id else {
            return false;
        };
        if is_activation_key(key) && self.activate_toast_control(fid) {
            return true;
        }
        if self.engine.runtime_caches.inputs.contains_key(&fid) {
            return false;
        }
        if self.dispatch_custom_keyboard(fid, key, repeat) {
            return true;
        }
        if self.handle_dropdown_key(fid, key) {
            return true;
        }
        if self.handle_table_key(fid, key) {
            return true;
        }
        if self.handle_file_tree_key(fid, key, repeat) {
            return true;
        }

        if is_activation_key(key)
            && let Some(entry) = self
                .engine
                .runtime_caches
                .table_of_contents_entries
                .get(&fid)
                .copied()
        {
            self.activate_table_of_contents_entry(entry.parent_id, fid, entry.target_y);
            self.redraw();
            return true;
        }

        if let Some(msg) = self.engine.runtime_caches.buttons.get(&fid).cloned()
            && is_activation_key(key)
            && (!self.engine.runtime_caches.breadcrumb_links.contains(&fid)
                || matches!(key, Key::Named(NamedKey::Enter)))
        {
            A::update(&mut self.engine.app_state, msg, &mut self.engine.clipboard);
            self.engine.layout_dirty = true;
            self.redraw();
            return true;
        }

        if let Some(toggle) = self.engine.runtime_caches.checkboxes.get(&fid).cloned()
            && is_activation_key(key)
        {
            A::update(
                &mut self.engine.app_state,
                toggle.on_change.call(!toggle.checked),
                &mut self.engine.clipboard,
            );
            self.engine.layout_dirty = true;
            self.redraw();
            return true;
        }

        if let Some(toggle) = self.engine.runtime_caches.switches.get(&fid).cloned()
            && is_activation_key(key)
        {
            A::update(
                &mut self.engine.app_state,
                toggle.on_change.call(!toggle.checked),
                &mut self.engine.clipboard,
            );
            self.engine.layout_dirty = true;
            self.redraw();
            return true;
        }

        if let Some(on_select) = self.engine.runtime_caches.radios.get(&fid).cloned()
            && is_activation_key(key)
        {
            A::update(
                &mut self.engine.app_state,
                on_select.call(()),
                &mut self.engine.clipboard,
            );
            self.engine.layout_dirty = true;
            self.redraw();
            return true;
        }

        if let Some(msg) = self.engine.runtime_caches.accordions.get(&fid).cloned()
            && is_activation_key(key)
        {
            A::update(&mut self.engine.app_state, msg, &mut self.engine.clipboard);
            self.engine.layout_dirty = true;
            self.redraw();
            return true;
        }

        if let Some(slider) = self.engine.runtime_caches.sliders.get(&fid).cloned() {
            let step = slider.step.max(f32::EPSILON);
            let next_value = match key {
                Key::Named(NamedKey::ArrowDown) => Some(slider.value - step),
                Key::Named(NamedKey::ArrowUp) => Some(slider.value + step),
                Key::Named(NamedKey::Home) => Some(slider.min),
                Key::Named(NamedKey::End) => Some(slider.max),
                Key::Named(NamedKey::PageUp) => Some(slider.value + slider.step.max(1.0) * 10.0),
                Key::Named(NamedKey::PageDown) => Some(slider.value - slider.step.max(1.0) * 10.0),
                _ => inline_arrow_forward(key, self.engine.control_direction(fid))
                    .map(|forward| slider.value + if forward { step } else { -step }),
            };
            if let Some(next_value) = next_value {
                let snapped = snap_to_step(next_value, slider.min, slider.max, slider.step);
                A::update(
                    &mut self.engine.app_state,
                    slider.on_change.call(snapped),
                    &mut self.engine.clipboard,
                );
                self.engine.layout_dirty = true;
                self.redraw();
                return true;
            }
        }

        if self.adjust_focused_counter_key(fid, key) {
            self.redraw();
            return true;
        }

        if let Some(select) = self.engine.runtime_caches.selects.get(&fid).cloned() {
            let mut dirty = false;
            if is_activation_key(key) {
                let was_open = self
                    .engine
                    .widget_states
                    .get(&fid)
                    .and_then(WidgetState::as_select)
                    .is_some_and(|state| state.is_open);
                self.close_all_selects();
                if let Some(ws) = self.engine.widget_states.get_mut(&fid)
                    && let Some(state) = ws.as_select_mut()
                {
                    state.is_open = !was_open;
                    dirty = true;
                }
                if dirty {
                    self.engine.layout_dirty = true;
                    self.redraw();
                    return true;
                }
            }

            if select.option_count > 0 {
                let next_index = match key {
                    Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::ArrowRight) => {
                        Some((select.selected_index + 1).min(select.option_count - 1))
                    }
                    Key::Named(NamedKey::ArrowUp) | Key::Named(NamedKey::ArrowLeft) => {
                        Some(select.selected_index.saturating_sub(1))
                    }
                    Key::Named(NamedKey::Home) => Some(0),
                    Key::Named(NamedKey::End) => Some(select.option_count - 1),
                    _ => None,
                };
                if let Some(next_index) = next_index {
                    if let Some(ws) = self.engine.widget_states.get_mut(&fid)
                        && let Some(state) = ws.as_select_mut()
                    {
                        state.hovered_option = Some(next_index);
                    }
                    A::update(
                        &mut self.engine.app_state,
                        select.on_change.call(next_index),
                        &mut self.engine.clipboard,
                    );
                    self.engine.layout_dirty = true;
                    self.redraw();
                    return true;
                }
            }
        }

        if let Some(tab_item) = self.engine.runtime_caches.tab_items.get(&fid)
            && let Some(tab) = self.engine.runtime_caches.tabs.get(&tab_item.parent_id)
        {
            let direction = self.engine.control_direction(tab_item.parent_id);
            if let Some(next) = tab_navigation(tab, key, tab_item.index, direction) {
                if let Some(index) = next {
                    self.activate_tab_item(tab_item.parent_id, index, tab.focus_ids[index]);
                    self.redraw();
                }
                return true;
            }
        }

        if self.handle_carousel_key(fid, key) {
            return true;
        }

        if let Some(vlist) = self.engine.runtime_caches.vlists.get(&fid).cloned() {
            match key {
                Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::ArrowUp) => {
                    let current = self
                        .engine
                        .widget_states
                        .get(&fid)
                        .and_then(WidgetState::as_vlist)
                        .and_then(|state| state.selected_row)
                        .unwrap_or(0);
                    let next = if matches!(key, Key::Named(NamedKey::ArrowDown)) {
                        (current + 1).min(vlist.item_count.saturating_sub(1))
                    } else {
                        current.saturating_sub(1)
                    };
                    if self.disabled_virtual_item(fid, next) {
                        return true;
                    }
                    if let Some(ws) = self.engine.widget_states.get_mut(&fid)
                        && let Some(state) = ws.as_vlist_mut()
                    {
                        state.selected_row = Some(next);
                        state.scroll_to_index(next, vlist.item_height, vlist.item_count);
                        A::update(
                            &mut self.engine.app_state,
                            vlist.on_select.call(next),
                            &mut self.engine.clipboard,
                        );
                        self.engine.layout_dirty = true;
                        self.redraw();
                        return true;
                    }
                }
                _ => {}
            }
        }

        if self.handle_section_grid_key(fid, key) {
            return true;
        }
        if let Some(vgrid) = self.engine.runtime_caches.vgrids.get(&fid).cloned() {
            let current = self
                .engine
                .widget_states
                .get(&fid)
                .and_then(|ws| ws.as_vgrid())
                .and_then(|state| state.selected_item)
                .unwrap_or(0);
            let next_index = match key {
                Key::Named(NamedKey::ArrowLeft) => Some(current.saturating_sub(1)),
                Key::Named(NamedKey::ArrowRight) => {
                    Some((current + 1).min(vgrid.item_count.saturating_sub(1)))
                }
                Key::Named(NamedKey::ArrowUp) => Some(current.saturating_sub(vgrid.columns.max(1))),
                Key::Named(NamedKey::ArrowDown) => {
                    Some((current + vgrid.columns.max(1)).min(vgrid.item_count.saturating_sub(1)))
                }
                Key::Named(NamedKey::Home) => Some(0),
                Key::Named(NamedKey::End) => Some(vgrid.item_count.saturating_sub(1)),
                Key::Named(NamedKey::PageUp) => {
                    let rows_per_page = self
                        .engine
                        .widget_states
                        .get(&fid)
                        .and_then(|ws| ws.as_vgrid())
                        .map(|state| (state.viewport_h / vgrid.item_height).floor() as usize)
                        .unwrap_or(1)
                        .max(1);
                    Some(current.saturating_sub(rows_per_page * vgrid.columns.max(1)))
                }
                Key::Named(NamedKey::PageDown) => {
                    let rows_per_page = self
                        .engine
                        .widget_states
                        .get(&fid)
                        .and_then(|ws| ws.as_vgrid())
                        .map(|state| (state.viewport_h / vgrid.item_height).floor() as usize)
                        .unwrap_or(1)
                        .max(1);
                    Some(
                        (current + rows_per_page * vgrid.columns.max(1))
                            .min(vgrid.item_count.saturating_sub(1)),
                    )
                }
                _ if is_activation_key(key) => {
                    Some(current.min(vgrid.item_count.saturating_sub(1)))
                }
                _ => None,
            };
            if let Some(next_index) = next_index {
                if self.disabled_virtual_item(fid, next_index) {
                    return true;
                }
                if let Some(ws) = self.engine.widget_states.get_mut(&fid)
                    && let Some(state) = ws.as_vgrid_mut()
                {
                    state.selected_item = Some(next_index);
                    state.scroll_to_index(
                        next_index,
                        vgrid.item_height,
                        vgrid.item_count,
                        vgrid.columns,
                    );
                }
                A::update(
                    &mut self.engine.app_state,
                    vgrid.on_select.call(next_index),
                    &mut self.engine.clipboard,
                );
                self.engine.layout_dirty = true;
                self.redraw();
                return true;
            }
        }

        false
    }

    fn handle_section_grid_key(&mut self, id: u64, key: &Key) -> bool {
        let Some(runtime) = self.engine.runtime_caches.vgrids.get(&id).cloned() else {
            return false;
        };
        if !runtime.geometry.is_sectioned() {
            return false;
        }
        let Some(state) = self
            .engine
            .widget_states
            .get(&id)
            .and_then(WidgetState::as_vgrid)
        else {
            return false;
        };
        let current = state
            .selected_item
            .unwrap_or(0)
            .min(runtime.item_count.saturating_sub(1));
        let next = match key {
            Key::Named(NamedKey::ArrowLeft) => current.saturating_sub(1),
            Key::Named(NamedKey::ArrowRight) => {
                (current + 1).min(runtime.item_count.saturating_sub(1))
            }
            Key::Named(NamedKey::ArrowUp) => runtime.geometry.vertical(current, false),
            Key::Named(NamedKey::ArrowDown) => runtime.geometry.vertical(current, true),
            Key::Named(NamedKey::PageUp) => runtime.geometry.page(current, false, state.viewport_h),
            Key::Named(NamedKey::PageDown) => {
                runtime.geometry.page(current, true, state.viewport_h)
            }
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => runtime.item_count.saturating_sub(1),
            _ if is_activation_key(key) => current,
            _ => return false,
        };
        if self.disabled_virtual_item(id, next) {
            return true;
        }
        if let Some(state) = self
            .engine
            .widget_states
            .get_mut(&id)
            .and_then(WidgetState::as_vgrid_mut)
        {
            state.selected_item = Some(next);
            runtime.geometry.reveal(state, next);
        }
        A::update(
            &mut self.engine.app_state,
            runtime.on_select.call(next),
            &mut self.engine.clipboard,
        );
        self.engine.layout_dirty = true;
        self.redraw();
        true
    }

    fn handle_carousel_key(&mut self, id: u64, key: &Key) -> bool {
        let Some(runtime) = self.engine.runtime_caches.carousels.get(&id).cloned() else {
            return false;
        };
        let current = self.carousel_current_index(id, &runtime);
        let Some(next) = carousel_key_index(
            key,
            current,
            runtime.item_count,
            self.engine.control_direction(id),
        ) else {
            return false;
        };
        self.dispatch_carousel_selection(id, next, &runtime);
        true
    }

    fn carousel_current_index(
        &self,
        id: u64,
        runtime: &super::CarouselRuntime<A::Message>,
    ) -> usize {
        self.engine
            .widget_states
            .get(&id)
            .and_then(WidgetState::as_carousel)
            .and_then(|state| state.current_index(&runtime.config, runtime.item_count))
            .unwrap_or(0)
    }

    fn dispatch_carousel_selection(
        &mut self,
        id: u64,
        index: usize,
        runtime: &super::CarouselRuntime<A::Message>,
    ) {
        if self.disabled_virtual_item(id, index) {
            return;
        }
        if let Some(WidgetState::Carousel(state)) = self.engine.widget_states.get_mut(&id) {
            state.select(index, &runtime.config, runtime.item_count);
        }
        A::update(
            &mut self.engine.app_state,
            runtime.on_select.call(index),
            &mut self.engine.clipboard,
        );
        self.engine.layout_dirty = true;
        self.redraw();
    }

    fn disabled_virtual_item(&mut self, id: u64, index: usize) -> bool {
        let widget = A::view(&mut self.engine.app_state);
        crate::widget::interactive_item_disabled(&widget, id, index)
    }

    fn handle_key(&mut self, key: &Key, repeat: bool) {
        if self.handle_context_menu_key(key) {
            return;
        }
        if self.handle_menubar_key(key) {
            return;
        }
        let drawer_traps_focus = self.engine.runtime_caches.drawer_focus_scope.is_some();
        if !drawer_traps_focus
            && self.engine.focused_widget_id.is_none()
            && self.handle_scroll_navigation_key(key)
        {
            return;
        }
        if !drawer_traps_focus
            && self.engine.focused_widget_id.is_none()
            && let Some(sid) = self.engine.active_scroll_id
        {
            if self.handle_section_grid_key(sid, key) {
                return;
            }
            if self.handle_carousel_key(sid, key) {
                return;
            }
            if self
                .engine
                .runtime_caches
                .virtual_multi_selections
                .contains_key(&sid)
                && self.handle_virtual_multi_selection_key(sid, key, repeat)
            {
                return;
            }
            let vlist_props = self
                .engine
                .runtime_caches
                .vlists
                .get(&sid)
                .map(|v| (v.item_height, v.item_count, v.on_select.clone()));
            let vgrid_props = self
                .engine
                .runtime_caches
                .vgrids
                .get(&sid)
                .map(|v| (v.item_height, v.item_count, v.columns, v.on_select.clone()));
            match key {
                Key::Named(NamedKey::ArrowDown) => {
                    if let Some(ws) = self.engine.widget_states.get_mut(&sid) {
                        if let Some(s) = ws.as_vlist_mut() {
                            if let Some((ih, ic, cb)) = vlist_props {
                                let new_sel = s.selected_row.unwrap_or(0) + 1;
                                if new_sel < ic {
                                    s.selected_row = Some(new_sel);
                                    s.scroll_to_index(new_sel, ih, ic);
                                    A::update(
                                        &mut self.engine.app_state,
                                        cb.call(new_sel),
                                        &mut self.engine.clipboard,
                                    );
                                    self.engine.layout_dirty = true;
                                    self.redraw();
                                    return;
                                }
                            }
                        } else if let Some(s) = ws.as_vgrid_mut()
                            && let Some((ih, ic, cols, cb)) = vgrid_props
                        {
                            let new_sel = (s.selected_item.unwrap_or(0) + cols.max(1))
                                .min(ic.saturating_sub(1));
                            s.selected_item = Some(new_sel);
                            s.scroll_to_index(new_sel, ih, ic, cols);
                            A::update(
                                &mut self.engine.app_state,
                                cb.call(new_sel),
                                &mut self.engine.clipboard,
                            );
                            self.engine.layout_dirty = true;
                            self.redraw();
                            return;
                        }
                    }
                }
                Key::Named(NamedKey::ArrowUp) => {
                    if let Some(ws) = self.engine.widget_states.get_mut(&sid) {
                        if let Some(s) = ws.as_vlist_mut() {
                            if let Some((ih, ic, cb)) = vlist_props {
                                let new_sel = s.selected_row.unwrap_or(0).saturating_sub(1);
                                s.selected_row = Some(new_sel);
                                s.scroll_to_index(new_sel, ih, ic);
                                A::update(
                                    &mut self.engine.app_state,
                                    cb.call(new_sel),
                                    &mut self.engine.clipboard,
                                );
                                self.engine.layout_dirty = true;
                                self.redraw();
                                return;
                            }
                        } else if let Some(s) = ws.as_vgrid_mut()
                            && let Some((ih, ic, cols, cb)) = vgrid_props
                        {
                            let _ = ic;
                            let new_sel = s.selected_item.unwrap_or(0).saturating_sub(cols.max(1));
                            s.selected_item = Some(new_sel);
                            s.scroll_to_index(new_sel, ih, ic, cols);
                            A::update(
                                &mut self.engine.app_state,
                                cb.call(new_sel),
                                &mut self.engine.clipboard,
                            );
                            self.engine.layout_dirty = true;
                            self.redraw();
                            return;
                        }
                    }
                }
                Key::Named(NamedKey::PageDown) => {
                    if let Some(ws) = self.engine.widget_states.get_mut(&sid) {
                        if let Some(s) = ws.as_vlist_mut() {
                            if let Some((ih, ic, _)) = vlist_props {
                                s.scroll_by(s.viewport_h * 0.9, ih, ic);
                                self.redraw();
                                return;
                            }
                        } else if let Some(s) = ws.as_vgrid_mut()
                            && let Some((ih, ic, cols, _)) = vgrid_props
                        {
                            s.scroll_by(s.viewport_h * 0.9, ih, ic, cols);
                            self.redraw();
                            return;
                        }
                    }
                }
                Key::Named(NamedKey::PageUp) => {
                    if let Some(ws) = self.engine.widget_states.get_mut(&sid) {
                        if let Some(s) = ws.as_vlist_mut() {
                            if let Some((ih, ic, _)) = vlist_props {
                                s.scroll_by(-s.viewport_h * 0.9, ih, ic);
                                self.redraw();
                                return;
                            }
                        } else if let Some(s) = ws.as_vgrid_mut()
                            && let Some((ih, ic, cols, _)) = vgrid_props
                        {
                            s.scroll_by(-s.viewport_h * 0.9, ih, ic, cols);
                            self.redraw();
                            return;
                        }
                    }
                }
                _ => {}
            }
        }

        if let Key::Named(NamedKey::Tab) = key {
            self.handle_tab();
            return;
        }
        if let Key::Named(NamedKey::Escape) = key {
            // A visible suggestions popup absorbs Escape first: it dismisses
            // only its own popup instead of tearing down every overlay.
            if self.dismiss_focused_search_suggestions() {
                self.redraw();
                return;
            }
            if self.close_active_dropdown_menu() {
                self.redraw();
                return;
            }
            if !self.engine.runtime_caches.drawers.is_empty() {
                let popup_open = self.engine.any_popover_open()
                    || self.engine.any_context_menu_open()
                    || self
                        .engine
                        .widget_states
                        .values()
                        .any(|state| state.as_select().is_some_and(|select| select.is_open));
                if !popup_open && self.dismiss_front_drawer() {
                    return;
                }
            }
            self.close_all_selects();
            self.engine.close_all_context_menus();
            self.dismiss_open_popovers();
            self.engine.active_scroll_id = None;
            self.redraw();
            return;
        }
        if let Some(focused_id) = self.engine.focused_widget_id
            && self.handle_virtual_multi_selection_key(focused_id, key, repeat)
        {
            return;
        }
        if self.engine.modifiers.state().control_key() {
            if self.engine.focused_input_id().is_none() {
                return;
            }
            if let Key::Character(ch) = key {
                match ch.to_lowercase().as_str() {
                    "c" => {
                        self.do_copy();
                        return;
                    }
                    "v" => {
                        self.do_paste();
                        return;
                    }
                    "a" => {
                        self.do_select_all();
                        return;
                    }
                    "z" => {
                        self.do_undo();
                        return;
                    }
                    "y" => {
                        self.do_redo();
                        return;
                    }
                    _ => {}
                }
            }
        }
        if self.engine.focused_input_id().is_some() {
            self.handle_text_input(key);
            return;
        }
        if !self.handle_focused_widget_key(key, repeat) {
            self.handle_scroll_navigation_key(key);
        }
    }

    fn handle_tab(&mut self) {
        if let Some((id, _)) = self
            .engine
            .focused_widget_id
            .and_then(|focus_id| self.dropdown_focus_target(focus_id))
        {
            self.close_dropdown_menu(id, true);
        }
        let ids: Vec<_> = self
            .engine
            .runtime_caches
            .focus_order
            .iter()
            .copied()
            .filter(|id| {
                !self
                    .engine
                    .runtime_caches
                    .viewport_geometry
                    .hidden_focus
                    .contains(id)
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        let shift = self.engine.modifiers.state().shift_key();
        let next = match self.engine.focused_widget_id.filter(|id| {
            Some(*id) != self.engine.runtime_caches.drawer_focus_scope || ids.contains(id)
        }) {
            Some(cur) => {
                let n = ids.len();
                let i = ids.iter().position(|&x| x == cur).unwrap_or(0);
                ids[if shift { (i + n - 1) % n } else { (i + 1) % n }]
            }
            None => {
                if shift {
                    ids[ids.len() - 1]
                } else {
                    ids[0]
                }
            }
        };
        self.focused_input_rect = None;
        self.engine.shortcut_focus_hint = true;
        self.focus_widget(Some(next));
        self.redraw();
    }

    fn handle_text_input(&mut self, key: &Key) {
        let Some(fid) = self.engine.focused_input_id() else {
            return;
        };

        let is_shift = self.engine.modifiers.state().shift_key();
        let is_arrow = matches!(
            key,
            Key::Named(NamedKey::ArrowLeft)
                | Key::Named(NamedKey::ArrowRight)
                | Key::Named(NamedKey::ArrowUp)
                | Key::Named(NamedKey::ArrowDown)
        );
        let is_page = matches!(key, Key::Named(NamedKey::PageUp | NamedKey::PageDown));
        let is_del_key = matches!(
            key,
            Key::Named(NamedKey::Backspace) | Key::Named(NamedKey::Delete)
        );

        let Some(input) = self.engine.runtime_caches.inputs.get(&fid).cloned() else {
            return;
        };

        let on_change = input.on_change;
        let on_submit = input.on_submit.clone();
        let is_password = input.is_password;
        let is_multiline = input.is_multiline;
        let visible_w = input.visible_w;
        let visible_h = input.visible_h;
        let theme = A::theme_for(&self.engine.app_state);

        // Suggestions capture navigation only while their popup is visible;
        // Enter without a selectable hover falls through to normal submit.
        if self.handle_search_input_key(fid, key) {
            return;
        }
        // Focused single-line editors consume page keys without moving their
        // caret/selection or leaking scrolling to the containing document.
        if is_page && !is_multiline {
            return;
        }

        let mut content_changed = false;
        let mut visual_changed = false;
        let mut full = None;
        let mut deleted_selection = None;
        let mut selection_rejected = false;
        let mut submit_msg = None;

        if let Some(ist) = self.engine.input_states.get_mut(&fid) {
            {
                let mut fs = self.engine.font_system.borrow_mut();
                ist.sync_layout(&mut fs, visible_w, theme.font_body, is_multiline);
            }

            if is_del_key {
                let mut fs = self.engine.font_system.borrow_mut();
                ist.normalize_cursor();
                match ist.try_delete_selection(&mut fs) {
                    Ok(true) => {
                        ist.update_scroll(
                            &mut fs,
                            visible_w,
                            visible_h,
                            theme.font_body,
                            is_password,
                            is_multiline,
                        );
                        deleted_selection = Some(ist.text());
                    }
                    Ok(false) => {}
                    Err(_) => selection_rejected = true,
                }
            }

            if deleted_selection.is_none() && !selection_rejected {
                if (is_arrow || is_page) && is_shift {
                    let mut fs = self.engine.font_system.borrow_mut();
                    update_shift_selection(
                        ist,
                        key,
                        self.engine.modifiers.state().control_key(),
                        &mut fs,
                        is_multiline.then_some(visible_h),
                    );
                    visual_changed = true;
                } else if is_arrow || is_page {
                    ist.clear_selection();
                    ist.editor.set_selection(cosmic_text::Selection::None);
                    let mut fs = self.engine.font_system.borrow_mut();
                    move_input_cursor(
                        ist,
                        key,
                        self.engine.modifiers.state().control_key(),
                        &mut fs,
                        is_multiline.then_some(visible_h),
                    );
                    visual_changed = true;
                } else {
                    ist.clear_selection();
                    if let Key::Named(NamedKey::Enter) = key {
                        if is_multiline {
                            let mut fs = self.engine.font_system.borrow_mut();
                            content_changed = ist.try_insert_text(&mut fs, "\n").unwrap_or(false);
                            visual_changed = content_changed;
                        } else {
                            submit_msg = on_submit.clone();
                        }
                    } else if let Some(action) =
                        map_key(key, self.engine.modifiers.state().control_key())
                    {
                        let mut fs = self.engine.font_system.borrow_mut();
                        let before = ist.text_byte_len();
                        content_changed = if ist.is_sensitive() {
                            sensitive_delete_action(ist, key, &mut fs).unwrap_or(false)
                        } else {
                            ist.normalize_cursor();
                            ist.editor.action(&mut fs, action);
                            ist.normalize_cursor();
                            ist.text_byte_len() != before
                        };
                        visual_changed = true;
                    }
                }

                if visual_changed {
                    let mut fs = self.engine.font_system.borrow_mut();
                    ist.update_scroll(
                        &mut fs,
                        visible_w,
                        visible_h,
                        theme.font_body,
                        is_password,
                        is_multiline,
                    );
                }
                if content_changed {
                    full = Some(ist.text());
                }
            }
        }

        if let Some(full) = deleted_selection {
            self.refresh_search_suggestions_after_edit(fid);
            let msg = on_change.call(full);
            A::update(&mut self.engine.app_state, msg, &mut self.engine.clipboard);
            self.engine.cursor_blink.reset();
            self.engine.schedule_snapshot();
            self.engine.layout_dirty = true;
            self.redraw();
            return;
        }

        if let Some(msg) = submit_msg {
            self.engine.cursor_blink.reset();
            A::update(&mut self.engine.app_state, msg, &mut self.engine.clipboard);
            self.engine.layout_dirty = true;
            self.redraw();
            return;
        }

        if let Some(full) = full {
            self.engine.cursor_blink.reset();
            self.engine.schedule_snapshot();
            self.refresh_search_suggestions_after_edit(fid);
            let msg = on_change.call(full);
            A::update(&mut self.engine.app_state, msg, &mut self.engine.clipboard);
            self.engine.layout_dirty = true;
            self.redraw();
            return;
        }

        if visual_changed {
            self.engine.cursor_blink.reset();
            self.redraw();
        }
    }

    fn do_copy(&mut self) {
        if let Some(fid) = self.engine.focused_input_id() {
            let runtime = self.engine.runtime_caches.inputs.get(&fid);
            let state = self.engine.input_states.get(&fid);
            if input_copy_is_blocked(runtime, state) {
                self.redraw();
                return;
            }
            if let (Some(input), Some(state)) = (runtime, state)
                && let Ok(text_to_copy) = copy_input_text(state, input.limits)
            {
                let _ = self.engine.clipboard.set_text(text_to_copy);
            }
        }
        self.redraw();
    }

    fn do_paste(&mut self) {
        let Some(fid) = self.engine.focused_input_id() else {
            return;
        };

        let Some(input) = self.engine.runtime_caches.inputs.get(&fid).cloned() else {
            return;
        };
        if !self.engine.input_states.contains_key(&fid) {
            return;
        }
        let Ok(mut clipboard_text) = self.engine.clipboard.get_text() else {
            return;
        };
        let mut txt =
            match sanitize_clipboard_text(&clipboard_text, input.is_multiline, input.limits) {
                Ok(text) => text,
                Err(_) => {
                    zeroize_sensitive_text(input.is_password, &mut clipboard_text);
                    return;
                }
            };
        zeroize_sensitive_text(input.is_password, &mut clipboard_text);
        if txt.is_empty() {
            zeroize_sensitive_text(input.is_password, &mut txt);
            return;
        }

        let theme = A::theme_for(&self.engine.app_state);
        let full = if let Some(s) = self.engine.input_states.get_mut(&fid) {
            let mut fs = self.engine.font_system.borrow_mut();
            s.sync_layout(
                &mut fs,
                input.visible_w,
                theme.font_body,
                input.is_multiline,
            );
            let changed = match s.try_insert_text(&mut fs, &txt) {
                Ok(changed) => changed,
                Err(_) => {
                    zeroize_sensitive_text(input.is_password, &mut txt);
                    return;
                }
            };
            if !changed {
                zeroize_sensitive_text(input.is_password, &mut txt);
                return;
            }
            s.snapshot();
            s.update_scroll(
                &mut fs,
                input.visible_w,
                input.visible_h,
                theme.font_body,
                input.is_password,
                input.is_multiline,
            );
            s.text()
        } else {
            zeroize_sensitive_text(input.is_password, &mut txt);
            return;
        };

        zeroize_sensitive_text(input.is_password, &mut txt);
        self.refresh_search_suggestions_after_edit(fid);
        A::update(
            &mut self.engine.app_state,
            input.on_change.call(full),
            &mut self.engine.clipboard,
        );
        self.engine.cursor_blink.reset();
        self.engine.layout_dirty = true;
        self.redraw();
    }

    fn do_select_all(&mut self) {
        let Some(fid) = self.engine.focused_input_id() else {
            return;
        };

        let Some(input) = self.engine.runtime_caches.inputs.get(&fid).cloned() else {
            return;
        };

        let theme = A::theme_for(&self.engine.app_state);
        if let Some(s) = self.engine.input_states.get_mut(&fid) {
            let mut fs = self.engine.font_system.borrow_mut();
            s.sync_layout(
                &mut fs,
                input.visible_w,
                theme.font_body,
                input.is_multiline,
            );
            s.select_all(&mut fs);
            s.update_scroll(
                &mut fs,
                input.visible_w,
                input.visible_h,
                theme.font_body,
                input.is_password,
                input.is_multiline,
            );
        }
        self.redraw();
    }

    fn do_undo(&mut self) {
        let Some(fid) = self.engine.focused_input_id() else {
            return;
        };
        let Some(input) = self.engine.runtime_caches.inputs.get(&fid).cloned() else {
            return;
        };

        let Some(full) = self.restore_input_history(fid, &input, InputWidgetState::try_undo) else {
            return;
        };
        self.refresh_search_suggestions_after_edit(fid);
        A::update(
            &mut self.engine.app_state,
            input.on_change.call(full),
            &mut self.engine.clipboard,
        );
        self.engine.cursor_blink.reset();
        self.engine.layout_dirty = true;
        self.redraw();
    }

    fn do_redo(&mut self) {
        let Some(fid) = self.engine.focused_input_id() else {
            return;
        };
        let Some(input) = self.engine.runtime_caches.inputs.get(&fid).cloned() else {
            return;
        };

        let Some(full) = self.restore_input_history(fid, &input, InputWidgetState::try_redo) else {
            return;
        };
        self.refresh_search_suggestions_after_edit(fid);
        A::update(
            &mut self.engine.app_state,
            input.on_change.call(full),
            &mut self.engine.clipboard,
        );
        self.engine.cursor_blink.reset();
        self.engine.layout_dirty = true;
        self.redraw();
    }

    fn restore_input_history(
        &mut self,
        input_id: u64,
        input: &InputRuntime<A::Message>,
        restore: fn(
            &mut InputWidgetState,
            &mut cosmic_text::FontSystem,
        ) -> Result<bool, InputLimitError>,
    ) -> Option<String> {
        let theme = A::theme_for(&self.engine.app_state);
        let state = self.engine.input_states.get_mut(&input_id)?;
        let mut font_system = self.engine.font_system.borrow_mut();
        state.sync_layout(
            &mut font_system,
            input.visible_w,
            theme.font_body,
            input.is_multiline,
        );
        if !restore(state, &mut font_system).ok()? {
            return None;
        }
        state.update_scroll(
            &mut font_system,
            input.visible_w,
            input.visible_h,
            theme.font_body,
            input.is_password,
            input.is_multiline,
        );
        Some(state.text())
    }
}

fn latch_search_suggestion_dismissals(states: &mut HashMap<u64, WidgetState>) {
    for state in states.values_mut() {
        let Some(search) = state.as_search_mut() else {
            continue;
        };
        search.dismissed = true;
        search.hovered_option = None;
    }
}

fn mapped_input_pointer_x(
    local_x: f32,
    horizontal_padding: f32,
    leading_text_inset: f32,
    scroll_x: f32,
) -> f32 {
    (local_x - horizontal_padding - leading_text_inset + scroll_x).max(0.0)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        time::{Duration, Instant},
    };

    use cosmic_text::FontSystem;
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseScrollDelta;
    use winit::keyboard::{Key, NamedKey};

    use super::{
        WindowEventDestination, animation_frame_deadline, apply_scrollbar_drag_offset,
        carousel_key_index, carousel_wheel_delta, classify_window_event, clock_tick_delay,
        collect_open_popover_dismissals, collect_toast_runtime_state, input_copy_is_blocked,
        is_double_click, latch_search_suggestion_dismissals, logical_cursor_position,
        mapped_input_pointer_x, sanitize_clipboard_text, sanitize_input_text,
        virtual_multi_pointer_index, wheel_deltas, wheel_select_index,
    };
    use crate::LayoutDirection;
    use crate::engine::widget_state::{
        PopoverState, ScrollState, SearchState, ToastState, VirtualGridState, VirtualListState,
        WidgetState,
    };
    use crate::input_limits::{InputKind, InputLimits};
    use crate::input_state::InputWidgetState;
    use crate::render::hit_test::{HitResult, ScrollbarAxis};
    use skia_safe::Point;

    #[test]
    fn click_after_double_click_is_single_even_inside_double_click_interval() {
        let first = Instant::now();
        let cursor = Point::new(20.0, 10.0);
        let second = first + Duration::from_millis(100);
        assert!(is_double_click(second, first, cursor, cursor, false));
        assert!(!is_double_click(
            second + Duration::from_millis(100),
            second,
            cursor,
            cursor,
            true,
        ));
    }

    #[test]
    fn pointer_position_uses_logical_coordinates_at_fractional_scale() {
        let position = logical_cursor_position(PhysicalPosition::new(300.0, 150.0), 1.5);
        assert_eq!(position.x, 200.0);
        assert_eq!(position.y, 100.0);
    }

    #[test]
    fn wheel_deltas_preserve_horizontal_trackpad_input() {
        assert_eq!(
            wheel_deltas(MouseScrollDelta::LineDelta(2.0, -1.0), 1.0),
            (-80.0, 40.0)
        );
        assert_eq!(
            wheel_deltas(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(12.0, -8.0)),
                1.0
            ),
            (-12.0, 8.0)
        );
    }

    #[test]
    fn input_pointer_mapping_accounts_for_leading_icon_spacing() {
        assert_eq!(mapped_input_pointer_x(24.0, 16.0, 4.0, 3.0), 7.0);
        assert_eq!(mapped_input_pointer_x(10.0, 16.0, 4.0, 0.0), 0.0);
    }

    #[test]
    fn pointer_capture_routes_list_and_grid_items_from_the_same_collection() {
        assert_eq!(
            virtual_multi_pointer_index::<()>(7, Some(HitResult::VListSelect { id: 7, index: 2 })),
            Some(2)
        );
        assert_eq!(
            virtual_multi_pointer_index::<()>(7, Some(HitResult::VGridSelect { id: 7, index: 5 })),
            Some(5)
        );
        assert_eq!(
            virtual_multi_pointer_index::<()>(7, Some(HitResult::VGridSelect { id: 8, index: 5 })),
            None
        );
    }

    #[test]
    fn scrollbar_drag_writes_the_target_offset_to_every_vertical_scroll_state() {
        let mut scroll = WidgetState::Scroll(ScrollState::default());
        let mut list = WidgetState::VList(VirtualListState::default());
        let mut grid = WidgetState::VGrid(VirtualGridState::default());

        apply_scrollbar_drag_offset(&mut scroll, 120.0, ScrollbarAxis::Vertical);
        apply_scrollbar_drag_offset(&mut list, 240.0, ScrollbarAxis::Vertical);
        apply_scrollbar_drag_offset(&mut grid, 360.0, ScrollbarAxis::Vertical);

        assert_eq!(scroll.as_scroll().map(|state| state.offset_y), Some(120.0));
        assert_eq!(list.as_vlist().map(|state| state.scroll_y), Some(240.0));
        assert_eq!(grid.as_vgrid().map(|state| state.scroll_y), Some(360.0));
    }

    #[test]
    fn clock_tick_delay_targets_the_next_second_boundary() {
        assert_eq!(clock_tick_delay(0), Duration::from_secs(1));
        assert_eq!(clock_tick_delay(250_000_000), Duration::from_millis(750));
        assert_eq!(clock_tick_delay(999_999_999), Duration::from_nanos(1));
    }

    #[test]
    fn pending_smooth_scroll_schedules_the_next_animation_frame() {
        let now = Instant::now();

        assert_eq!(
            animation_frame_deadline(now, false, false, true),
            Some(now + Duration::from_millis(16))
        );
        assert_eq!(animation_frame_deadline(now, false, false, false), None);
    }

    #[test]
    fn select_wheel_navigation_clamps_to_option_boundaries() {
        assert_eq!(wheel_select_index(1, 4, 40.0), Some(2));
        assert_eq!(wheel_select_index(1, 4, -40.0), Some(0));
        assert_eq!(wheel_select_index(3, 4, 40.0), None);
        assert_eq!(wheel_select_index(0, 4, -40.0), None);
    }

    #[test]
    fn secondary_dismissal_latches_search_popups_closed() {
        let mut states = HashMap::from([(
            7,
            WidgetState::Search(SearchState {
                hovered_option: Some(2),
                dismissed: false,
            }),
        )]);

        latch_search_suggestion_dismissals(&mut states);

        let state = states.get(&7).and_then(WidgetState::as_search).unwrap();
        assert!(state.dismissed);
        assert_eq!(state.hovered_option, None);
    }

    #[test]
    fn carousel_arrow_navigation_follows_layout_direction() {
        let right = Key::Named(NamedKey::ArrowRight);
        let left = Key::Named(NamedKey::ArrowLeft);
        assert_eq!(
            carousel_key_index(&right, 2, 5, LayoutDirection::Ltr),
            Some(3)
        );
        assert_eq!(
            carousel_key_index(&left, 2, 5, LayoutDirection::Rtl),
            Some(3)
        );
    }

    #[test]
    fn carousel_wheel_uses_dominant_axis_and_mirrors_rtl_horizontal_input() {
        assert_eq!(carousel_wheel_delta(1.0, 40.0, LayoutDirection::Ltr), 40.0);
        assert_eq!(carousel_wheel_delta(40.0, 1.0, LayoutDirection::Ltr), 40.0);
        assert_eq!(carousel_wheel_delta(40.0, 1.0, LayoutDirection::Rtl), -40.0);
    }

    #[test]
    fn carousel_boundary_navigation_does_not_repeat_selection() {
        let left = Key::Named(NamedKey::ArrowLeft);
        let right = Key::Named(NamedKey::ArrowRight);
        let home = Key::Named(NamedKey::Home);
        let end = Key::Named(NamedKey::End);
        assert_eq!(carousel_key_index(&left, 0, 5, LayoutDirection::Ltr), None);
        assert_eq!(carousel_key_index(&right, 4, 5, LayoutDirection::Ltr), None);
        assert_eq!(carousel_key_index(&home, 0, 5, LayoutDirection::Ltr), None);
        assert_eq!(carousel_key_index(&end, 4, 5, LayoutDirection::Ltr), None);
    }

    #[test]
    fn empty_carousel_keyboard_navigation_emits_no_index() {
        let end = Key::Named(NamedKey::End);
        assert_eq!(carousel_key_index(&end, 0, 0, LayoutDirection::Ltr), None);
    }

    #[test]
    fn foreign_window_events_are_discarded_after_active_window_registration() {
        let provisional_window_id = 41_u64;
        let active_window_id = 73_u64;

        assert_eq!(
            classify_window_event(Some(&active_window_id), &active_window_id),
            WindowEventDestination::ActiveWindow
        );
        assert_eq!(
            classify_window_event(Some(&active_window_id), &provisional_window_id),
            WindowEventDestination::Discard
        );
        assert_eq!(
            classify_window_event(None, &provisional_window_id),
            WindowEventDestination::Discard
        );
    }

    #[test]
    fn sanitize_clipboard_text_strips_controls_and_ansi_sequences() {
        let raw = "hello\u{0000}\u{001B}[31mworld\u{001B}[0m\u{0008}!";
        assert_eq!(
            sanitize_clipboard_text(raw, false, InputLimits::default()).unwrap(),
            "helloworld!"
        );
    }

    #[test]
    fn sanitize_clipboard_text_strips_bidi_override_chars() {
        let raw = "safe \u{202E}spoof\u{202C} text\u{200F}";
        assert_eq!(
            sanitize_clipboard_text(raw, false, InputLimits::default()).unwrap(),
            "safe spoof text"
        );
    }

    #[test]
    fn sanitize_clipboard_text_preserves_newlines_only_for_multiline() {
        let raw = "a\r\nb\nc\td";
        assert_eq!(
            sanitize_clipboard_text(raw, true, InputLimits::default()).unwrap(),
            "a\nb\nc d"
        );
        assert_eq!(
            sanitize_clipboard_text(raw, false, InputKind::TextInput.limits()).unwrap(),
            "a b c d"
        );
    }

    #[test]
    fn sanitize_clipboard_text_collapses_only_crlf_line_endings() {
        let raw = "first\r\nsecond\n\rthird";

        assert_eq!(
            sanitize_clipboard_text(raw, true, InputLimits::default()).unwrap(),
            "first\nsecond\n\nthird"
        );
    }

    #[test]
    fn sanitize_input_text_applies_clipboard_policy_to_key_and_ime_commits() {
        let raw = "safe\u{202E}\u{001b}[31m\nvalue\u{0007}";

        assert_eq!(
            sanitize_input_text(raw, false, InputLimits::default()).unwrap(),
            "safe value"
        );
        assert_eq!(
            sanitize_input_text(raw, true, InputLimits::default()).unwrap(),
            "safe\nvalue"
        );
    }

    #[test]
    fn sensitive_state_blocks_copy_without_password_runtime_metadata() {
        let mut font_system = FontSystem::new();
        let mut state = InputWidgetState::new(&mut font_system);
        state.set_sensitive(true);

        assert!(input_copy_is_blocked::<()>(None, Some(&state)));
    }

    #[test]
    fn collect_toast_runtime_state_detects_timed_toasts_without_expiring_them() {
        let mut toast = ToastState::new(3000);
        toast.created_at = Instant::now() - Duration::from_millis(250);
        let widget_states = HashMap::from([(7, WidgetState::Toast(toast))]);

        let (expired, has_active_timed) = collect_toast_runtime_state(&widget_states);

        assert!(expired.is_empty());
        assert!(has_active_timed);
    }

    #[test]
    fn collect_toast_runtime_state_marks_expired_toasts() {
        let mut toast = ToastState::new(30);
        toast.created_at = Instant::now() - Duration::from_millis(60);
        let widget_states = HashMap::from([(9, WidgetState::Toast(toast))]);

        let (expired, has_active_timed) = collect_toast_runtime_state(&widget_states);

        assert_eq!(expired, vec![9]);
        assert!(!has_active_timed);
    }

    #[test]
    fn escape_dismissals_include_only_open_popovers_with_callbacks() {
        let mut open = PopoverState::default();
        open.set_open(true);
        let states = HashMap::from([
            (
                5,
                WidgetState::Popover(PopoverState {
                    is_open: true,
                    ..PopoverState::default()
                }),
            ),
            (7, WidgetState::Popover(open)),
            (9, WidgetState::Popover(PopoverState::default())),
        ]);
        let callbacks = HashMap::from([
            (5, "close first"),
            (7, "close active"),
            (9, "close inactive"),
        ]);

        assert_eq!(
            collect_open_popover_dismissals(&states, &callbacks),
            vec!["close first", "close active"]
        );
    }
}
