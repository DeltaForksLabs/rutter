// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

// ============================================================
// Rutter Framework — engine/mod.rs
// ============================================================

mod breadcrumb_runtime;
pub mod cursor;
mod drawer_runtime;
mod dropdown_menu_runtime;
pub mod gpu;
pub(crate) mod grid_geometry;
mod menubar_runtime;
pub mod multi_runner;
pub mod run_error;
pub mod runner;
mod scroll_runtime;
mod table_runtime;
#[cfg(test)]
mod test_surface;
#[cfg(test)]
mod virtual_grid_profile;
mod virtual_selection;
pub mod widget_state;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use arboard::Clipboard;
use cosmic_text::{FontSystem, SwashCache};
use skia_safe::{Canvas, Color as SkiaColor, Font, Point};
use taffy::{
    Direction,
    prelude::{NodeId, Style, TaffyTree},
};
use winit::{
    dpi::PhysicalSize,
    event::{Modifiers, WindowEvent},
    window::{Window, WindowAttributes},
};
use zeroize::Zeroizing;

#[cfg(test)]
#[path = "../widgets/dynamic_island/focus_tests.rs"]
mod dynamic_island_focus_tests;

use self::cursor::CursorBlink;
use self::dropdown_menu_runtime::{DropdownMenuItemRuntime, DropdownMenuRuntime};
use self::gpu::{
    BackendType, GraphicsBackend, GraphicsError, create_best_backend, create_required_backend,
};
use self::run_error::RutterRunError;
use self::table_runtime::{TableAccessibilityTarget, TableRuntime};
use self::virtual_selection::{VirtualMultiSelectionLayout, VirtualMultiSelectionState};
use self::widget_state::{
    AnimState, ContextMenuState, ModalState, PopoverState, ScrollState, SearchState, SelectState,
    SliderState, TabState, ToastState, VirtualGridState, VirtualListState, WidgetState,
};
use crate::accessibility::{
    AccessibilityActionInbox, AccessibilityInputs, IgnoredDeactivationHandler,
    LazyActivationHandler,
};
use crate::app::{AppLogic, SurfaceConfig};
use crate::i18n::LayoutDirection;
use crate::input_limits::{InputKind, InputLimitError, InputLimits};
use crate::layout::{
    RutterContext, SyncedLayoutTree, compute_layout, sync_taffy_tree_with_direction,
};
use crate::pointer::{ActiveDragBadge, DragBadge, PointerEvent};
use crate::render::hit_test::{
    collect_input_ids, collect_input_ids_at_path, collect_stateful_ids,
    collect_stateful_ids_at_path,
};
#[cfg(test)]
use crate::render::select_overlay::collector::collect_open_search_overlays;
use crate::render::text::TextBufferCache;
use crate::render::{ImageRenderCache, PaintFocus, draw_widgets_with_cache_and_custom_state};
use crate::theme::Theme;
use crate::widget::custom::{
    CustomWidgetState, collect_custom_widget_ids, collect_custom_widget_ids_at_path,
};
use crate::widget::id::{WidgetIdError, WidgetIdSnapshot, validate_widget_id_snapshot};
use crate::widget::{
    ChangeCallback, CounterConfig, DialogAction, KeyedVirtualItems, VirtualSelectionWith, Widget,
    pop_interactive_virtual_item_path, push_interactive_virtual_item_path,
    resolve_search_suggestion_id, resolve_table_cell_id, resolve_table_header_id,
    resolve_table_row_id,
};
use crate::widgets::carousel::geometry::carousel_item_frames;
use crate::widgets::carousel::{CarouselConfig, CarouselState};
use crate::widgets::search::{
    SEARCH_BAR_LEADING_TEXT_INSET, SearchMatch, SearchMatcher, filter_ranked,
};
use crate::widgets::table::{
    TableModel, TableOptions, TableState, allocate_column_widths, calculate_viewport,
    minimum_content_width,
};
use crate::widgets::table_of_contents::{
    TableOfContentsLayoutNodes, collect_entries, entry_offset_y, layout_nodes,
};

#[derive(Debug, Clone)]
enum ToastRuntimeUpdate {
    Rich {
        id: u64,
        duration_ms: u32,
        task: Option<(crate::ToastPromise, crate::ToastPhase)>,
    },
    EnsureVisible {
        id: u64,
        duration_ms: u32,
    },
    Dismiss {
        id: u64,
    },
}

const SMOOTH_SCROLL_DURATION: std::time::Duration = std::time::Duration::from_millis(250);

#[derive(Debug, Clone, Copy)]
struct SmoothScrollAnimation {
    start_offset: f32,
    target_offset: f32,
    started_at: Instant,
}

fn finite_scroll_offset(offset: f32) -> f32 {
    if offset.is_finite() {
        return offset;
    }
    0.0
}

fn smooth_scroll_progress(now: Instant, started_at: Instant) -> f32 {
    let elapsed = now
        .checked_duration_since(started_at)
        .unwrap_or_default()
        .as_secs_f32();
    (elapsed / SMOOTH_SCROLL_DURATION.as_secs_f32()).clamp(0.0, 1.0)
}

fn interpolate_scroll_offset(
    start_offset: f32,
    target_offset: f32,
    progress: f32,
    max_offset: f32,
) -> f32 {
    let eased = progress * progress * (3.0 - 2.0 * progress);
    (start_offset + (target_offset - start_offset) * eased).clamp(0.0, max_offset)
}

fn collect_toast_runtime_updates<Msg>(widget: &Widget<Msg>, out: &mut Vec<ToastRuntimeUpdate>) {
    let mut path = Vec::new();
    collect_toast_runtime_updates_impl(widget, out, &mut path);
}

fn contains_live_clock<Msg>(widget: &Widget<Msg>) -> bool {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::Clock { .. } => true,
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            children.iter().any(contains_live_clock)
        }
        _ => contains_live_clock_child(widget),
    }
}

fn contains_live_clock_child<Msg>(widget: &Widget<Msg>) -> bool {
    match widget.without_direction_provider() {
        Widget::Disabled { child } => contains_live_clock(child),
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::ButtonContent { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. } => contains_live_clock(child),
        Widget::Accordion {
            expanded, child, ..
        } => *expanded && contains_live_clock(child),
        Widget::Modal { visible, child, .. } | Widget::Dialog { visible, child, .. } => {
            *visible && contains_live_clock(child)
        }
        Widget::Drawer { open, child, .. } => *open && contains_live_clock(child),
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => contains_live_clock(anchor) || (*open && contains_live_clock(content)),
        _ => false,
    }
}

pub(crate) fn validate_runtime_reconstruction<Msg>(
    expected: Option<&WidgetIdSnapshot>,
    widget: &Widget<'_, Msg>,
) -> Result<(), WidgetIdError> {
    let rebuilt = validate_widget_id_snapshot(widget)?;
    match expected {
        Some(snapshot) => snapshot.validate_reconstruction(&rebuilt),
        None => Ok(()),
    }
}

fn collect_toast_runtime_updates_impl<Msg>(
    widget: &Widget<Msg>,
    out: &mut Vec<ToastRuntimeUpdate>,
    path: &mut Vec<usize>,
) {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::Disabled { child } => collect_toast_runtime_updates_impl(child, out, path),
        Widget::ToastWith { spec, .. } => {
            let id = widget.resolved_id(path).unwrap();
            if spec.visible {
                out.push(ToastRuntimeUpdate::Rich {
                    id,
                    duration_ms: spec.duration_ms(),
                    task: spec.task.clone(),
                });
            } else {
                out.push(ToastRuntimeUpdate::Dismiss { id });
            }
        }
        Widget::Toast {
            visible,
            duration_ms,
            ..
        } => {
            let resolved_id = widget.resolved_id(path).unwrap();
            if *visible {
                out.push(ToastRuntimeUpdate::EnsureVisible {
                    id: resolved_id,
                    duration_ms: *duration_ms,
                });
            } else {
                out.push(ToastRuntimeUpdate::Dismiss { id: resolved_id });
            }
        }
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                collect_toast_runtime_updates_impl(child, out, path);
                path.pop();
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
        | Widget::Accordion { child, .. }
        | Widget::Modal { child, .. }
        | Widget::Drawer {
            open: true, child, ..
        }
        | Widget::Dialog { child, .. } => {
            path.push(0);
            collect_toast_runtime_updates_impl(child, out, path);
            path.pop();
        }
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            path.push(0);
            collect_toast_runtime_updates_impl(anchor, out, path);
            path.pop();
            if *open {
                path.push(1);
                collect_toast_runtime_updates_impl(content, out, path);
                path.pop();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
fn collect_focus_order<Msg>(widget: &Widget<Msg>, out: &mut Vec<u64>) -> bool {
    collect_focus_order_with_drawer(widget, out, &mut None)
}

fn collect_focus_order_with_drawer<Msg>(
    widget: &Widget<Msg>,
    out: &mut Vec<u64>,
    drawer_scope: &mut Option<u64>,
) -> bool {
    let mut path = Vec::new();
    if collect_overlay_focus_scope(widget, out, &mut path, drawer_scope) {
        return true;
    }
    collect_focus_order_impl(widget, out, &mut path);
    false
}

pub(crate) fn has_overlay_focus_scope<Msg>(widget: &Widget<'_, Msg>) -> bool {
    collect_overlay_focus_scope(widget, &mut Vec::new(), &mut Vec::new(), &mut None)
}

fn collect_overlay_focus_scope<Msg>(
    widget: &Widget<Msg>,
    out: &mut Vec<u64>,
    path: &mut Vec<usize>,
    drawer_scope: &mut Option<u64>,
) -> bool {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::Disabled { .. } => false,
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate().rev() {
                path.push(index);
                let found = collect_overlay_focus_scope(child, out, path, drawer_scope);
                path.pop();
                if found {
                    return true;
                }
            }
            false
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. } => {
            path.push(0);
            let found = collect_overlay_focus_scope(child, out, path, drawer_scope);
            path.pop();
            found
        }
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            if *open {
                path.push(1);
                let found = collect_overlay_focus_scope(content, out, path, drawer_scope);
                path.pop();
                if found {
                    return true;
                }
            }
            path.push(0);
            let found = collect_overlay_focus_scope(anchor, out, path, drawer_scope);
            path.pop();
            found
        }
        Widget::Accordion {
            expanded, child, ..
        } => {
            if !expanded {
                return false;
            }
            path.push(0);
            let found = collect_overlay_focus_scope(child, out, path, drawer_scope);
            path.pop();
            found
        }
        Widget::Drawer {
            open: true,
            child,
            options,
            ..
        } => {
            let id = widget.resolved_id(path).unwrap();
            path.push(0);
            let found = collect_overlay_focus_scope(child, out, path, drawer_scope);
            if !found && options.traps_focus() {
                collect_focus_order_impl(child, out, path);
                if out.is_empty() {
                    out.push(id);
                }
            }
            path.pop();
            if options.traps_focus() && drawer_scope.is_none() {
                *drawer_scope = Some(id);
            }
            found || options.traps_focus()
        }
        Widget::Modal { visible, child, .. } => {
            if !visible {
                return false;
            }
            let first_focus_index = out.len();
            path.push(0);
            let found = collect_overlay_focus_scope(child, out, path, drawer_scope);
            if !found {
                collect_focus_order_impl(child, out, path);
            }
            path.pop();
            if out.len() == first_focus_index {
                out.push(widget.resolved_id(path).unwrap());
            }
            true
        }
        Widget::Dialog { visible, .. } => {
            if !visible {
                return false;
            }
            let first_focus_index = out.len();
            if let Some(cancel_id) = widget.dialog_action_focus_id(path, DialogAction::Cancel) {
                out.push(cancel_id);
            }
            if let Some(confirm_id) = widget.dialog_action_focus_id(path, DialogAction::Confirm) {
                out.push(confirm_id);
            }
            if out.len() == first_focus_index {
                out.push(widget.resolved_id(path).unwrap());
            }
            true
        }
        _ => false,
    }
}

fn collect_focus_order_impl<Msg>(widget: &Widget<Msg>, out: &mut Vec<u64>, path: &mut Vec<usize>) {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::Badge { badge, .. } if badge.is_interactive() => {
            out.push(widget.keyboard_focus_id(path).unwrap());
        }
        Widget::Avatar {
            entries: Some(_), ..
        } => out.push(widget.keyboard_focus_id(path).unwrap()),
        Widget::Disabled { .. } => {}
        Widget::Breadcrumb { .. } | Widget::Menubar { .. } => {
            out.push(widget.resolved_id(path).unwrap())
        }
        Widget::Button { .. }
        | Widget::ButtonContent { .. }
        | Widget::Checkbox { .. }
        | Widget::CheckboxWith { .. }
        | Widget::Switch { .. }
        | Widget::SwitchWith { .. }
        | Widget::Radio { .. }
        | Widget::RadioWith { .. }
        | Widget::TextInput { .. }
        | Widget::TextInputWith { .. }
        | Widget::TextInputWithKbd { .. }
        | Widget::TextArea { .. }
        | Widget::TextAreaWith { .. }
        | Widget::SearchBar { .. }
        | Widget::SearchBarWith { .. }
        | Widget::ComboBox { .. }
        | Widget::ComboBoxWith { .. }
        | Widget::Slider { .. }
        | Widget::SliderWith { .. }
        | Widget::Counter { .. }
        | Widget::Select { .. }
        | Widget::SelectWith { .. }
        | Widget::DropdownMenu { .. }
        | Widget::CarouselView { .. }
        | Widget::CarouselViewWith { .. }
        | Widget::InteractiveCarouselViewWith { .. }
        | Widget::VirtualListWith { .. }
        | Widget::VirtualListContentWith { .. }
        | Widget::InteractiveVirtualListContentWith { .. }
        | Widget::VirtualGridWith { .. }
        | Widget::VirtualGridContentWith { .. }
        | Widget::InteractiveVirtualGridContentWith { .. }
        | Widget::InteractiveCarouselView { .. }
        | Widget::VirtualList { .. }
        | Widget::VirtualListContent { .. }
        | Widget::InteractiveVirtualListContent { .. }
        | Widget::VirtualListWithSelection { .. }
        | Widget::VirtualListContentWithSelection { .. }
        | Widget::VirtualGrid { .. } => out.push(widget.keyboard_focus_id(path).unwrap()),
        Widget::VirtualGridContent { .. }
        | Widget::InteractiveVirtualGridContent { .. }
        | Widget::VirtualGridWithSelection { .. }
        | Widget::VirtualGridContentWithSelection { .. } => {
            out.push(widget.keyboard_focus_id(path).unwrap())
        }
        Widget::FileTree { .. } => out.push(widget.resolved_id(path).unwrap()),
        Widget::Table { .. } if widget.table_is_interactive() => {
            out.push(widget.keyboard_focus_id(path).unwrap())
        }
        Widget::Custom { widget: custom, .. } if custom.interaction().supports_keyboard() => {
            out.push(widget.keyboard_focus_id(path).unwrap())
        }
        Widget::TabBar { .. } | Widget::TabBarWith { .. } | Widget::TabBarConfigured { .. } => {
            for (index, item) in widget.tab_bar_view().unwrap().items.iter().enumerate() {
                if !item.disabled
                    && let Some(focus_id) = widget.tab_focus_id(path, index)
                {
                    out.push(focus_id);
                }
            }
        }
        Widget::Accordion {
            expanded, child, ..
        } => {
            out.push(widget.keyboard_focus_id(path).unwrap());
            if *expanded {
                path.push(0);
                collect_focus_order_impl(child, out, path);
                path.pop();
            }
        }
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                collect_focus_order_impl(child, out, path);
                path.pop();
            }
        }
        Widget::TableOfContents { child, .. } => {
            collect_table_of_contents_focus_order(widget, child, out, path);
            path.push(0);
            collect_focus_order_impl(child, out, path);
            path.pop();
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::ScrollView { child, .. } => {
            path.push(0);
            collect_focus_order_impl(child, out, path);
            path.pop();
        }
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            path.push(0);
            collect_focus_order_impl(anchor, out, path);
            path.pop();
            if *open {
                path.push(1);
                collect_focus_order_impl(content, out, path);
                path.pop();
            }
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
            collect_focus_order_impl(child, out, path);
            path.pop();
        }
        _ => {}
    }
}

fn collect_table_of_contents_focus_order<Msg>(
    table: &Widget<Msg>,
    document: &Widget<Msg>,
    out: &mut Vec<u64>,
    path: &[usize],
) {
    if let Some(focus_id) = table.table_of_contents_accordion_focus_id(path) {
        out.push(focus_id);
    }
    if !table.table_of_contents_entries_visible() {
        return;
    }
    for index in 0..collect_entries(document).len() {
        if let Some(focus_id) = table.table_of_contents_entry_focus_id(path, index) {
            out.push(focus_id);
        }
    }
}

fn expand_breadcrumb_focus_order<Msg: Clone>(caches: &mut WidgetRuntimeCaches<Msg>) {
    caches.focus_order = caches
        .focus_order
        .iter()
        .flat_map(|id| {
            if let Some(bar) = caches.menubars.get(id) {
                return bar.active.into_iter().collect();
            }
            caches
                .breadcrumb_focus
                .get(id)
                .cloned()
                .unwrap_or_else(|| vec![*id])
        })
        .collect();
}

// Every owned model copy, including clones retained by the scratch cache, is
// wiped on drop. Redact all values so changing password mode cannot expose one.
#[derive(Clone)]
struct CachedInputModel(Zeroizing<String>);

impl CachedInputModel {
    fn new(value: &str) -> Self {
        Self(Zeroizing::new(value.to_owned()))
    }
}

impl std::ops::Deref for CachedInputModel {
    type Target = str;

    fn deref(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Debug for CachedInputModel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

#[derive(Debug, Clone)]
struct InputRuntime<Msg: Clone> {
    model_value: Option<CachedInputModel>,
    on_change: crate::ChangeCallback<String, Msg>,
    on_submit: Option<Msg>,
    is_password: bool,
    is_multiline: bool,
    leading_text_inset: f32,
    visible_w: f32,
    visible_h: f32,
    limits: InputLimits,
}

impl<Msg: Clone> InputRuntime<Msg> {
    fn presentation(&self) -> InputBufferMetadata<'_> {
        InputBufferMetadata {
            model_value: self.model_value.as_deref(),
            is_password: self.is_password,
            is_multiline: self.is_multiline,
            visible_w: self.visible_w,
            visible_h: self.visible_h,
            limits: self.limits,
        }
    }

    #[cfg(test)]
    fn sync_model_value(
        &self,
        state: &mut crate::input_state::InputWidgetState,
        font_system: &mut FontSystem,
    ) -> Result<bool, InputLimitError> {
        self.presentation().sync_model_value(state, font_system)
    }
}

// Disabled fields publish text and geometry only; no application callbacks are
// retained here and event routing continues to consult only `inputs`.
#[derive(Debug)]
struct DisabledInputPresentation {
    model_value: CachedInputModel,
    is_password: bool,
    visible_w: f32,
    visible_h: f32,
    limits: InputLimits,
}

impl DisabledInputPresentation {
    fn presentation(&self) -> InputBufferMetadata<'_> {
        InputBufferMetadata {
            model_value: Some(&self.model_value),
            is_password: self.is_password,
            is_multiline: false,
            visible_w: self.visible_w,
            visible_h: self.visible_h,
            limits: self.limits,
        }
    }
}

struct InputBufferMetadata<'a> {
    model_value: Option<&'a str>,
    is_password: bool,
    is_multiline: bool,
    visible_w: f32,
    visible_h: f32,
    limits: InputLimits,
}

impl InputBufferMetadata<'_> {
    fn sync_model_value(
        &self,
        state: &mut crate::input_state::InputWidgetState,
        font_system: &mut FontSystem,
    ) -> Result<bool, InputLimitError> {
        state.set_limits(self.limits);
        state.set_sensitive(self.is_password);
        let Some(value) = self.model_value else {
            return Ok(false);
        };
        // text() allocates; wipe the comparison copy even for a retained editor
        // whose sensitivity predates this widget publication.
        if Zeroizing::new(state.text()).as_str() == value {
            return Ok(false);
        }
        // try_set_text validates atomically and clears editor selection only
        // on replacement. The engine retains IME commits, not preedit state.
        // Echoes never reach the replacement path.
        if !state.try_set_text(font_system, value)? {
            return Ok(false);
        }
        // External replacements begin a new history, so Undo cannot resurrect
        // text from an earlier model value. Snapshot respects password/budgets.
        state.undo.clear_secure();
        state.snapshot();
        state.scroll_x = 0.0;
        state.scroll_y = 0.0;
        Ok(true)
    }
}

#[derive(Debug, Clone)]
struct SliderRuntime<Msg> {
    on_change: crate::ChangeCallback<f32, Msg>,
    generation: u64,
    value: f32,
    min: f32,
    max: f32,
    step: f32,
}

#[derive(Debug, Clone)]
struct CounterRuntime<Msg, T = i64> {
    value: T,
    min: T,
    max: T,
    step: T,
    on_change: crate::ChangeCallback<T, Msg>,
}

impl<T, Msg> From<crate::CounterParameters<T, Msg>> for CounterRuntime<Msg, T> {
    fn from(parameters: crate::CounterParameters<T, Msg>) -> Self {
        Self {
            value: parameters.value,
            min: parameters.min,
            max: parameters.max,
            step: parameters.step,
            on_change: crate::ChangeCallback::from_function(parameters.on_change),
        }
    }
}

impl<T, Msg> From<crate::CapturedCounterParameters<T, Msg>> for CounterRuntime<Msg, T> {
    fn from(parameters: crate::CapturedCounterParameters<T, Msg>) -> Self {
        Self {
            value: parameters.value,
            min: parameters.min,
            max: parameters.max,
            step: parameters.step,
            on_change: parameters.on_change,
        }
    }
}

#[derive(Clone, Debug)]
struct CounterRuntimeEntry<Msg> {
    config: CounterConfig<Msg>,
    generation: u64,
}

#[derive(Debug, Clone)]
struct ToggleRuntime<Msg> {
    on_change: crate::ChangeCallback<bool, Msg>,
    checked: bool,
}

#[derive(Debug, Clone)]
struct SelectRuntime<Msg> {
    on_change: crate::ChangeCallback<usize, Msg>,
    selected_index: usize,
    option_count: usize,
}

/// Shared per-frame suggestion state for SearchBar and editable ComboBox.
/// ComboBox policy keeps all matches and allows empty-query browsing; SearchBar
/// retains its nonempty-query and result-limit behavior.
///
/// `results` is recomputed during runtime-metadata sync from the field's
/// current text so keyboard navigation follows the same deterministic ranking
/// used by the overlay collector.
#[derive(Debug, Clone)]
struct SearchRuntime<Msg> {
    combo_box: bool,
    // Captured from live overlay collection, independently of its current rows.
    // Controlled model reconciliation can replace the ranked source afterward.
    popup_exposed: bool,
    on_select: Option<crate::ChangeCallback<usize, Msg>>,
    max_results: usize,
    items: Vec<String>,
    matcher: SearchMatcher,
    results: Vec<SearchMatch>,
}

impl<Msg> SearchRuntime<Msg> {
    fn new(suggestions: &crate::SearchSuggestionsWith<'_, Msg>, query: &str) -> Self {
        let mut runtime = Self {
            combo_box: false,
            popup_exposed: false,
            on_select: suggestions.on_select.clone(),
            max_results: suggestions.max_results,
            items: suggestions
                .items
                .iter()
                .map(|item| (*item).to_owned())
                .collect(),
            matcher: suggestions.matcher,
            results: Vec::new(),
        };
        runtime.refresh_results(query);
        runtime
    }

    fn refresh_results(&mut self, query: &str) {
        let item_refs: Vec<&str> = self.items.iter().map(String::as_str).collect();
        self.results = if query.trim().is_empty() && !self.combo_box {
            Vec::new()
        } else {
            filter_ranked(
                &item_refs,
                query,
                self.matcher,
                if self.combo_box {
                    usize::MAX
                } else {
                    self.max_results
                },
            )
        };
    }
}

fn normalize_search_hover(
    widget_states: &mut HashMap<u64, WidgetState>,
    search_id: u64,
    result_count: usize,
) {
    let Some(state) = widget_states
        .get_mut(&search_id)
        .and_then(WidgetState::as_search_mut)
    else {
        return;
    };
    if state.hovered_option.is_some_and(|row| row >= result_count) {
        state.hovered_option = None;
    }
}

#[derive(Debug, Clone)]
struct TabRuntime<Msg> {
    on_change: crate::ChangeCallback<usize, Msg>,
    tab_count: usize,
    focus_ids: Vec<u64>,
    disabled: Vec<bool>,
    orientation: crate::TabOrientation,
}

#[derive(Debug, Clone)]
struct TabFocusRuntime {
    parent_id: u64,
    index: usize,
}

#[derive(Debug, Clone, Copy)]
struct TableOfContentsEntryRuntime {
    parent_id: u64,
    target_y: f32,
}

#[derive(Debug, Clone)]
struct VListRuntime<Msg> {
    on_select: ChangeCallback<usize, Msg>,
    item_height: f32,
    item_count: usize,
}

#[derive(Debug, Clone)]
struct VGridRuntime<Msg> {
    on_select: ChangeCallback<usize, Msg>,
    columns: usize,
    item_height: f32,
    item_count: usize,
    geometry: grid_geometry::GridGeometry,
    keyed: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct VirtualMultiSelectionRuntime<Msg> {
    pub(crate) on_change: ChangeCallback<Vec<usize>, Msg>,
    pub(crate) on_activate: Option<ChangeCallback<usize, Msg>>,
    pub(crate) item_count: usize,
    pub(crate) item_height: f32,
    pub(crate) layout: VirtualMultiSelectionLayout,
    pub(crate) geometry: Option<Rc<grid_geometry::GridGeometry>>,
}

pub(crate) const VIRTUAL_ACTIVATE_ACTION_ID: i32 = 1;

type VirtualMultiCallbacks<'a, Msg> = (
    &'a [usize],
    ChangeCallback<Vec<usize>, Msg>,
    Option<ChangeCallback<usize, Msg>>,
);

fn virtual_multi_callbacks<Msg>(
    selection: VirtualSelectionWith<'_, Msg>,
) -> VirtualMultiCallbacks<'_, Msg> {
    match selection {
        VirtualSelectionWith::Multiple {
            selected,
            on_change,
        } => (selected, on_change, None),
        VirtualSelectionWith::MultipleWithActivation {
            selected,
            on_change,
            on_activate,
        } => (selected, on_change, Some(on_activate)),
        VirtualSelectionWith::Single(_) => unreachable!("expected a multiple selection policy"),
    }
}

#[derive(Debug, Clone)]
struct CarouselRuntime<Msg> {
    on_select: ChangeCallback<usize, Msg>,
    item_count: usize,
    config: CarouselConfig,
}

pub(crate) struct PointerRegionRuntime<Msg> {
    pub(crate) on_pointer: ChangeCallback<PointerEvent, Msg>,
    pub(crate) on_hover: Option<ChangeCallback<bool, Msg>>,
    pub(crate) capture_on_press: bool,
    pub(crate) drag_source: Option<crate::DragSourceWith<Msg>>,
    pub(crate) drop_target: Option<crate::DropTargetWith<Msg>>,
    pub(crate) drag_badge: Option<DragBadge>,
}

impl<Msg> Clone for PointerRegionRuntime<Msg> {
    fn clone(&self) -> Self {
        Self {
            on_pointer: self.on_pointer.clone(),
            on_hover: self.on_hover.clone(),
            capture_on_press: self.capture_on_press,
            drag_source: self.drag_source.clone(),
            drop_target: self.drop_target.clone(),
            drag_badge: self.drag_badge.clone(),
        }
    }
}

impl<Msg> std::fmt::Debug for PointerRegionRuntime<Msg> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PointerRegionRuntime")
    }
}

#[derive(Debug, Clone)]
struct FileTreeRuntime<Msg> {
    model: crate::FileTreeModel,
    on_event: crate::ChangeCallback<crate::FileTreeEvent, Msg>,
}

#[derive(Debug)]
struct WidgetRuntimeCaches<Msg: Clone> {
    rtl_controls: HashSet<u64>,
    disabled_scrolls: HashSet<u64>,
    viewport_geometry: scroll_runtime::ViewportGeometry,
    drawers: HashMap<u64, drawer_runtime::DrawerRuntime<Msg>>,
    drawer_focus_scope: Option<u64>,
    drawer_return_focus: Option<u64>,
    input_order: Vec<u64>,
    focus_order: Vec<u64>,
    breadcrumb_focus: HashMap<u64, Vec<u64>>,
    breadcrumb_owners: HashMap<u64, breadcrumb_runtime::BreadcrumbRuntime>,
    breadcrumb_links: HashSet<u64>,
    menubars: HashMap<u64, menubar_runtime::MenubarRuntime>,
    menubar_triggers: HashMap<u64, u64>,
    inputs: HashMap<u64, InputRuntime<Msg>>,
    disabled_input_presentations: HashMap<u64, DisabledInputPresentation>,
    buttons: HashMap<u64, Msg>,
    checkboxes: HashMap<u64, ToggleRuntime<Msg>>,
    switches: HashMap<u64, ToggleRuntime<Msg>>,
    radios: HashMap<u64, crate::ChangeCallback<(), Msg>>,
    accordions: HashMap<u64, Msg>,
    sliders: HashMap<u64, SliderRuntime<Msg>>,
    counters: HashMap<u64, CounterRuntimeEntry<Msg>>,
    selects: HashMap<u64, SelectRuntime<Msg>>,
    searches: HashMap<u64, SearchRuntime<Msg>>,
    dropdown_menus: HashMap<u64, DropdownMenuRuntime<Msg>>,
    dropdown_menu_items: HashMap<u64, DropdownMenuItemRuntime>,
    visible_dropdown_menus: HashSet<u64>,
    visible_dropdown_triggers: HashSet<u64>,
    visible_context_menu_owners: HashSet<u64>,
    visible_search_suggestion_ids: HashSet<u64>,
    tabs: HashMap<u64, TabRuntime<Msg>>,
    tab_items: HashMap<u64, TabFocusRuntime>,
    table_of_contents_entries: HashMap<u64, TableOfContentsEntryRuntime>,
    carousels: HashMap<u64, CarouselRuntime<Msg>>,
    vlists: HashMap<u64, VListRuntime<Msg>>,
    vgrids: HashMap<u64, VGridRuntime<Msg>>,
    tables: HashMap<u64, TableRuntime<Msg>>,
    table_targets: HashMap<u64, TableAccessibilityTarget>,
    file_trees: HashMap<u64, FileTreeRuntime<Msg>>,
    file_tree_targets: HashMap<u64, (u64, crate::FileTreeKey)>,
    virtual_multi_selections: HashMap<u64, VirtualMultiSelectionRuntime<Msg>>,
    toast_dismiss: HashMap<u64, Msg>,
    toast_actions: HashMap<u64, Msg>,
    toast_frames: Vec<crate::render::toast::ToastFrame>,
    popover_dismiss: HashMap<u64, Msg>,
    pub(crate) pointer_regions: HashMap<u64, PointerRegionRuntime<Msg>>,
}

struct RuntimeMetadataTraversal {
    node: Option<NodeId>,
    abs: Point,
    spacing: f32,
    disabled: bool,
    direction: LayoutDirection,
}

#[derive(Clone, Copy)]
struct RuntimeMetadataSources<'a> {
    input_states: &'a HashMap<u64, crate::input_state::InputWidgetState>,
    taffy: &'a TaffyTree<RutterContext>,
    renderer: &'a crate::render::RichTextRenderer,
}

impl<Msg: Clone> Default for WidgetRuntimeCaches<Msg> {
    fn default() -> Self {
        Self {
            rtl_controls: HashSet::new(),
            disabled_scrolls: HashSet::new(),
            viewport_geometry: scroll_runtime::ViewportGeometry::default(),
            drawers: HashMap::new(),
            drawer_focus_scope: None,
            drawer_return_focus: None,
            input_order: Vec::new(),
            focus_order: Vec::new(),
            breadcrumb_focus: HashMap::new(),
            breadcrumb_owners: HashMap::new(),
            breadcrumb_links: HashSet::new(),
            menubars: HashMap::new(),
            menubar_triggers: HashMap::new(),
            inputs: HashMap::new(),
            disabled_input_presentations: HashMap::new(),
            buttons: HashMap::new(),
            checkboxes: HashMap::new(),
            switches: HashMap::new(),
            radios: HashMap::new(),
            accordions: HashMap::new(),
            sliders: HashMap::new(),
            counters: HashMap::new(),
            selects: HashMap::new(),
            searches: HashMap::new(),
            dropdown_menus: HashMap::new(),
            dropdown_menu_items: HashMap::new(),
            visible_dropdown_menus: HashSet::new(),
            visible_dropdown_triggers: HashSet::new(),
            visible_context_menu_owners: HashSet::new(),
            visible_search_suggestion_ids: HashSet::new(),
            tabs: HashMap::new(),
            tab_items: HashMap::new(),
            table_of_contents_entries: HashMap::new(),
            carousels: HashMap::new(),
            vlists: HashMap::new(),
            vgrids: HashMap::new(),
            tables: HashMap::new(),
            table_targets: HashMap::new(),
            file_trees: HashMap::new(),
            file_tree_targets: HashMap::new(),
            virtual_multi_selections: HashMap::new(),
            toast_dismiss: HashMap::new(),
            toast_actions: HashMap::new(),
            toast_frames: Vec::new(),
            popover_dismiss: HashMap::new(),
            pointer_regions: HashMap::new(),
        }
    }
}

impl<Msg: Clone> WidgetRuntimeCaches<Msg> {
    fn reconcile_control_generations(&mut self, previous: &Self, generation: u64) {
        for (id, drawer) in &mut self.drawers {
            drawer.generation = previous
                .drawers
                .get(id)
                .filter(|old| drawer.options() == old.options())
                .map_or(generation, |old| old.generation);
        }
        for (id, slider) in &mut self.sliders {
            slider.generation = previous
                .sliders
                .get(id)
                .map_or(generation, |old| old.generation);
        }
        for (id, counter) in &mut self.counters {
            counter.generation = previous
                .counters
                .get(id)
                .filter(|old| old.config.is_float() == counter.config.is_float())
                .map_or(generation, |old| old.generation);
        }
    }

    fn clear(&mut self) {
        self.rtl_controls.clear();
        self.disabled_scrolls.clear();
        self.viewport_geometry = scroll_runtime::ViewportGeometry::default();
        self.drawers.clear();
        self.drawer_focus_scope = None;
        self.drawer_return_focus = None;
        self.input_order.clear();
        self.focus_order.clear();
        self.breadcrumb_focus.clear();
        self.breadcrumb_owners.clear();
        self.breadcrumb_links.clear();
        self.menubars.clear();
        self.menubar_triggers.clear();
        self.inputs.clear();
        self.disabled_input_presentations.clear();
        self.buttons.clear();
        self.checkboxes.clear();
        self.switches.clear();
        self.radios.clear();
        self.accordions.clear();
        self.sliders.clear();
        self.counters.clear();
        self.selects.clear();
        self.searches.clear();
        self.dropdown_menus.clear();
        self.dropdown_menu_items.clear();
        self.visible_dropdown_menus.clear();
        self.visible_dropdown_triggers.clear();
        self.visible_context_menu_owners.clear();
        self.visible_search_suggestion_ids.clear();
        self.tabs.clear();
        self.tab_items.clear();
        self.table_of_contents_entries.clear();
        self.carousels.clear();
        self.vlists.clear();
        self.vgrids.clear();
        self.tables.clear();
        self.table_targets.clear();
        self.file_trees.clear();
        self.file_tree_targets.clear();
        self.virtual_multi_selections.clear();
        self.toast_dismiss.clear();
        self.toast_actions.clear();
        self.toast_frames.clear();
        self.popover_dismiss.clear();
        self.pointer_regions.clear();
    }
}

fn sync_menu_visibility<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    visibility: crate::render::select_overlay::collector::MenuVisibility<'_>,
) {
    caches.visible_dropdown_triggers = visibility
        .triggers
        .into_iter()
        .map(|trigger| trigger.id)
        .collect();
    caches.visible_dropdown_menus = visibility
        .dropdowns
        .into_iter()
        .map(|overlay| overlay.id)
        .collect();
    caches
        .viewport_geometry
        .menubar_controls
        .retain(|id, _| visibility.menubar_controls.contains(id));
}

fn runtime_focus_is_live<Msg: Clone>(caches: &WidgetRuntimeCaches<Msg>, id: u64) -> bool {
    if caches.drawer_focus_scope == Some(id) {
        return true;
    }
    // Pointer overflow scrolling may hide the roving trigger locally. Keep its
    // keyboard position; the next focus/navigation action reveals it. This local
    // exception does not retain focus after an ancestor clips out the whole bar.
    if caches
        .menubar_triggers
        .get(&id)
        .is_some_and(|owner| caches.viewport_geometry.visible_menubars.contains(owner))
        && caches.focus_order.contains(&id)
    {
        return true;
    }
    if caches.dropdown_menus.contains_key(&id) {
        return caches.visible_dropdown_triggers.contains(&id);
    }
    if caches.focus_order.contains(&id) {
        return true;
    }
    caches
        .dropdown_menu_items
        .get(&id)
        .is_some_and(|item| caches.visible_dropdown_menus.contains(&item.parent_id))
}

fn close_inactive_selects<Msg: Clone>(
    caches: &WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
) {
    for (id, state) in states {
        if !caches.selects.contains_key(id)
            && let Some(select) = state.as_select_mut()
        {
            select.is_open = false;
            select.hovered_option = None;
        }
    }
}

fn close_suppressed_dropdowns(
    states: &mut HashMap<u64, WidgetState>,
    visible_dropdowns: &HashSet<u64>,
) -> HashSet<u64> {
    let mut closed = HashSet::new();
    for (id, state) in states {
        if visible_dropdowns.contains(id) {
            continue;
        }
        if let Some(menu) = state.as_dropdown_menu_mut().filter(|menu| menu.is_open()) {
            menu.close();
            closed.insert(*id);
        }
    }
    closed
}

fn close_changed_dropdown_topologies<Msg: Clone>(
    current: &WidgetRuntimeCaches<Msg>,
    next: &WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
) -> HashSet<u64> {
    let changed = current
        .dropdown_menus
        .iter()
        .filter_map(|(id, runtime)| {
            next.dropdown_menus
                .get(id)
                .is_some_and(|next| !runtime.has_same_topology(next))
                .then_some(*id)
        })
        .collect::<HashSet<_>>();
    for id in &changed {
        if let Some(menu) = states
            .get_mut(id)
            .and_then(WidgetState::as_context_menu_mut)
        {
            menu.close();
            continue;
        }
        if let Some(menu) = states
            .get_mut(id)
            .and_then(WidgetState::as_dropdown_menu_mut)
        {
            menu.close();
        }
    }
    changed
}

fn reconcile_context_menu_owners<Msg: Clone>(
    caches: &WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
) {
    for (id, state) in states {
        let Some(menu) = state.as_context_menu_mut().filter(|menu| menu.is_open) else {
            continue;
        };
        let runtime = caches.dropdown_menus.get(id);
        if !caches.visible_context_menu_owners.contains(id) || runtime.is_none() {
            menu.close();
        } else if !menu.navigation.is_open() {
            // Preserve the public is_open flag as an independent way to open
            // a flat context menu, while initializing recursive navigation.
            let first = runtime
                .and_then(|runtime| runtime.first_root_path())
                .and_then(|path| path.first().copied());
            menu.navigation.open_at_index(first);
        }
    }
}

fn focused_changed_dropdown<Msg: Clone>(
    caches: &WidgetRuntimeCaches<Msg>,
    focused_id: Option<u64>,
    changed: &HashSet<u64>,
) -> Option<u64> {
    let item = caches.dropdown_menu_items.get(&focused_id?)?;
    changed.contains(&item.parent_id).then_some(item.parent_id)
}

fn focus_belongs_to_dropdowns<Msg: Clone>(
    caches: &WidgetRuntimeCaches<Msg>,
    focused_id: Option<u64>,
    dropdown_ids: &HashSet<u64>,
) -> bool {
    let Some(focused_id) = focused_id else {
        return false;
    };
    if caches.dropdown_menus.contains_key(&focused_id) {
        return dropdown_ids.contains(&focused_id);
    }
    caches
        .dropdown_menu_items
        .get(&focused_id)
        .is_some_and(|item| dropdown_ids.contains(&item.parent_id))
}

fn first_live_focus_id<Msg: Clone>(caches: &WidgetRuntimeCaches<Msg>) -> Option<u64> {
    caches
        .focus_order
        .iter()
        .copied()
        .find(|id| {
            runtime_focus_is_live(caches, *id)
                && (caches.drawer_focus_scope.is_none()
                    || !caches.viewport_geometry.hidden_focus.contains(id))
        })
        .or(caches.drawer_focus_scope)
}

fn insert_runtime_entry<V>(
    entries: &mut HashMap<u64, V>,
    id: u64,
    value: V,
    cache: &'static str,
) -> Result<(), WidgetIdError> {
    match entries.entry(id) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(value);
            Ok(())
        }
        std::collections::hash_map::Entry::Occupied(_) => {
            Err(WidgetIdError::RuntimeOverride { value: id, cache })
        }
    }
}

fn widget_state_matches_seed(state: &WidgetState, kind: &str) -> bool {
    matches!(
        (state, kind),
        (WidgetState::Slider(_), "slider")
            | (WidgetState::Scroll(_), "scroll" | "tab_viewport")
            | (WidgetState::Select(_), "select")
            | (WidgetState::Search(_), "search")
            | (WidgetState::Search(_), "combo_box")
            | (WidgetState::DropdownMenu(_), "dropdown_menu")
            | (WidgetState::Menubar(_), "menubar")
            | (WidgetState::Anim(_), "anim")
            | (WidgetState::Tab(_), "tab")
            | (WidgetState::Modal(_), "modal")
            | (WidgetState::Toast(_), "toast")
            | (WidgetState::ContextMenu(_), "context_menu")
            | (WidgetState::Popover(_), "popover")
            | (WidgetState::Carousel(_), "carousel")
            | (WidgetState::VList(_), "vlist")
            | (WidgetState::VGrid(_), "vgrid")
            | (WidgetState::Table(_), "table")
            | (WidgetState::FileTree(_), "file_tree")
    )
}

fn validate_existing_widget_states(
    states: &HashMap<u64, WidgetState>,
    seeds: &[(u64, &'static str)],
) -> Result<(), WidgetIdError> {
    for (id, kind) in seeds {
        if states
            .get(id)
            .is_some_and(|state| !widget_state_matches_seed(state, kind))
        {
            return Err(WidgetIdError::RuntimeOverride {
                value: *id,
                cache: "widget states",
            });
        }
    }
    Ok(())
}

fn reconcile_custom_widget_states(
    states: &mut HashMap<u64, CustomWidgetState>,
    live_ids: &HashSet<u64>,
) {
    states.retain(|id, _| live_ids.contains(id));
    for id in live_ids {
        states.entry(*id).or_default();
    }
}

fn sync_virtual_list_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    widget: &Widget<Msg>,
    layout: Option<&taffy::tree::Layout>,
    path: &[usize],
    runtime: VListRuntime<Msg>,
) -> Result<(), WidgetIdError> {
    let resolved_id = widget.resolved_id(path).unwrap();
    insert_runtime_entry(&mut caches.vlists, resolved_id, runtime, "virtual lists")?;
    sync_virtual_list_viewport(states, resolved_id, layout);
    Ok(())
}

fn sync_carousel_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    widget: &Widget<Msg>,
    layout: Option<&taffy::tree::Layout>,
    path: &[usize],
    runtime: CarouselRuntime<Msg>,
) -> Result<(), WidgetIdError> {
    let resolved_id = widget.resolved_id(path).unwrap();
    if let Some(width) = layout.map(|layout| layout.size.width)
        && let Some(state) = states
            .get_mut(&resolved_id)
            .and_then(WidgetState::as_carousel_mut)
    {
        state.sync_viewport(width, &runtime.config, runtime.item_count);
    }
    insert_runtime_entry(&mut caches.carousels, resolved_id, runtime, "carousels")
}

fn sync_virtual_grid_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    widget: &Widget<Msg>,
    layout: Option<&taffy::tree::Layout>,
    path: &[usize],
    runtime: VGridRuntime<Msg>,
) -> Result<(), WidgetIdError> {
    let resolved_id = widget.resolved_id(path).unwrap();
    sync_virtual_grid_viewport(states, resolved_id, layout);
    if let Some(state) = states
        .get_mut(&resolved_id)
        .and_then(WidgetState::as_vgrid_mut)
    {
        runtime.geometry.clamp(state);
    }
    insert_runtime_entry(&mut caches.vgrids, resolved_id, runtime, "virtual grids")?;
    Ok(())
}

fn interactive_list_visible_indices(
    states: &HashMap<u64, WidgetState>,
    collection_id: u64,
    item_height: f32,
    item_count: usize,
) -> std::ops::Range<usize> {
    let Some(state) = states.get(&collection_id).and_then(WidgetState::as_vlist) else {
        return 0..0;
    };
    let (first, last) = state.visible_range(item_height, item_count);
    first..last
}

fn interactive_grid_visible_indices<Msg>(
    states: &HashMap<u64, WidgetState>,
    collection_id: u64,
    item_height: f32,
    items: &KeyedVirtualItems<'_, Msg>,
    columns: usize,
) -> Vec<usize> {
    let Some(state) = states.get(&collection_id).and_then(WidgetState::as_vgrid) else {
        return Vec::new();
    };
    items
        .grid_geometry(columns, item_height)
        .visible_items(state.scroll_y, state.viewport_h)
}

fn interactive_carousel_visible_indices(
    states: &HashMap<u64, WidgetState>,
    collection_id: u64,
    config: &CarouselConfig,
    item_count: usize,
    direction: crate::i18n::LayoutDirection,
) -> Vec<usize> {
    let Some(state) = states
        .get(&collection_id)
        .and_then(WidgetState::as_carousel)
    else {
        return Vec::new();
    };
    carousel_item_frames(
        config,
        state.position,
        state.viewport_width,
        item_count,
        direction,
    )
    .into_iter()
    .map(|frame| frame.index)
    .collect()
}

fn collect_interactive_virtual_liveness<Msg>(
    widget: &Widget<Msg>,
    states: &HashMap<u64, WidgetState>,
    stateful: &mut Vec<(u64, &'static str)>,
    input_ids: &mut Vec<u64>,
    custom_ids: &mut Vec<u64>,
    path: &mut Vec<usize>,
) {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::InteractiveVirtualListContent {
            item_height, items, ..
        }
        | Widget::InteractiveVirtualListContentWith {
            item_height, items, ..
        } => collect_visible_interactive_items(
            items,
            interactive_list_visible_indices(
                states,
                widget.resolved_id(path).unwrap(),
                *item_height,
                items.len(),
            ),
            states,
            stateful,
            input_ids,
            custom_ids,
            path,
        ),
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
        } => collect_visible_interactive_items(
            items,
            interactive_grid_visible_indices(
                states,
                widget.resolved_id(path).unwrap(),
                *item_height,
                items,
                *columns,
            ),
            states,
            stateful,
            input_ids,
            custom_ids,
            path,
        ),
        Widget::InteractiveCarouselView { items, config, .. }
        | Widget::InteractiveCarouselViewWith { items, config, .. } => {
            collect_visible_interactive_items(
                items,
                interactive_carousel_visible_indices(
                    states,
                    widget.resolved_id(path).unwrap(),
                    config,
                    items.len(),
                    crate::i18n::LayoutDirection::Ltr,
                ),
                states,
                stateful,
                input_ids,
                custom_ids,
                path,
            )
        }
        _ => collect_interactive_virtual_children(
            widget, states, stateful, input_ids, custom_ids, path,
        ),
    }
}

fn collect_visible_interactive_items<Msg>(
    items: &KeyedVirtualItems<'_, Msg>,
    indices: impl IntoIterator<Item = usize>,
    states: &HashMap<u64, WidgetState>,
    stateful: &mut Vec<(u64, &'static str)>,
    input_ids: &mut Vec<u64>,
    custom_ids: &mut Vec<u64>,
    path: &mut Vec<usize>,
) {
    for index in indices {
        let Some(key) = items.key_at(index) else {
            continue;
        };
        let Some(item) = items.build_item(index) else {
            continue;
        };
        push_interactive_virtual_item_path(path, key);
        collect_stateful_ids_at_path(&item, stateful, path);
        collect_input_ids_at_path(&item, input_ids, path);
        collect_custom_widget_ids_at_path(&item, custom_ids, path);
        collect_interactive_virtual_liveness(&item, states, stateful, input_ids, custom_ids, path);
        pop_interactive_virtual_item_path(path);
    }
}

fn collect_interactive_virtual_children<Msg>(
    widget: &Widget<Msg>,
    states: &HashMap<u64, WidgetState>,
    stateful: &mut Vec<(u64, &'static str)>,
    input_ids: &mut Vec<u64>,
    custom_ids: &mut Vec<u64>,
    path: &mut Vec<usize>,
) {
    match widget.without_direction_provider() {
        // Disabled wrappers suppress input, not presentation-state liveness,
        // and are transparent to both identity paths and layout nodes.
        Widget::Disabled { child } => collect_interactive_virtual_liveness(
            child, states, stateful, input_ids, custom_ids, path,
        ),
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                collect_interactive_virtual_liveness(
                    child, states, stateful, input_ids, custom_ids, path,
                );
                path.pop();
            }
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::ButtonContent { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::Accordion { child, .. }
        | Widget::Modal { child, .. }
        | Widget::Drawer {
            open: true, child, ..
        }
        | Widget::Dialog { child, .. } => {
            path.push(0);
            collect_interactive_virtual_liveness(
                child, states, stateful, input_ids, custom_ids, path,
            );
            path.pop();
        }
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            path.push(0);
            collect_interactive_virtual_liveness(
                anchor, states, stateful, input_ids, custom_ids, path,
            );
            path.pop();
            if *open {
                path.push(1);
                collect_interactive_virtual_liveness(
                    content, states, stateful, input_ids, custom_ids, path,
                );
                path.pop();
            }
        }
        _ => {}
    }
}

fn seed_visible_item_animations<Msg>(
    widget: &Widget<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
) -> Result<(), WidgetIdError> {
    // First-visible keyed items are absent from the initial liveness pass.
    // Discover presentation seeds independently of callback traversal, which
    // intentionally stops at an enabled ButtonContent's interaction boundary.
    let mut seeds = Vec::new();
    collect_stateful_ids_at_path(widget, &mut seeds, path);
    for (id, kind) in seeds {
        if kind != "anim" {
            continue;
        }
        let state = states
            .entry(id)
            .or_insert_with(|| WidgetState::Anim(AnimState::default()));
        if state.as_anim().is_none() {
            return Err(WidgetIdError::RuntimeOverride {
                value: id,
                cache: "visible item animation",
            });
        }
    }
    Ok(())
}

fn append_interactive_virtual_focus_order<Msg>(
    widget: &Widget<Msg>,
    states: &HashMap<u64, WidgetState>,
    focus_order: &mut Vec<u64>,
    path: &mut Vec<usize>,
) {
    let widget = widget.without_direction_provider();
    let Some(child_focuses) = interactive_collection_focuses(widget, states, path) else {
        return append_interactive_child_focuses(widget, states, focus_order, path);
    };
    insert_interactive_child_focuses(widget, child_focuses, focus_order, path);
}

fn interactive_collection_focuses<Msg>(
    widget: &Widget<Msg>,
    states: &HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
) -> Option<Vec<u64>> {
    let widget = widget.without_direction_provider();
    match widget {
        Widget::InteractiveVirtualListContent {
            item_height, items, ..
        }
        | Widget::InteractiveVirtualListContentWith {
            item_height, items, ..
        } => Some(interactive_list_focuses(
            widget,
            items,
            *item_height,
            states,
            path,
        )),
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
        } => Some(interactive_grid_focuses(
            widget,
            items,
            *columns,
            *item_height,
            states,
            path,
        )),
        Widget::InteractiveCarouselView { items, config, .. }
        | Widget::InteractiveCarouselViewWith { items, config, .. } => Some(
            interactive_carousel_focuses(widget, items, config, states, path),
        ),
        _ => None,
    }
}

fn interactive_list_focuses<Msg>(
    widget: &Widget<Msg>,
    items: &KeyedVirtualItems<'_, Msg>,
    item_height: f32,
    states: &HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
) -> Vec<u64> {
    let indices = interactive_list_visible_indices(
        states,
        widget.resolved_id(path).unwrap(),
        item_height,
        items.len(),
    );
    collect_visible_interactive_focuses(items, indices, states, path)
}

fn interactive_grid_focuses<Msg>(
    widget: &Widget<Msg>,
    items: &KeyedVirtualItems<'_, Msg>,
    columns: usize,
    item_height: f32,
    states: &HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
) -> Vec<u64> {
    let indices = interactive_grid_visible_indices(
        states,
        widget.resolved_id(path).unwrap(),
        item_height,
        items,
        columns,
    );
    collect_visible_interactive_focuses(items, indices, states, path)
}

fn interactive_carousel_focuses<Msg>(
    widget: &Widget<Msg>,
    items: &KeyedVirtualItems<'_, Msg>,
    config: &CarouselConfig,
    states: &HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
) -> Vec<u64> {
    let indices = interactive_carousel_visible_indices(
        states,
        widget.resolved_id(path).unwrap(),
        config,
        items.len(),
        crate::i18n::LayoutDirection::Ltr,
    );
    collect_visible_interactive_focuses(items, indices, states, path)
}

fn collect_visible_interactive_focuses<Msg>(
    items: &KeyedVirtualItems<'_, Msg>,
    indices: impl IntoIterator<Item = usize>,
    states: &HashMap<u64, WidgetState>,
    path: &mut Vec<usize>,
) -> Vec<u64> {
    let mut focus_order = Vec::new();
    for index in indices {
        let Some(key) = items.key_at(index) else {
            continue;
        };
        let Some(item) = items.build_item(index) else {
            continue;
        };
        push_interactive_virtual_item_path(path, key);
        collect_focus_order_impl(&item, &mut focus_order, path);
        append_interactive_virtual_focus_order(&item, states, &mut focus_order, path);
        pop_interactive_virtual_item_path(path);
    }
    focus_order
}

fn insert_interactive_child_focuses<Msg>(
    widget: &Widget<Msg>,
    child_focuses: Vec<u64>,
    focus_order: &mut Vec<u64>,
    path: &[usize],
) {
    let Some(collection_id) = widget.keyboard_focus_id(path) else {
        return;
    };
    let Some(index) = focus_order.iter().position(|id| *id == collection_id) else {
        return;
    };
    focus_order.splice(index + 1..index + 1, child_focuses);
}

fn append_interactive_child_focuses<Msg>(
    widget: &Widget<Msg>,
    states: &HashMap<u64, WidgetState>,
    focus_order: &mut Vec<u64>,
    path: &mut Vec<usize>,
) {
    match widget.without_direction_provider() {
        Widget::Disabled { .. } => {}
        Widget::Column { children, .. } | Widget::Row { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                append_interactive_virtual_focus_order(child, states, focus_order, path);
                path.pop();
            }
        }
        Widget::Container { child, .. }
        | Widget::PointerRegion { child, .. }
        | Widget::PointerRegionWith { child, .. }
        | Widget::ButtonContent { child, .. }
        | Widget::ScrollView { child, .. }
        | Widget::TableOfContents { child, .. }
        | Widget::Tooltip { child, .. }
        | Widget::TooltipWithKbd { child, .. }
        | Widget::ContextMenu { child, .. }
        | Widget::ContextMenuWith { child, .. }
        | Widget::Accordion { child, .. }
        | Widget::Modal { child, .. }
        | Widget::Drawer {
            open: true, child, ..
        }
        | Widget::Dialog { child, .. } => {
            path.push(0);
            append_interactive_virtual_focus_order(child, states, focus_order, path);
            path.pop();
        }
        Widget::Popover {
            anchor,
            content,
            open,
            ..
        } => {
            path.push(0);
            append_interactive_virtual_focus_order(anchor, states, focus_order, path);
            path.pop();
            if *open {
                path.push(1);
                append_interactive_virtual_focus_order(content, states, focus_order, path);
                path.pop();
            }
        }
        _ => {}
    }
}

fn sync_table_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    widget: &Widget<Msg>,
    model: &TableModel<'_>,
    options: &TableOptions<'_, Msg>,
    layout: Option<&taffy::tree::Layout>,
    path: &[usize],
) -> Result<(), WidgetIdError> {
    let table_id = widget.resolved_id(path).unwrap();
    let size = layout
        .map(|layout| (layout.size.width, layout.size.height))
        .unwrap_or_default();
    let viewport = calculate_viewport(
        size,
        options.metrics(),
        model.rows().len(),
        minimum_content_width(model.columns()),
    );
    let widths = allocate_column_widths(model.columns(), viewport.body.width);
    let runtime = TableRuntime::new(model, options, widths, viewport.body.height);
    sync_table_state(states, table_id, model, viewport, &runtime);
    sync_table_accessibility_targets(caches, table_id, model)?;
    insert_runtime_entry(&mut caches.tables, table_id, runtime, "tables")
}

fn sync_table_accessibility_targets<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    table_id: u64,
    model: &TableModel<'_>,
) -> Result<(), WidgetIdError> {
    for column in model.columns() {
        insert_table_target(
            caches,
            resolve_table_header_id(table_id, column.key()),
            table_id,
            crate::widgets::table::TableCellTarget::header(column.key()),
        )?;
    }
    sync_table_body_targets(caches, table_id, model)
}

fn sync_table_body_targets<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    table_id: u64,
    model: &TableModel<'_>,
) -> Result<(), WidgetIdError> {
    let Some(first_column) = model.columns().first() else {
        return Ok(());
    };
    for row in model.rows() {
        let row_target =
            crate::widgets::table::TableCellTarget::body(row.key(), first_column.key());
        insert_table_target(
            caches,
            resolve_table_row_id(table_id, row.key()),
            table_id,
            row_target,
        )?;
        for column in model.columns() {
            let target = crate::widgets::table::TableCellTarget::body(row.key(), column.key());
            insert_table_target(
                caches,
                resolve_table_cell_id(table_id, row.key(), column.key()),
                table_id,
                target,
            )?;
        }
    }
    Ok(())
}

fn insert_table_target<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    id: u64,
    parent_id: u64,
    target: crate::widgets::table::TableCellTarget,
) -> Result<(), WidgetIdError> {
    insert_runtime_entry(
        &mut caches.table_targets,
        id,
        TableAccessibilityTarget { parent_id, target },
        "table accessibility targets",
    )
}

fn sync_table_state<Msg>(
    states: &mut HashMap<u64, WidgetState>,
    table_id: u64,
    model: &TableModel<'_>,
    viewport: crate::widgets::table::geometry::TableViewport,
    runtime: &TableRuntime<Msg>,
) {
    let Some(state) = states
        .get_mut(&table_id)
        .and_then(WidgetState::as_table_mut)
    else {
        return;
    };
    state.sync_viewport(viewport);
    state.reconcile(model);
    if state.active.is_none() {
        state.active = runtime.initial_target();
    }
}

fn sync_virtual_list_viewport(
    states: &mut HashMap<u64, WidgetState>,
    id: u64,
    layout: Option<&taffy::tree::Layout>,
) {
    let Some(height) = layout.map(|layout| layout.size.height) else {
        return;
    };
    let Some(state) = states.get_mut(&id).and_then(WidgetState::as_vlist_mut) else {
        return;
    };
    state.viewport_h = height;
}

fn sync_virtual_grid_viewport(
    states: &mut HashMap<u64, WidgetState>,
    id: u64,
    layout: Option<&taffy::tree::Layout>,
) {
    let Some(layout) = layout else {
        return;
    };
    let Some(state) = states.get_mut(&id).and_then(WidgetState::as_vgrid_mut) else {
        return;
    };
    state.viewport_w = layout.size.width;
    state.viewport_h = layout.size.height;
}

#[allow(clippy::too_many_arguments)]
fn sync_table_of_contents_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    table: &Widget<Msg>,
    document: &Widget<Msg>,
    taffy: &TaffyTree<RutterContext>,
    table_node: Option<NodeId>,
    table_abs: Point,
    spacing: f32,
    path: &[usize],
) -> Result<Option<RuntimeMetadataTraversal>, WidgetIdError> {
    let Some(table_node) = table_node else {
        return Ok(None);
    };
    let Some(nodes) = layout_nodes(taffy, table_node) else {
        return Ok(None);
    };
    let (Ok(viewport), Ok(content)) = (taffy.layout(nodes.viewport), taffy.layout(nodes.content))
    else {
        return Ok(None);
    };
    let table_id = table.resolved_id(path).unwrap();
    sync_table_of_contents_accordion_runtime(caches, table, path)?;
    sync_table_of_contents_scroll_state(
        states,
        table_id,
        content.size.height,
        viewport.size.height,
    );
    sync_table_of_contents_entries(caches, table, document, taffy, nodes, path)?;
    let offset_y = states
        .get(&table_id)
        .and_then(WidgetState::as_scroll)
        .map(|state| state.offset_y)
        .unwrap_or(0.0);
    Ok(Some(RuntimeMetadataTraversal {
        node: Some(nodes.content),
        abs: Point::new(
            table_abs.x + viewport.location.x,
            table_abs.y + viewport.location.y - offset_y,
        ),
        spacing,
        disabled: false,
        direction: LayoutDirection::default(),
    }))
}

fn sync_table_of_contents_scroll_state(
    states: &mut HashMap<u64, WidgetState>,
    table_id: u64,
    content_height: f32,
    viewport_height: f32,
) {
    let Some(state) = states
        .get_mut(&table_id)
        .and_then(WidgetState::as_scroll_mut)
    else {
        return;
    };
    state.set_geometry(content_height, viewport_height);
}

fn sync_table_of_contents_entries<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    table: &Widget<Msg>,
    document: &Widget<Msg>,
    taffy: &TaffyTree<RutterContext>,
    nodes: TableOfContentsLayoutNodes,
    path: &[usize],
) -> Result<(), WidgetIdError> {
    let table_id = table.resolved_id(path).unwrap();
    if !table.table_of_contents_entries_visible() {
        return Ok(());
    }
    for index in 0..collect_entries(document).len() {
        let Some(focus_id) = table.table_of_contents_entry_focus_id(path, index) else {
            continue;
        };
        let target_y = entry_offset_y(document, taffy, nodes.content, index).unwrap_or(0.0);
        insert_runtime_entry(
            &mut caches.table_of_contents_entries,
            focus_id,
            TableOfContentsEntryRuntime {
                parent_id: table_id,
                target_y,
            },
            "table of contents entries",
        )?;
    }
    Ok(())
}

fn sync_table_of_contents_accordion_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    table: &Widget<Msg>,
    path: &[usize],
) -> Result<(), WidgetIdError> {
    let Some(accordion) = table.table_of_contents_accordion() else {
        return Ok(());
    };
    let focus_id = table.table_of_contents_accordion_focus_id(path).unwrap();
    insert_runtime_entry(
        &mut caches.accordions,
        focus_id,
        accordion.on_toggle().clone(),
        "table of contents accordions",
    )
}

fn sync_virtual_multi_selection_runtime<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    widget_states: &mut HashMap<u64, WidgetState>,
    selection_states: &mut HashMap<u64, VirtualMultiSelectionState>,
    id: u64,
    layout: Option<&taffy::tree::Layout>,
    selected: &[usize],
    runtime: VirtualMultiSelectionRuntime<Msg>,
) -> Result<(), WidgetIdError> {
    let active =
        sync_virtual_multi_selection_state(selection_states, id, selected, runtime.item_count);
    sync_virtual_multi_selection_active(widget_states, id, runtime.layout, active);
    sync_virtual_multi_selection_viewport(widget_states, id, runtime.layout, layout);
    if let Some(geometry) = &runtime.geometry
        && let Some(state) = widget_states
            .get_mut(&id)
            .and_then(WidgetState::as_vgrid_mut)
    {
        geometry.clamp(state);
    }
    insert_runtime_entry(
        &mut caches.virtual_multi_selections,
        id,
        runtime,
        "virtual multiselections",
    )
}

fn sync_virtual_multi_selection_viewport(
    widget_states: &mut HashMap<u64, WidgetState>,
    id: u64,
    layout: VirtualMultiSelectionLayout,
    layout_box: Option<&taffy::tree::Layout>,
) {
    match layout {
        VirtualMultiSelectionLayout::List => {
            sync_virtual_list_viewport(widget_states, id, layout_box)
        }
        VirtualMultiSelectionLayout::Grid { .. } => {
            sync_virtual_grid_viewport(widget_states, id, layout_box)
        }
    }
}

fn sync_virtual_multi_selection_state(
    selection_states: &mut HashMap<u64, VirtualMultiSelectionState>,
    id: u64,
    selected: &[usize],
    item_count: usize,
) -> Option<usize> {
    let state = selection_states.entry(id).or_default();
    state.reconcile(selected, item_count);
    state.active()
}

fn sync_virtual_multi_selection_active(
    widget_states: &mut HashMap<u64, WidgetState>,
    id: u64,
    layout: VirtualMultiSelectionLayout,
    active: Option<usize>,
) {
    match layout {
        VirtualMultiSelectionLayout::List => {
            if let Some(state) = widget_states
                .get_mut(&id)
                .and_then(WidgetState::as_vlist_mut)
            {
                state.selected_row = active;
            }
        }
        VirtualMultiSelectionLayout::Grid { .. } => {
            if let Some(state) = widget_states
                .get_mut(&id)
                .and_then(WidgetState::as_vgrid_mut)
            {
                state.selected_item = active;
            }
        }
    }
}

pub struct RutterEngine<A: AppLogic> {
    toast_wake: Arc<crate::widgets::toast::ToastWake>,
    tracked_toasts: HashMap<u64, Option<(crate::ToastPromise, crate::ToastPhase)>>,
    closed_legacy_toasts: HashSet<u64>,
    pub window: Option<Rc<dyn Window>>,
    accessibility_adapter: Option<accesskit_winit::Adapter>,
    accessibility_actions: AccessibilityActionInbox,
    graphics_backend: Option<Box<dyn GraphicsBackend>>,
    pub font_system: Rc<RefCell<FontSystem>>,
    pub swash_cache: SwashCache,
    pub font_cache: HashMap<(String, u32), Font>,
    pub text_cache: TextBufferCache,
    pub image_cache: ImageRenderCache,
    pub taffy: TaffyTree<RutterContext>,
    layout_tree: SyncedLayoutTree,
    runtime_caches: WidgetRuntimeCaches<A::Message>,
    runtime_cache_scratch: WidgetRuntimeCaches<A::Message>,
    pub last_root_node: NodeId,
    pub layout_dirty: bool,
    drawer_capture: Option<drawer_runtime::DrawerCapture>,
    // Native surfaces must notice reconciliation performed by another input
    // path, even after that path has consumed layout_dirty.
    layout_revision: u64,
    pub app_state: A::State,
    pub input_states: HashMap<u64, crate::input_state::InputWidgetState>,
    pub widget_states: HashMap<u64, WidgetState>,
    custom_widget_states: HashMap<u64, CustomWidgetState>,
    smooth_scrolls: HashMap<u64, SmoothScrollAnimation>,
    virtual_multi_selection_states: HashMap<u64, VirtualMultiSelectionState>,
    widget_id_snapshot: Option<WidgetIdSnapshot>,
    pub focused_widget_id: Option<u64>,
    shortcut_focus_hint: bool,
    pending_focus_reveal: bool,
    pub active_scroll_id: Option<u64>,
    scroll_drag: Option<runner::ScrollDrag>,
    pub drag_slider_id: Option<u64>,
    drag_slider_generation: Option<u64>,
    pub clipboard: Clipboard,
    pub modifiers: Modifiers,
    pub cursor_blink: CursorBlink,
    pub last_snapshot: std::time::Instant,
    pub snapshot_scheduled: bool,
    pub scale_factor: f32,
    pub last_mouse_pos: Point,
    pub(crate) native_menu_layout: Option<(
        crate::render::NativeMenuKind,
        Vec<crate::widgets::dropdown_menu::DropdownMenuSurface>,
    )>,
    pub(crate) active_drag_badge: Option<ActiveDragBadge>,
    pub has_animated: bool,
    pub has_live_clock: bool,
    surface_config: SurfaceConfig,
}

type InitializedSurface = (Box<dyn GraphicsBackend>, Rc<dyn Window>);

fn initial_window_attributes(surface_config: SurfaceConfig) -> winit::window::WindowAttributes {
    WindowAttributes::default()
        .with_title("Rutter")
        .with_visible(true)
        .with_transparent(surface_config.is_transparent())
}

fn create_surface_backend(
    event_loop: &dyn winit::event_loop::ActiveEventLoop,
    attributes: winit::window::WindowAttributes,
    required_backend: Option<BackendType>,
) -> Result<Box<dyn GraphicsBackend>, GraphicsError> {
    match required_backend {
        Some(backend) => create_required_backend(event_loop, attributes, backend),
        None => create_best_backend(event_loop, attributes),
    }
}

fn defer_window_visibility(
    mut attributes: winit::window::WindowAttributes,
) -> (winit::window::WindowAttributes, bool) {
    let desired_visibility = attributes.visible;
    // Supported platforms should not expose a window before AccessKit can describe it.
    attributes.visible = false;
    (attributes, desired_visibility)
}

fn prepare_top_level_canvas(
    canvas: &Canvas,
    surface_config: SurfaceConfig,
    theme: &Theme,
    scale_factor: f32,
) {
    let clear_color = if surface_config.is_transparent() {
        SkiaColor::TRANSPARENT
    } else {
        theme.surface
    };
    canvas.restore_to_count(1);
    canvas.clear(clear_color);
    canvas.reset_matrix();
    canvas.scale((scale_factor, scale_factor));
}

impl<A: AppLogic> RutterEngine<A> {
    pub fn new() -> Result<Self, RutterRunError> {
        let mut fs = FontSystem::new();
        let state = A::new(&mut fs);
        Self::with_shared_font_system(state, Rc::new(RefCell::new(fs)), A::surface_config())
    }

    pub(crate) fn with_shared_font_system(
        app_state: A::State,
        font_system: Rc<RefCell<FontSystem>>,
        surface_config: SurfaceConfig,
    ) -> Result<Self, RutterRunError> {
        Self::with_popup_fonts(app_state, font_system, surface_config, None)
    }

    pub(crate) fn with_popup_fonts(
        app_state: A::State,
        font_system: Rc<RefCell<FontSystem>>,
        surface_config: SurfaceConfig,
        prepared: Option<crate::render::rich_text::PreparedPopupFonts>,
    ) -> Result<Self, RutterRunError> {
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        Ok(Self {
            window: None,
            accessibility_adapter: None,
            accessibility_actions: AccessibilityActionInbox::default(),
            graphics_backend: None,
            font_system,
            swash_cache: SwashCache::new(),
            font_cache: HashMap::new(),
            text_cache: TextBufferCache::with_limits(A::text_shape_cache_limits()),
            image_cache: ImageRenderCache::with_prepared_popup_fonts(prepared),
            layout_tree: SyncedLayoutTree::placeholder(root),
            runtime_caches: WidgetRuntimeCaches::default(),
            runtime_cache_scratch: WidgetRuntimeCaches::default(),
            toast_wake: Arc::default(),
            tracked_toasts: HashMap::new(),
            closed_legacy_toasts: HashSet::new(),
            taffy,
            last_root_node: root,
            layout_dirty: true,
            drawer_capture: None,
            layout_revision: 0,
            app_state,
            input_states: HashMap::new(),
            widget_states: HashMap::new(),
            custom_widget_states: HashMap::new(),
            smooth_scrolls: HashMap::new(),
            virtual_multi_selection_states: HashMap::new(),
            widget_id_snapshot: None,
            focused_widget_id: None,
            shortcut_focus_hint: true,
            pending_focus_reveal: false,
            active_scroll_id: None,
            scroll_drag: None,
            drag_slider_id: None,
            drag_slider_generation: None,
            clipboard: Clipboard::new()?,
            modifiers: Modifiers::default(),
            cursor_blink: CursorBlink::new(),
            last_snapshot: std::time::Instant::now(),
            snapshot_scheduled: false,
            scale_factor: 1.0,
            last_mouse_pos: Point::new(0.0, 0.0),
            native_menu_layout: None,
            active_drag_badge: None,
            has_animated: false,
            has_live_clock: false,
            surface_config,
        })
    }

    pub fn handle_resumed(
        &mut self,
        el: &dyn winit::event_loop::ActiveEventLoop,
    ) -> Result<(), GraphicsError> {
        let attrs = initial_window_attributes(self.surface_config);
        self.handle_resumed_with_attributes(el, attrs, None)
    }

    pub(crate) fn handle_resumed_with_attributes(
        &mut self,
        el: &dyn winit::event_loop::ActiveEventLoop,
        attrs: winit::window::WindowAttributes,
        required_backend: Option<BackendType>,
    ) -> Result<(), GraphicsError> {
        self.handle_resumed_with_setup(el, attrs, required_backend, |_| Ok(()), |error| error)
    }

    pub(crate) fn handle_resumed_with_setup<E>(
        &mut self,
        el: &dyn winit::event_loop::ActiveEventLoop,
        attrs: winit::window::WindowAttributes,
        required_backend: Option<BackendType>,
        setup: impl FnOnce(&dyn Window) -> Result<(), E>,
        graphics_error: impl Fn(GraphicsError) -> E,
    ) -> Result<(), E> {
        let (attrs, desired_visibility) = defer_window_visibility(attrs);
        let backend =
            create_surface_backend(el, attrs, required_backend).map_err(&graphics_error)?;
        let (backend, window) = self.initialize_surface_backend(backend, setup, graphics_error)?;
        self.commit_surface_backend(el, backend, window, desired_visibility);
        Ok(())
    }

    fn initialize_surface_backend<E>(
        &mut self,
        mut backend: Box<dyn GraphicsBackend>,
        setup: impl FnOnce(&dyn Window) -> Result<(), E>,
        graphics_error: impl Fn(GraphicsError) -> E,
    ) -> Result<InitializedSurface, E> {
        let theme = A::theme_for(&self.app_state);
        let window = backend.window().clone();
        // Native pending state must precede even the initial clear buffer. On
        // Wayland that buffer maps the surface despite deferred visibility.
        setup(window.as_ref())?;
        if cfg!(debug_assertions) {
            eprintln!("rutter: initialized {} backend", backend.backend_type());
        }
        self.scale_factor = window.scale_factor() as f32;
        backend
            .resize(window.surface_size())
            .map_err(&graphics_error)?;
        {
            let canvas = backend.begin_frame().map_err(&graphics_error)?;
            prepare_top_level_canvas(canvas, self.surface_config, &theme, self.scale_factor);
        }
        backend.end_frame().map_err(graphics_error)?;
        Ok((backend, window))
    }

    fn commit_surface_backend(
        &mut self,
        el: &dyn winit::event_loop::ActiveEventLoop,
        backend: Box<dyn GraphicsBackend>,
        window: Rc<dyn Window>,
        desired_visibility: bool,
    ) {
        self.accessibility_adapter = Some(accesskit_winit::Adapter::with_direct_handlers(
            el,
            window.as_ref(),
            LazyActivationHandler,
            self.accessibility_actions.handler(),
            IgnoredDeactivationHandler,
        ));
        self.window = Some(window.clone());
        self.graphics_backend = Some(backend);
        self.layout_dirty = true;
        window.set_visible(desired_visibility);
        window.request_redraw();
    }

    pub(crate) fn release_surface(&mut self) {
        self.drawer_capture = None;
        self.scroll_drag = None;
        self.cancel_slider_drag();
        self.accessibility_adapter = None;
        self.accessibility_actions.retire_generation();
        self.graphics_backend = None;
        self.window = None;
        self.layout_dirty = true;
    }

    pub fn handle_resize(&mut self, size: PhysicalSize<u32>) -> Result<(), GraphicsError> {
        if let Some(backend) = self.graphics_backend.as_mut() {
            backend.resize(size)?;
        }
        self.layout_dirty = true;
        Ok(())
    }

    pub fn process_accessibility_event(&mut self, event: &WindowEvent) {
        let Some(adapter) = self.accessibility_adapter.as_mut() else {
            return;
        };
        let Some(window) = self.window.as_ref().cloned() else {
            return;
        };
        adapter.process_event(window.as_ref(), event);
    }

    pub(crate) fn take_accessibility_actions(&self) -> Vec<accesskit::ActionRequest> {
        self.accessibility_actions.drain()
    }

    pub(crate) fn set_accessibility_waker(&self, proxy: winit::event_loop::EventLoopProxy) {
        self.toast_wake.set_proxy(proxy.clone());
        self.accessibility_actions.set_waker(move || {
            proxy.wake_up();
        });
    }

    pub fn backend_type(&self) -> Option<BackendType> {
        self.graphics_backend
            .as_ref()
            .map(|backend| backend.backend_type())
    }

    pub fn update_scale(&mut self, scale: f64) {
        self.scale_factor = scale as f32;
        self.layout_dirty = true;
    }
    pub fn schedule_snapshot(&mut self) {
        self.snapshot_scheduled = true;
        self.last_snapshot = std::time::Instant::now();
    }
    pub fn maybe_snapshot(&mut self) {
        if self.snapshot_scheduled && self.last_snapshot.elapsed().as_millis() > 500 {
            if let Some(id) = self.focused_input_id()
                && let Some(s) = self.input_states.get_mut(&id)
            {
                s.snapshot();
            }
            self.snapshot_scheduled = false;
        }
    }

    pub fn focused_input_id(&self) -> Option<u64> {
        self.focused_widget_id
            .filter(|id| self.runtime_caches.inputs.contains_key(id))
    }

    pub fn ensure_input_state(&mut self, id: u64) {
        let Some(input) = self.runtime_caches.inputs.get(&id).cloned() else {
            return;
        };
        let theme = A::theme_for(&self.app_state);
        if !self.input_states.contains_key(&id) {
            let mut fs = self.font_system.borrow_mut();
            let mut state =
                crate::input_state::InputWidgetState::new_with_limits(&mut fs, input.limits);
            state.set_metrics(&mut fs, theme.font_body);
            self.input_states.insert(id, state);
        }
        if let Some(state) = self.input_states.get_mut(&id) {
            state.set_limits(input.limits);
            state.set_sensitive(input.is_password);
        }
    }

    pub fn ensure_widget_states(&mut self) {
        self.try_ensure_widget_states()
            .unwrap_or_else(|error| panic!("widget ID validation failed: {error}"));
    }

    pub fn try_ensure_widget_states(&mut self) -> Result<(), WidgetIdError> {
        self.layout_dirty |= self.toast_wake.take();
        let (stateful, input_ids, custom_ids, toast_updates, has_live_clock, next_snapshot) = {
            let widget_tree = A::view(&mut self.app_state);
            let next_snapshot = validate_widget_id_snapshot(&widget_tree)?;
            let mut stateful = Vec::new();
            let mut input_ids = Vec::new();
            let mut custom_ids = Vec::new();
            let mut toast_updates = Vec::new();
            collect_stateful_ids(&widget_tree, &mut stateful);
            collect_input_ids(&widget_tree, &mut input_ids);
            collect_custom_widget_ids(&widget_tree, &mut custom_ids);
            collect_interactive_virtual_liveness(
                &widget_tree,
                &self.widget_states,
                &mut stateful,
                &mut input_ids,
                &mut custom_ids,
                &mut Vec::new(),
            );
            collect_toast_runtime_updates(&widget_tree, &mut toast_updates);
            let has_live_clock = contains_live_clock(&widget_tree);
            (
                stateful,
                input_ids,
                custom_ids,
                toast_updates,
                has_live_clock,
                next_snapshot,
            )
        };
        if let Some(previous) = &self.widget_id_snapshot {
            if self.layout_dirty {
                previous.validate_transition_to(&next_snapshot)?;
            } else {
                // A clean runtime is a reconstruction, not a model publication.
                // In particular, popup input must not accept a different tree
                // merely because the parent redraw has not run yet.
                previous.validate_reconstruction(&next_snapshot)?;
            }
        }
        let widget_tree_changed = self.widget_id_snapshot.as_ref() != Some(&next_snapshot);
        validate_existing_widget_states(&self.widget_states, &stateful)?;

        let live_widget_ids = stateful.iter().map(|(id, _)| *id).collect::<HashSet<_>>();
        let live_input_ids = input_ids.into_iter().collect::<HashSet<_>>();
        let live_custom_ids = custom_ids.into_iter().collect::<HashSet<_>>();

        self.widget_states
            .retain(|id, _| live_widget_ids.contains(id));
        self.closed_legacy_toasts
            .retain(|id| live_widget_ids.contains(id));
        self.smooth_scrolls
            .retain(|id, _| live_widget_ids.contains(id));
        self.input_states
            .retain(|id, _| live_input_ids.contains(id));
        reconcile_custom_widget_states(&mut self.custom_widget_states, &live_custom_ids);
        if self
            .active_scroll_id
            .is_some_and(|id| !live_widget_ids.contains(&id))
        {
            self.active_scroll_id = None;
        }
        if self
            .drag_slider_id
            .is_some_and(|id| !live_widget_ids.contains(&id))
        {
            self.cancel_slider_drag();
        }

        self.apply_widget_runtime_state(&toast_updates);

        let mut has_anim = false;
        for (id, kind) in &stateful {
            self.widget_states
                .entry(*id)
                .or_insert_with(|| match *kind {
                    "slider" => WidgetState::Slider(SliderState::default()),
                    "scroll" | "tab_viewport" => WidgetState::Scroll(ScrollState::default()),
                    "select" => WidgetState::Select(SelectState::default()),
                    "search" => WidgetState::Search(SearchState::default()),
                    "combo_box" => WidgetState::Search(SearchState { dismissed: true, hovered_option: None }),
                    "dropdown_menu" => {
                        WidgetState::DropdownMenu(crate::dropdown_menu::DropdownMenuState::default())
                    }
                    "anim" => {
                        has_anim = true;
                        WidgetState::Anim(AnimState::default())
                    }
                    "menubar" => WidgetState::Menubar(Default::default()),
                    "tab" => WidgetState::Tab(TabState::default()),
                    "modal" => WidgetState::Modal(ModalState::default()),
                    "toast" => WidgetState::Toast(ToastState::new(3000)),
                    "context_menu" => WidgetState::ContextMenu(ContextMenuState::default()),
                    "popover" => WidgetState::Popover(PopoverState::default()),
                    "carousel" => WidgetState::Carousel(CarouselState::default()),
                    "vlist" => WidgetState::VList(VirtualListState::default()),
                    "vgrid" => WidgetState::VGrid(VirtualGridState::default()),
                    "table" => WidgetState::Table(TableState::default()),
                    "file_tree" => WidgetState::FileTree(Default::default()),
                    _ => WidgetState::Anim(AnimState::default()),
                });
            if *kind == "anim" {
                has_anim = true;
            }
        }
        self.has_animated = has_anim;
        self.has_live_clock = has_live_clock;
        self.widget_id_snapshot = Some(next_snapshot);
        self.layout_dirty |= widget_tree_changed;
        Ok(())
    }

    fn apply_widget_runtime_state(&mut self, updates: &[ToastRuntimeUpdate]) {
        let mut live_rich = HashSet::new();
        for update in updates {
            match update {
                ToastRuntimeUpdate::Rich {
                    id,
                    duration_ms,
                    task,
                } => {
                    self.closed_legacy_toasts.remove(id);
                    live_rich.insert(*id);
                    if let Some((task, phase)) = task {
                        task.watch(&self.toast_wake, *phase);
                    }
                    let previous = self.tracked_toasts.insert(*id, task.clone());
                    let (new_toast, new_phase) = match (&previous, task) {
                        (Some(None), None) => (false, false),
                        (Some(Some((old, prev))), Some((next, phase))) if old.same_task(next) => {
                            (false, prev != phase)
                        }
                        _ => (true, false),
                    };
                    let still_visible = self
                        .widget_states
                        .get(id)
                        .and_then(WidgetState::as_toast)
                        .is_some_and(|toast| toast.visible);
                    if new_toast || (new_phase && still_visible) {
                        self.widget_states
                            .insert(*id, WidgetState::Toast(ToastState::new(*duration_ms)));
                        self.layout_dirty = true;
                    }
                }
                ToastRuntimeUpdate::EnsureVisible { id, duration_ms } => {
                    // Keep manual closure latched until the app hides or removes this toast.
                    // An ordinary timeout still follows the existing legacy restart policy.
                    if self.closed_legacy_toasts.contains(id) {
                        continue;
                    }
                    let restart = self
                        .widget_states
                        .get(id)
                        .and_then(|s| s.as_toast())
                        .map(|t| {
                            !t.visible
                                || t.dismissed
                                || t.is_expired()
                                || t.duration_ms != *duration_ms
                        })
                        .unwrap_or(true);
                    if restart {
                        self.widget_states
                            .insert(*id, WidgetState::Toast(ToastState::new(*duration_ms)));
                        self.layout_dirty = true;
                    }
                }
                ToastRuntimeUpdate::Dismiss { id } => {
                    self.closed_legacy_toasts.remove(id);
                    if let Some(ws) = self.widget_states.get_mut(id)
                        && let Some(t) = ws.as_toast_mut()
                    {
                        self.layout_dirty |= t.visible && !t.is_expired();
                        t.dismiss();
                    }
                }
            }
        }
        self.tracked_toasts.retain(|id, _| live_rich.contains(id));
    }

    fn close_toast_from_control(&mut self, id: u64) {
        if let Some(toast) = self
            .widget_states
            .get_mut(&id)
            .and_then(WidgetState::as_toast_mut)
        {
            toast.dismiss();
            if !self.tracked_toasts.contains_key(&id) {
                self.closed_legacy_toasts.insert(id);
            }
        }
    }

    pub fn init_toast(&mut self, id: u64, duration_ms: u32) {
        self.try_init_toast(id, duration_ms)
            .unwrap_or_else(|error| panic!("toast ID validation failed: {error}"));
    }

    pub fn try_init_toast(&mut self, id: u64, duration_ms: u32) -> Result<(), WidgetIdError> {
        let Some(snapshot) = self.widget_id_snapshot.as_ref() else {
            return Err(WidgetIdError::UnexpectedOwner {
                value: id,
                actual_type: None,
                expected_type: "Toast",
            });
        };
        snapshot.validate_owner_type(id, "Toast")?;
        let state = WidgetState::Toast(ToastState::new(duration_ms));
        match self.widget_states.entry(id) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(state);
            }
            std::collections::hash_map::Entry::Occupied(mut entry)
                if entry.get().as_toast().is_some() =>
            {
                entry.insert(state);
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                return Err(WidgetIdError::RuntimeOverride {
                    value: id,
                    cache: "widget states",
                });
            }
        }
        self.closed_legacy_toasts.remove(&id);
        self.layout_dirty = true;
        Ok(())
    }

    pub fn any_context_menu_open(&self) -> bool {
        self.widget_states
            .values()
            .filter_map(WidgetState::as_context_menu)
            .any(|state| state.is_open)
    }

    pub fn close_all_context_menus(&mut self) -> bool {
        let mut changed = false;
        for state in self.widget_states.values_mut() {
            if let Some(menu) = state.as_context_menu_mut()
                && menu.is_open
            {
                menu.close();
                changed = true;
            }
        }
        changed
    }

    pub fn open_context_menu(&mut self, id: u64, anchor: Point) {
        let first = self
            .runtime_caches
            .dropdown_menus
            .get(&id)
            .and_then(|runtime| runtime.first_root_path())
            .and_then(|path| path.first().copied());
        for (&widget_id, state) in self.widget_states.iter_mut() {
            if let Some(menu) = state.as_context_menu_mut() {
                if widget_id == id {
                    menu.open_at(anchor.x, anchor.y);
                    menu.navigation.open_at_index(first);
                } else {
                    menu.close();
                }
            }
        }
        self.layout_dirty = true;
    }

    pub fn any_popover_open(&self) -> bool {
        !self
            .runtime_caches
            .viewport_geometry
            .hidden_popovers
            .is_empty()
            || self
                .widget_states
                .values()
                .filter_map(WidgetState::as_popover)
                .any(|state| state.is_open)
    }

    // IDs in this publication carry the effective direction, not the locale.
    fn control_direction(&self, id: u64) -> LayoutDirection {
        if self.runtime_caches.rtl_controls.contains(&id) {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        }
    }

    fn scroll_target_is_live(&self, id: u64) -> bool {
        self.widget_states.contains_key(&id) && !self.runtime_caches.disabled_scrolls.contains(&id)
    }

    pub fn close_popover(&mut self, id: u64) -> bool {
        let hidden = self
            .runtime_caches
            .viewport_geometry
            .hidden_popovers
            .remove(&id);
        let Some(popover) = self
            .widget_states
            .get_mut(&id)
            .and_then(|state| state.as_popover_mut())
        else {
            return false;
        };
        if popover.is_open || hidden {
            popover.close();
            return true;
        }
        false
    }

    pub fn close_all_popovers(&mut self) -> bool {
        let mut changed = !self
            .runtime_caches
            .viewport_geometry
            .hidden_popovers
            .is_empty();
        self.runtime_caches
            .viewport_geometry
            .hidden_popovers
            .clear();
        for state in self.widget_states.values_mut() {
            if let Some(popover) = state.as_popover_mut()
                && popover.is_open
            {
                popover.close();
                changed = true;
            }
        }
        changed
    }

    pub fn open_modal(&mut self, id: u64) {
        if let Some(ws) = self.widget_states.get_mut(&id)
            && let Some(m) = ws.as_modal_mut()
        {
            m.open();
        }
        self.layout_dirty = true;
    }
    pub fn close_modal(&mut self, id: u64) {
        if let Some(ws) = self.widget_states.get_mut(&id)
            && let Some(m) = ws.as_modal_mut()
        {
            m.close();
        }
        self.layout_dirty = true;
    }

    pub fn tick_animations(&mut self) -> bool {
        let mut changed = false;
        for state in self.widget_states.values_mut() {
            if let Some(a) = state.as_anim_mut()
                && a.tick()
            {
                changed = true;
            }
        }
        changed |= self.tick_smooth_scrolls(Instant::now());
        changed
    }

    pub(crate) fn start_smooth_scroll(&mut self, id: u64, target_offset: f32, now: Instant) {
        if !self.scroll_target_is_live(id) {
            return;
        }
        let Some(scroll) = self.widget_states.get(&id).and_then(WidgetState::as_scroll) else {
            return;
        };
        let target_offset = finite_scroll_offset(target_offset).clamp(0.0, scroll.max_offset());
        if (scroll.offset_y - target_offset).abs() <= f32::EPSILON {
            self.smooth_scrolls.remove(&id);
            return;
        }
        self.smooth_scrolls.insert(
            id,
            SmoothScrollAnimation {
                start_offset: scroll.offset_y,
                target_offset,
                started_at: now,
            },
        );
    }

    pub(crate) fn cancel_smooth_scroll(&mut self, id: u64) {
        self.smooth_scrolls.remove(&id);
    }

    pub(crate) fn has_pending_smooth_scroll(&self) -> bool {
        !self.smooth_scrolls.is_empty()
    }

    fn tick_smooth_scrolls(&mut self, now: Instant) -> bool {
        let animations = std::mem::take(&mut self.smooth_scrolls);
        let mut changed = false;
        for (id, animation) in animations {
            let Some(scroll) = self
                .widget_states
                .get_mut(&id)
                .and_then(WidgetState::as_scroll_mut)
            else {
                continue;
            };
            let target_offset = animation.target_offset.clamp(0.0, scroll.max_offset());
            let progress = smooth_scroll_progress(now, animation.started_at);
            scroll.set_offset(interpolate_scroll_offset(
                animation.start_offset,
                target_offset,
                progress,
                scroll.max_offset(),
            ));
            if progress < 1.0 {
                self.smooth_scrolls.insert(
                    id,
                    SmoothScrollAnimation {
                        target_offset,
                        ..animation
                    },
                );
            }
            changed = true;
        }
        changed
    }

    pub fn ensure_layout(&mut self, size: PhysicalSize<u32>) {
        self.try_ensure_layout(size)
            .unwrap_or_else(|error| panic!("widget ID validation failed: {error}"));
    }

    fn cancel_slider_drag(&mut self) {
        self.drag_slider_generation = None;
        if let Some(id) = self.drag_slider_id.take()
            && let Some(slider) = self
                .widget_states
                .get_mut(&id)
                .and_then(WidgetState::as_slider_mut)
        {
            slider.dragging = false;
        }
    }

    pub(crate) fn try_ensure_layout_for_input(
        &mut self,
        size: PhysicalSize<u32>,
    ) -> Result<(), WidgetIdError> {
        if self.layout_dirty || self.widget_id_snapshot.is_none() {
            self.try_ensure_widget_states()?;
        }
        self.try_ensure_layout(size)
    }

    fn logical_layout_size(&self, size: PhysicalSize<u32>) -> PhysicalSize<u32> {
        PhysicalSize::new(
            (size.width as f32 / self.scale_factor) as u32,
            (size.height as f32 / self.scale_factor) as u32,
        )
    }

    pub fn try_ensure_layout(&mut self, size: PhysicalSize<u32>) -> Result<(), WidgetIdError> {
        if !self.layout_dirty {
            self.reconcile_viewport_geometry(size, self.pending_focus_reveal)?;
            self.pending_focus_reveal = false;
            // Retained flags can be changed directly without changing the view.
            // Cached ownership still governs keyboard/native-menu liveness.
            reconcile_context_menu_owners(&self.runtime_caches, &mut self.widget_states);
            return Ok(());
        }
        let logical = self.logical_layout_size(size);
        let theme = A::theme_for(&self.app_state);
        let widget_tree = A::view(&mut self.app_state);
        validate_runtime_reconstruction(self.widget_id_snapshot.as_ref(), &widget_tree)?;
        let root = sync_taffy_tree_with_direction(
            &mut self.taffy,
            &mut self.layout_tree,
            &widget_tree,
            &self.widget_states,
            A::locale().direction(),
        );
        self.last_root_node = root;
        compute_layout(
            &mut self.taffy,
            root,
            logical,
            self.font_system.clone(),
            self.image_cache.rich_text_renderer(),
        );
        self.runtime_cache_scratch.clear();
        Self::sync_runtime_metadata(
            &mut self.runtime_cache_scratch,
            &mut self.widget_states,
            &mut self.virtual_multi_selection_states,
            RuntimeMetadataSources {
                input_states: &self.input_states,
                taffy: &self.taffy,
                renderer: self.image_cache.rich_text_renderer(),
            },
            &widget_tree,
            Some(root),
            theme.spacing,
        )?;
        // A visible keyed item can materialize after its collection first learns
        // its viewport. Animation is registered during that publication.
        self.has_animated = self
            .widget_states
            .values()
            .any(|state| state.as_anim().is_some());
        let mut revealed_scrolls = scroll_runtime::reconcile(
            &widget_tree,
            (&self.taffy, root, self.image_cache.rich_text_renderer()),
            &mut self.widget_states,
            &mut self.runtime_cache_scratch.viewport_geometry,
            (logical.width as f32, logical.height as f32),
            self.focused_widget_id,
            self.pending_focus_reveal,
        );
        self.virtual_multi_selection_states.retain(|id, _| {
            self.runtime_cache_scratch
                .virtual_multi_selections
                .contains_key(id)
        });
        close_inactive_selects(&self.runtime_cache_scratch, &mut self.widget_states);
        let overlay_focus_scope = collect_focus_order_with_drawer(
            &widget_tree,
            &mut self.runtime_cache_scratch.focus_order,
            &mut self.runtime_cache_scratch.drawer_focus_scope,
        );
        let toasts = crate::render::toast::plan(
            &widget_tree,
            &self.widget_states,
            (
                size.width as f32 / self.scale_factor,
                size.height as f32 / self.scale_factor,
            ),
            A::locale().direction(),
            overlay_focus_scope,
        );
        for toast in toasts.iter().filter(|toast| !toast.passive) {
            for control in toast.frame.controls() {
                self.runtime_cache_scratch.focus_order.push(control);
            }
            self.runtime_cache_scratch.toast_frames.push(toast.frame);
        }
        append_interactive_virtual_focus_order(
            &widget_tree,
            &self.widget_states,
            &mut self.runtime_cache_scratch.focus_order,
            &mut Vec::new(),
        );
        expand_breadcrumb_focus_order(&mut self.runtime_cache_scratch);
        let popup_resources =
            crate::render::RichTextResources::new(Some(self.image_cache.rich_text_renderer()));
        let menu_visibility =
            crate::render::select_overlay::collector::collect_menu_visibility_with_resources(
                &widget_tree,
                &self.taffy,
                root,
                &self.widget_states,
                (logical.width as f32, logical.height as f32),
                &popup_resources,
            );
        sync_menu_visibility(&mut self.runtime_cache_scratch, menu_visibility);
        self.runtime_cache_scratch.visible_context_menu_owners =
            crate::render::select_overlay::collector::collect_context_menu_owners(
                &widget_tree,
                &self.taffy,
                root,
                &self.widget_states,
                (logical.width as f32, logical.height as f32),
            )
            .into_keys()
            .collect();
        reconcile_context_menu_owners(&self.runtime_cache_scratch, &mut self.widget_states);
        let suppressed_dropdowns = close_suppressed_dropdowns(
            &mut self.widget_states,
            &self.runtime_cache_scratch.visible_dropdown_menus,
        );
        let changed_dropdowns = close_changed_dropdown_topologies(
            &self.runtime_caches,
            &self.runtime_cache_scratch,
            &mut self.widget_states,
        );
        let previous_drawer_scope = self.runtime_caches.drawer_focus_scope;
        let next_drawer_scope = self.runtime_cache_scratch.drawer_focus_scope;
        if next_drawer_scope.is_some() {
            self.runtime_cache_scratch.drawer_return_focus = if previous_drawer_scope.is_some() {
                self.runtime_caches.drawer_return_focus
            } else {
                self.focused_widget_id
            };
        } else if previous_drawer_scope.is_some()
            && !overlay_focus_scope
            && let Some(id) = self.runtime_caches.drawer_return_focus
            && runtime_focus_is_live(&self.runtime_cache_scratch, id)
            && !self
                .runtime_cache_scratch
                .viewport_geometry
                .hidden_focus
                .contains(&id)
        {
            self.focused_widget_id = Some(id);
        }
        let focus_outside_overlay = overlay_focus_scope
            && self.focused_widget_id.is_none_or(|id| {
                !runtime_focus_is_live(&self.runtime_cache_scratch, id)
                    || !self.runtime_cache_scratch.drawer_allows_focus(Some(id))
            });
        let menubar_focus = menubar_runtime::replacement_focus(
            &self.runtime_caches,
            &self.runtime_cache_scratch,
            self.focused_widget_id,
        );
        let breadcrumb_focus = menubar_focus.or_else(|| {
            breadcrumb_runtime::replacement_focus(
                &self.runtime_caches,
                &self.runtime_cache_scratch,
                self.focused_widget_id,
                &suppressed_dropdowns
                    .union(&changed_dropdowns)
                    .copied()
                    .collect(),
            )
        });
        if !focus_outside_overlay && let Some(focus) = breadcrumb_focus {
            self.focused_widget_id = Some(focus);
            revealed_scrolls.extend(scroll_runtime::reconcile(
                &widget_tree,
                (&self.taffy, root, self.image_cache.rich_text_renderer()),
                &mut self.widget_states,
                &mut self.runtime_cache_scratch.viewport_geometry,
                (logical.width as f32, logical.height as f32),
                Some(focus),
                true,
            ));
        } else if focus_outside_overlay
            || focus_belongs_to_dropdowns(
                &self.runtime_caches,
                self.focused_widget_id,
                &suppressed_dropdowns,
            )
        {
            self.focused_widget_id = first_live_focus_id(&self.runtime_cache_scratch);
        } else if let Some(parent_id) = focused_changed_dropdown(
            &self.runtime_caches,
            self.focused_widget_id,
            &changed_dropdowns,
        ) {
            self.focused_widget_id = Some(parent_id);
        }
        let search_overlays =
            crate::render::select_overlay::collector::collect_open_search_overlays_with_resources(
                &widget_tree,
                &self.taffy,
                root,
                &self.widget_states,
                &self.input_states,
                self.focused_widget_id,
                (logical.width as f32, logical.height as f32),
                &crate::render::RichTextResources::new(Some(self.image_cache.rich_text_renderer())),
            );
        for overlay in &search_overlays {
            if let Some(runtime) = self.runtime_cache_scratch.searches.get_mut(&overlay.id) {
                runtime.popup_exposed = true;
            }
        }
        self.runtime_cache_scratch.visible_search_suggestion_ids = search_overlays
            .into_iter()
            .flat_map(|overlay| {
                overlay
                    .matches
                    .into_iter()
                    .map(move |matched| resolve_search_suggestion_id(overlay.id, matched.index))
            })
            .collect();
        // Preserve captures only across uninterrupted native lifetimes. Callback
        // form changes keep that lifetime; disable/removal and Counter numeric
        // mode changes cannot revive an old pointer hold.
        self.runtime_cache_scratch.reconcile_control_generations(
            &self.runtime_caches,
            self.layout_revision.wrapping_add(1),
        );
        std::mem::swap(&mut self.runtime_caches, &mut self.runtime_cache_scratch);
        // The scratch cache must not retain removed/disabled model copies until
        // another publication (in particular, password values).
        self.runtime_cache_scratch.clear();
        drop(widget_tree);
        let disabled_scrolls = &self.runtime_caches.disabled_scrolls;
        self.smooth_scrolls
            .retain(|id, _| !disabled_scrolls.contains(id));
        if self
            .active_scroll_id
            .is_some_and(|id| disabled_scrolls.contains(&id))
        {
            self.active_scroll_id = None;
        }
        if self
            .scroll_drag
            .as_ref()
            .is_some_and(|drag| !self.scroll_target_is_live(drag.id))
        {
            self.scroll_drag = None;
        }
        if self
            .drag_slider_id
            .is_some_and(|id| !self.runtime_caches.sliders.contains_key(&id))
        {
            self.cancel_slider_drag();
        }
        for id in revealed_scrolls {
            self.cancel_smooth_scroll(id);
        }
        self.pending_focus_reveal = false;
        self.clear_hidden_focus();
        self.sync_input_buffers();
        if let Some(id) = self.focused_widget_id
            && !runtime_focus_is_live(&self.runtime_caches, id)
        {
            if let Some(input) = self.input_states.get_mut(&id) {
                input.snapshot();
            }
            self.focused_widget_id = None;
        }
        self.layout_dirty = false;
        self.layout_revision = self.layout_revision.wrapping_add(1);
        Ok(())
    }

    fn reconcile_viewport_geometry(
        &mut self,
        size: PhysicalSize<u32>,
        reveal: bool,
    ) -> Result<(), WidgetIdError> {
        let widget = A::view(&mut self.app_state);
        validate_runtime_reconstruction(self.widget_id_snapshot.as_ref(), &widget)?;
        let changed = scroll_runtime::reconcile(
            &widget,
            (
                &self.taffy,
                self.last_root_node,
                self.image_cache.rich_text_renderer(),
            ),
            &mut self.widget_states,
            &mut self.runtime_caches.viewport_geometry,
            (
                size.width as f32 / self.scale_factor,
                size.height as f32 / self.scale_factor,
            ),
            self.focused_widget_id,
            reveal,
        );
        if !self.runtime_caches.dropdown_menus.is_empty() {
            // Scroll offsets can change without a layout publication. Popup
            // liveness and overflow actions must use those same live offsets.
            let resources =
                crate::render::RichTextResources::new(Some(self.image_cache.rich_text_renderer()));
            let visibility =
                crate::render::select_overlay::collector::collect_menu_visibility_with_resources(
                    &widget,
                    &self.taffy,
                    self.last_root_node,
                    &self.widget_states,
                    (
                        size.width as f32 / self.scale_factor,
                        size.height as f32 / self.scale_factor,
                    ),
                    &resources,
                );
            sync_menu_visibility(&mut self.runtime_caches, visibility);
            close_suppressed_dropdowns(
                &mut self.widget_states,
                &self.runtime_caches.visible_dropdown_menus,
            );
        }
        drop(widget);
        for id in changed {
            self.cancel_smooth_scroll(id);
        }
        self.clear_hidden_focus();
        Ok(())
    }

    fn clear_hidden_focus(&mut self) {
        if self.focused_widget_id.is_some_and(|id| {
            let trigger = self
                .runtime_caches
                .dropdown_menu_items
                .get(&id)
                .map_or(id, |item| item.parent_id);
            self.runtime_caches
                .viewport_geometry
                .hidden_focus
                .contains(&id)
                || self
                    .runtime_caches
                    .menubar_triggers
                    .get(&trigger)
                    .is_some_and(|owner| {
                        !self
                            .runtime_caches
                            .viewport_geometry
                            .visible_menubars
                            .contains(owner)
                            || (trigger != id
                                && !self
                                    .runtime_caches
                                    .visible_dropdown_menus
                                    .contains(&trigger))
                    })
        }) {
            if let Some(id) = self.focused_input_id()
                && let Some(input) = self.input_states.get_mut(&id)
            {
                input.snapshot();
            }
            self.focused_widget_id = self.runtime_caches.drawer_focus_scope;
            self.runtime_caches.viewport_geometry.focused_input_rect = None;
        }
    }

    fn sync_runtime_metadata<Msg: Clone>(
        runtime_caches: &mut WidgetRuntimeCaches<Msg>,
        widget_states: &mut HashMap<u64, WidgetState>,
        selection_states: &mut HashMap<u64, VirtualMultiSelectionState>,
        sources: RuntimeMetadataSources<'_>,
        widget: &Widget<Msg>,
        node: Option<NodeId>,
        spacing: f32,
    ) -> Result<(), WidgetIdError> {
        let mut path = Vec::new();
        Self::sync_runtime_metadata_impl(
            runtime_caches,
            widget_states,
            selection_states,
            sources,
            widget,
            RuntimeMetadataTraversal {
                node,
                abs: Point::new(0.0, 0.0),
                spacing,
                disabled: false,
                direction: LayoutDirection::default(),
            },
            &mut path,
        )
    }

    fn sync_runtime_metadata_impl<Msg: Clone>(
        runtime_caches: &mut WidgetRuntimeCaches<Msg>,
        widget_states: &mut HashMap<u64, WidgetState>,
        selection_states: &mut HashMap<u64, VirtualMultiSelectionState>,
        sources: RuntimeMetadataSources<'_>,
        widget: &Widget<Msg>,
        traversal: RuntimeMetadataTraversal,
        path: &mut Vec<usize>,
    ) -> Result<(), WidgetIdError> {
        let mut traversal = traversal;
        let mut widget = widget;
        while let Widget::DirectionProvider { direction, child } = widget {
            traversal.direction = *direction;
            widget = child;
        }
        if let Some(node) = traversal.node {
            traversal.direction = crate::render::node_layout_direction(sources.taffy, node);
        }
        if let Widget::Disabled { child } = widget {
            // Disabled is transparent to layout nodes and widget identity.
            return Self::sync_runtime_metadata_impl(
                runtime_caches,
                widget_states,
                selection_states,
                sources,
                child,
                RuntimeMetadataTraversal {
                    disabled: true,
                    ..traversal
                },
                path,
            );
        }
        let layout = traversal
            .node
            .and_then(|node| sources.taffy.layout(node).ok());
        if (traversal.disabled || traversal.direction == LayoutDirection::Rtl)
            && let Some(id) = widget.resolved_id(path)
        {
            if traversal.disabled
                && widget_states.get(&id).is_some_and(|state| {
                    state.as_scroll().is_some()
                        || state.as_vlist().is_some()
                        || state.as_vgrid().is_some()
                        || state.as_carousel().is_some()
                        || state.as_table().is_some()
                        || state.as_file_tree().is_some()
                })
            {
                runtime_caches.disabled_scrolls.insert(id);
            }
            if !traversal.disabled && traversal.direction == LayoutDirection::Rtl {
                runtime_caches.rtl_controls.insert(id);
            }
        }
        let abs_pos = layout
            .map(|layout| {
                Point::new(
                    traversal.abs.x + layout.location.x,
                    traversal.abs.y + layout.location.y,
                )
            })
            .unwrap_or(traversal.abs);
        if !traversal.disabled
            && let Some((entries, _)) = widget.context_menu_spec()
        {
            insert_runtime_entry(
                &mut runtime_caches.dropdown_menus,
                widget.resolved_id(path).unwrap(),
                DropdownMenuRuntime::from_context_entries(entries),
                "context menus",
            )?;
        }
        // Input hit results and painting are body-relative. Use that same body
        // for editor wrapping/scrolling; annotation rows are not editable space.
        let input_body_layout = if matches!(
            widget,
            Widget::TextInput { .. }
                | Widget::TextInputWith { .. }
                | Widget::TextInputWithKbd { .. }
                | Widget::TextArea { .. }
                | Widget::TextAreaWith { .. }
                | Widget::SearchBar { .. }
                | Widget::SearchBarWith { .. }
                | Widget::ComboBox { .. }
                | Widget::ComboBoxWith { .. }
        ) {
            layout.copied().map(|mut layout| {
                let body = crate::layout::field::FieldInsets::for_widget(widget)
                    .body((layout.size.width, layout.size.height));
                layout.size.width = body.width();
                layout.size.height = body.height();
                layout
            })
        } else {
            None
        };
        let layout = input_body_layout.as_ref().or(layout);
        let input_change = match widget {
            Widget::TextInput { on_change, .. }
            | Widget::TextInputWithKbd { on_change, .. }
            | Widget::TextArea { on_change, .. }
            | Widget::SearchBar { on_change, .. }
            | Widget::ComboBox { on_change, .. } => {
                Some(crate::ChangeCallback::from_function(*on_change))
            }
            Widget::TextInputWith { on_change, .. }
            | Widget::TextAreaWith { on_change, .. }
            | Widget::SearchBarWith { on_change, .. }
            | Widget::ComboBoxWith { on_change, .. } => Some(on_change.clone()),
            _ => None,
        };
        match widget {
            Widget::TextInput { model_value, .. }
            | Widget::TextInputWith { model_value, .. }
            | Widget::TextInputWithKbd { model_value, .. }
            | Widget::ComboBox { model_value, .. }
            | Widget::ComboBoxWith { model_value, .. } => {
                let hint = match (widget, layout) {
                    (Widget::TextInputWithKbd { keys, .. }, Some(layout)) => {
                        crate::render::kbd::FieldKeyHint::new(
                            sources.renderer,
                            *keys,
                            traversal.direction,
                            (layout.size.width, layout.size.height),
                            traversal.spacing,
                        )
                    }
                    _ => None,
                };
                let visible_w = if let Some(hint) = &hint {
                    hint.text_width
                } else if matches!(
                    widget,
                    Widget::ComboBox { .. } | Widget::ComboBoxWith { .. }
                ) {
                    crate::combo_box::text_width(
                        layout
                            .map(|layout| (layout.size.width, layout.size.height))
                            .unwrap_or((292.0, 44.0)),
                        traversal.spacing,
                    )
                } else {
                    Self::visible_input_width(layout, traversal.spacing, 0.0)
                };
                let (on_submit, is_password) = match widget {
                    Widget::TextInput {
                        on_submit,
                        is_password,
                        ..
                    }
                    | Widget::TextInputWith {
                        on_submit,
                        is_password,
                        ..
                    }
                    | Widget::TextInputWithKbd {
                        on_submit,
                        is_password,
                        ..
                    } => (on_submit.clone(), *is_password),
                    _ => (None, false),
                };
                let resolved_id = widget.resolved_id(path).unwrap();
                if traversal.disabled {
                    if let Some(value) = model_value {
                        insert_runtime_entry(
                            &mut runtime_caches.disabled_input_presentations,
                            resolved_id,
                            DisabledInputPresentation {
                                model_value: CachedInputModel::new(value),
                                is_password,
                                visible_w,
                                visible_h: Self::visible_input_height(layout, traversal.spacing),
                                limits: A::input_limits(resolved_id, InputKind::TextInput)
                                    .clamp_to_hard_caps(),
                            },
                            "disabled input presentations",
                        )?;
                    }
                    return Ok(());
                }
                runtime_caches.input_order.push(resolved_id);
                insert_runtime_entry(
                    &mut runtime_caches.inputs,
                    resolved_id,
                    InputRuntime {
                        model_value: model_value.map(CachedInputModel::new),
                        on_change: input_change.unwrap(),
                        on_submit,
                        is_password,
                        is_multiline: false,
                        leading_text_inset: hint.map_or(0.0, |hint| hint.leading_text_inset),
                        visible_w,
                        visible_h: Self::visible_input_height(layout, traversal.spacing),
                        limits: A::input_limits(resolved_id, InputKind::TextInput)
                            .clamp_to_hard_caps(),
                    },
                    "inputs",
                )?;
                if let Some(suggestions) = widget.search_suggestions() {
                    let query = sources
                        .input_states
                        .get(&resolved_id)
                        .map(crate::input_state::InputWidgetState::text)
                        .unwrap_or_default();
                    let mut runtime = SearchRuntime::new(&suggestions, &query);
                    runtime.combo_box = true;
                    runtime.refresh_results(&query);
                    normalize_search_hover(widget_states, resolved_id, runtime.results.len());
                    insert_runtime_entry(
                        &mut runtime_caches.searches,
                        resolved_id,
                        runtime,
                        "combo boxes",
                    )?;
                }
            }
            Widget::FileTree {
                model,
                options,
                on_event,
                ..
            } => {
                let owner = widget.resolved_id(path).unwrap();
                let viewport_height = layout.map_or(0.0, |layout| layout.size.height);
                if let Some(state) = widget_states
                    .get_mut(&owner)
                    .and_then(WidgetState::as_file_tree_mut)
                {
                    state.scroll.set_geometry(
                        crate::file_tree::geometry::Viewport::content_height(model.rows().len()),
                        viewport_height,
                    );
                    let previous = state.active;
                    state.active = previous
                        .and_then(|key| model.replacement(key))
                        .or_else(|| {
                            options
                                .selected
                                .filter(|&key| model.enabled_index(key).is_some())
                        })
                        .or_else(|| model.first_enabled());
                    let index = state.active.and_then(|key| model.enabled_index(key));
                    if (previous != state.active || state.active_index != index)
                        && let Some(index) = index
                    {
                        state.reveal(index);
                    }
                    state.active_index = index;
                }
                if !traversal.disabled {
                    insert_runtime_entry(
                        &mut runtime_caches.file_trees,
                        owner,
                        FileTreeRuntime {
                            model: model.clone(),
                            on_event: on_event.clone(),
                        },
                        "file trees",
                    )?;
                    for row in model.rows().iter().filter(|row| row.enabled) {
                        let key = model.row_item(*row).key();
                        let id = crate::widget::resolve_file_tree_row_id(owner, key);
                        insert_runtime_entry(
                            &mut runtime_caches.file_tree_targets,
                            id,
                            (owner, key),
                            "file tree row targets",
                        )?;
                    }
                }
            }
            _ if traversal.disabled => {}
            Widget::Badge { badge, .. } => {
                if let Some(message) = badge.message() {
                    let id = widget.resolved_id(path).unwrap();
                    insert_runtime_entry(
                        &mut runtime_caches.buttons,
                        id,
                        message.clone(),
                        "badge actions",
                    )?;
                    if badge.is_link() {
                        // This set is the existing narrow Enter-only link policy.
                        runtime_caches.breadcrumb_links.insert(id);
                    }
                }
            }
            Widget::Button { on_press, .. } | Widget::ButtonContent { on_press, .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.buttons,
                    widget.keyboard_focus_id(path).unwrap(),
                    on_press.clone(),
                    "buttons",
                )?;
            }
            Widget::TextArea { on_submit, .. } | Widget::TextAreaWith { on_submit, .. } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                runtime_caches.input_order.push(resolved_id);
                insert_runtime_entry(
                    &mut runtime_caches.inputs,
                    resolved_id,
                    InputRuntime {
                        on_change: input_change.unwrap(),
                        on_submit: on_submit.clone(),
                        is_password: false,
                        is_multiline: true,
                        model_value: None,
                        leading_text_inset: 0.0,
                        visible_w: Self::visible_input_width(layout, traversal.spacing, 0.0),
                        visible_h: Self::visible_input_height(layout, traversal.spacing),
                        limits: A::input_limits(resolved_id, InputKind::TextArea)
                            .clamp_to_hard_caps(),
                    },
                    "inputs",
                )?;
            }
            Widget::SearchBar { on_submit, .. } | Widget::SearchBarWith { on_submit, .. } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                runtime_caches.input_order.push(resolved_id);
                insert_runtime_entry(
                    &mut runtime_caches.inputs,
                    resolved_id,
                    InputRuntime {
                        on_change: input_change.unwrap(),
                        on_submit: on_submit.clone(),
                        is_password: false,
                        is_multiline: false,
                        leading_text_inset: SEARCH_BAR_LEADING_TEXT_INSET,
                        model_value: None,
                        visible_w: Self::visible_input_width(
                            layout,
                            traversal.spacing,
                            SEARCH_BAR_LEADING_TEXT_INSET,
                        ),
                        visible_h: Self::visible_input_height(layout, traversal.spacing),
                        limits: A::input_limits(resolved_id, InputKind::SearchBar)
                            .clamp_to_hard_caps(),
                    },
                    "inputs",
                )?;
                if let Some(suggestions) = widget.search_suggestions() {
                    // The live query text lives in the input state; this cache
                    // must follow the overlay collector's deterministic rank.
                    let query = sources
                        .input_states
                        .get(&resolved_id)
                        .map(crate::input_state::InputWidgetState::text)
                        .unwrap_or_default();
                    let runtime = SearchRuntime::new(&suggestions, &query);
                    normalize_search_hover(widget_states, resolved_id, runtime.results.len());
                    insert_runtime_entry(
                        &mut runtime_caches.searches,
                        resolved_id,
                        runtime,
                        "searches",
                    )?;
                }
            }
            Widget::Checkbox { checked, .. } | Widget::CheckboxWith { checked, .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.checkboxes,
                    widget.keyboard_focus_id(path).unwrap(),
                    ToggleRuntime {
                        on_change: match widget {
                            Widget::Checkbox { on_change, .. } => {
                                crate::ChangeCallback::from_function(*on_change)
                            }
                            Widget::CheckboxWith { on_change, .. } => on_change.clone(),
                            _ => unreachable!(),
                        },
                        checked: *checked,
                    },
                    "checkboxes",
                )?;
            }
            Widget::Switch { checked, .. } | Widget::SwitchWith { checked, .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.switches,
                    widget.keyboard_focus_id(path).unwrap(),
                    ToggleRuntime {
                        on_change: match widget {
                            Widget::Switch { on_change, .. } => {
                                crate::ChangeCallback::from_function(*on_change)
                            }
                            Widget::SwitchWith { on_change, .. } => on_change.clone(),
                            _ => unreachable!(),
                        },
                        checked: *checked,
                    },
                    "switches",
                )?;
            }
            Widget::Radio { .. } | Widget::RadioWith { .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.radios,
                    widget.keyboard_focus_id(path).unwrap(),
                    match widget {
                        Widget::Radio { on_select, .. } => {
                            crate::ChangeCallback::from_zero_argument(*on_select)
                        }
                        Widget::RadioWith { on_select, .. } => on_select.clone(),
                        _ => unreachable!(),
                    },
                    "radios",
                )?;
            }
            Widget::Slider {
                value,
                min,
                max,
                step,
                ..
            }
            | Widget::SliderWith {
                value,
                min,
                max,
                step,
                ..
            } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                insert_runtime_entry(
                    &mut runtime_caches.sliders,
                    resolved_id,
                    SliderRuntime {
                        on_change: match widget {
                            Widget::Slider { on_change, .. } => {
                                crate::ChangeCallback::from_function(*on_change)
                            }
                            Widget::SliderWith { on_change, .. } => on_change.clone(),
                            _ => unreachable!(),
                        },
                        generation: 0,
                        value: *value,
                        min: *min,
                        max: *max,
                        step: *step,
                    },
                    "sliders",
                )?;
            }
            Widget::Counter { config, .. } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                insert_runtime_entry(
                    &mut runtime_caches.counters,
                    resolved_id,
                    CounterRuntimeEntry {
                        config: config.clone(),
                        generation: 0,
                    },
                    "counters",
                )?;
            }
            Widget::Select {
                options,
                selected_index,
                on_change,
                ..
            } => {
                insert_runtime_entry(
                    &mut runtime_caches.selects,
                    widget.resolved_id(path).unwrap(),
                    SelectRuntime {
                        on_change: crate::ChangeCallback::from_function(*on_change),
                        selected_index: *selected_index,
                        option_count: options.len(),
                    },
                    "selects",
                )?;
            }
            Widget::SelectWith {
                options,
                selected_index,
                on_change,
                ..
            } => {
                insert_runtime_entry(
                    &mut runtime_caches.selects,
                    widget.resolved_id(path).unwrap(),
                    SelectRuntime {
                        on_change: on_change.clone(),
                        selected_index: *selected_index,
                        option_count: options.len(),
                    },
                    "selects",
                )?;
            }
            Widget::DropdownMenu { entries, .. } => {
                let id = widget.resolved_id(path).unwrap();
                let runtime = DropdownMenuRuntime::from_widget(widget, path, entries);
                runtime.validate_entry_identities(id)?;
                for (focus_id, item) in runtime.item_focus_entries(id) {
                    insert_runtime_entry(
                        &mut runtime_caches.dropdown_menu_items,
                        focus_id,
                        item,
                        "dropdown menu items",
                    )?;
                }
                insert_runtime_entry(
                    &mut runtime_caches.dropdown_menus,
                    id,
                    runtime,
                    "dropdown menus",
                )?;
            }
            Widget::Avatar {
                entries: Some(entries),
                ..
            } => {
                let id = widget.resolved_id(path).unwrap();
                let runtime = DropdownMenuRuntime::from_trigger(id, entries);
                runtime.validate_entry_identities(id)?;
                for (focus_id, item) in runtime.item_focus_entries(id) {
                    insert_runtime_entry(
                        &mut runtime_caches.dropdown_menu_items,
                        focus_id,
                        item,
                        "avatar menu items",
                    )?;
                }
                insert_runtime_entry(
                    &mut runtime_caches.dropdown_menus,
                    id,
                    runtime,
                    "avatar menus",
                )?;
                // Keyed virtual children are first materialized after the initial
                // state pass. Seed only at this enabled interaction boundary.
                widget_states
                    .entry(id)
                    .or_insert_with(|| WidgetState::DropdownMenu(Default::default()));
            }
            Widget::Menubar { model, .. } => {
                menubar_runtime::collect(
                    runtime_caches,
                    widget_states,
                    model,
                    widget.resolved_id(path).unwrap(),
                    traversal.node,
                    sources.taffy,
                )?;
            }
            Widget::Breadcrumb { model, .. } => {
                use crate::widgets::breadcrumb::geometry::{
                    BreadcrumbTarget, plan_for_node, target_entries, target_id,
                };
                let owner = widget.resolved_id(path).unwrap();
                let mut focus = Vec::new();
                if let Some(plan) = traversal
                    .node
                    .and_then(|node| plan_for_node(sources.taffy, node))
                {
                    runtime_caches.breadcrumb_owners.insert(
                        owner,
                        breadcrumb_runtime::BreadcrumbRuntime {
                            levels: model
                                .items()
                                .iter()
                                .map(|item| crate::widgets::breadcrumb::item_id(owner, item.key()))
                                .collect(),
                            hidden: plan
                                .hidden
                                .clone()
                                .map(|index| {
                                    crate::widgets::breadcrumb::item_id(
                                        owner,
                                        model.items()[index].key(),
                                    )
                                })
                                .collect(),
                        },
                    );
                    for slot in &plan.slots {
                        let id = target_id(owner, model, slot.target);
                        if let Some(entries) = target_entries(model, &plan, slot.target) {
                            let runtime = DropdownMenuRuntime::from_trigger(id, entries);
                            runtime.validate_entry_identities(id)?;
                            for (focus_id, item) in runtime.item_focus_entries(id) {
                                insert_runtime_entry(
                                    &mut runtime_caches.dropdown_menu_items,
                                    focus_id,
                                    item,
                                    "breadcrumb menu items",
                                )?;
                            }
                            insert_runtime_entry(
                                &mut runtime_caches.dropdown_menus,
                                id,
                                runtime,
                                "breadcrumb menus",
                            )?;
                            widget_states
                                .entry(id)
                                .or_insert_with(|| WidgetState::DropdownMenu(Default::default()));
                            focus.push(id);
                        } else if let BreadcrumbTarget::Item(index) = slot.target
                            && let Some(message) = model.items()[index].message()
                        {
                            insert_runtime_entry(
                                &mut runtime_caches.buttons,
                                id,
                                message.clone(),
                                "breadcrumb links",
                            )?;
                            runtime_caches.breadcrumb_links.insert(id);
                            focus.push(id);
                        }
                    }
                }
                runtime_caches.breadcrumb_focus.insert(owner, focus);
            }
            Widget::Accordion { on_toggle, .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.accordions,
                    widget.keyboard_focus_id(path).unwrap(),
                    on_toggle.clone(),
                    "accordions",
                )?;
            }
            Widget::TabBar { .. } | Widget::TabBarWith { .. } | Widget::TabBarConfigured { .. } => {
                let view = widget.tab_bar_view().unwrap();
                let resolved_id = widget.resolved_id(path).unwrap();
                let focus_ids = (0..view.items.len())
                    .filter_map(|index| widget.tab_focus_id(path, index))
                    .collect::<Vec<_>>();
                for (index, focus_id) in focus_ids.iter().copied().enumerate() {
                    if view.items.get(index).unwrap().disabled {
                        continue;
                    }
                    insert_runtime_entry(
                        &mut runtime_caches.tab_items,
                        focus_id,
                        TabFocusRuntime {
                            parent_id: resolved_id,
                            index,
                        },
                        "tab items",
                    )?;
                }
                insert_runtime_entry(
                    &mut runtime_caches.tabs,
                    resolved_id,
                    TabRuntime {
                        on_change: match widget {
                            Widget::TabBar { on_change, .. } => {
                                crate::ChangeCallback::from_function(*on_change)
                            }
                            Widget::TabBarWith { on_change, .. }
                            | Widget::TabBarConfigured { on_change, .. } => on_change.clone(),
                            _ => unreachable!(),
                        },
                        tab_count: view.items.len(),
                        focus_ids,
                        disabled: view.items.iter().map(|item| item.disabled).collect(),
                        orientation: view.options.orientation,
                    },
                    "tab bars",
                )?;
            }
            Widget::Dialog {
                on_confirm,
                on_cancel,
                ..
            } => {
                if let Some(cancel_id) = widget.dialog_action_focus_id(path, DialogAction::Cancel) {
                    insert_runtime_entry(
                        &mut runtime_caches.buttons,
                        cancel_id,
                        on_cancel.clone(),
                        "buttons",
                    )?;
                }
                if let Some(confirm_id) = widget.dialog_action_focus_id(path, DialogAction::Confirm)
                {
                    insert_runtime_entry(
                        &mut runtime_caches.buttons,
                        confirm_id,
                        on_confirm.clone(),
                        "buttons",
                    )?;
                }
            }
            Widget::Toast {
                on_dismiss: Some(msg),
                ..
            } => {
                insert_runtime_entry(
                    &mut runtime_caches.toast_dismiss,
                    widget.resolved_id(path).unwrap(),
                    msg.clone(),
                    "toast dismiss callbacks",
                )?;
            }
            Widget::ToastWith { spec, .. } => {
                let id = widget.resolved_id(path).unwrap();
                if let Some(message) = &spec.on_dismiss {
                    insert_runtime_entry(
                        &mut runtime_caches.toast_dismiss,
                        id,
                        message.clone(),
                        "toast dismiss callbacks",
                    )?;
                }
                if let Some(action) = spec
                    .content
                    .action_props
                    .as_ref()
                    .filter(|action| !action.disabled)
                {
                    insert_runtime_entry(
                        &mut runtime_caches.toast_actions,
                        id,
                        action.on_press.clone(),
                        "toast actions",
                    )?;
                }
            }
            Widget::PointerRegion { config, .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.pointer_regions,
                    widget.resolved_id(path).unwrap(),
                    PointerRegionRuntime {
                        on_pointer: ChangeCallback::from_function(config.on_pointer),
                        on_hover: config.on_hover.map(ChangeCallback::from_function),
                        capture_on_press: config.capture_on_press,
                        drag_source: config.drag_source.map(Into::into),
                        drop_target: config.drop_target.map(Into::into),
                        drag_badge: config.drag_badge.clone(),
                    },
                    "pointer regions",
                )?;
            }
            Widget::PointerRegionWith { config, .. } => {
                insert_runtime_entry(
                    &mut runtime_caches.pointer_regions,
                    widget.resolved_id(path).unwrap(),
                    PointerRegionRuntime {
                        on_pointer: config.on_pointer.clone(),
                        on_hover: config.on_hover.clone(),
                        capture_on_press: config.capture_on_press,
                        drag_source: config.drag_source.clone(),
                        drop_target: config.drop_target.clone(),
                        drag_badge: config.drag_badge.clone(),
                    },
                    "pointer regions",
                )?;
            }
            Widget::ScrollView { .. } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                if let Some(layout) = layout
                    && let Some(ws) = widget_states.get_mut(&resolved_id)
                    && let Some(s) = ws.as_scroll_mut()
                    && let Some(child_node) = Self::first_child(traversal.node, sources.taffy)
                    && let Ok(child_layout) = sources.taffy.layout(child_node)
                {
                    s.set_geometry(child_layout.size.height, layout.size.height);
                }
            }
            Widget::Table { model, options, .. } => {
                sync_table_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    model,
                    options,
                    layout,
                    path,
                )?;
            }
            Widget::InteractiveVirtualListContent {
                item_height, items, ..
            }
            | Widget::InteractiveVirtualListContentWith {
                item_height, items, ..
            } => {
                sync_virtual_list_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    VListRuntime {
                        on_select: widget.virtual_on_select(),
                        item_height: *item_height,
                        item_count: items.len(),
                    },
                )?;
            }
            Widget::VirtualList {
                item_height,
                item_count,
                on_select,
                ..
            }
            | Widget::VirtualListContent {
                item_height,
                item_count,
                on_select,
                ..
            } => {
                sync_virtual_list_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    VListRuntime {
                        on_select: ChangeCallback::from_function(*on_select),
                        item_height: *item_height,
                        item_count: *item_count,
                    },
                )?;
            }
            Widget::VirtualListWithSelection {
                item_height,
                item_count,
                ..
            }
            | Widget::VirtualListContentWithSelection {
                item_height,
                item_count,
                ..
            }
            | Widget::VirtualListWith {
                item_height,
                item_count,
                ..
            }
            | Widget::VirtualListContentWith {
                item_height,
                item_count,
                ..
            } => match widget.virtual_selection().unwrap() {
                VirtualSelectionWith::Single(on_select) => sync_virtual_list_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    VListRuntime {
                        on_select,
                        item_height: *item_height,
                        item_count: *item_count,
                    },
                )?,
                selection => {
                    let (selected, on_change, on_activate) = virtual_multi_callbacks(selection);
                    let id = widget.resolved_id(path).unwrap();
                    sync_virtual_multi_selection_runtime(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        id,
                        layout,
                        selected,
                        VirtualMultiSelectionRuntime {
                            on_change,
                            on_activate,
                            item_count: *item_count,
                            item_height: *item_height,
                            layout: VirtualMultiSelectionLayout::List,
                            geometry: None,
                        },
                    )?
                }
            },
            Widget::InteractiveCarouselView { items, config, .. }
            | Widget::InteractiveCarouselViewWith { items, config, .. } => {
                sync_carousel_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    CarouselRuntime {
                        on_select: widget.virtual_on_select(),
                        item_count: items.len(),
                        config: config.clone(),
                    },
                )?;
            }
            Widget::CarouselView {
                item_count, config, ..
            }
            | Widget::CarouselViewWith {
                item_count, config, ..
            } => {
                sync_carousel_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    CarouselRuntime {
                        on_select: widget.virtual_on_select(),
                        item_count: *item_count,
                        config: config.clone(),
                    },
                )?;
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
                let geometry = items.grid_geometry(*columns, *item_height);
                if let Some(VirtualSelectionWith::Multiple {
                    selected,
                    on_change,
                }) = items.selection()
                {
                    sync_virtual_multi_selection_runtime(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        widget.resolved_id(path).unwrap(),
                        layout,
                        selected,
                        VirtualMultiSelectionRuntime {
                            on_change,
                            on_activate: None,
                            item_count: items.len(),
                            item_height: geometry.item_height(),
                            layout: VirtualMultiSelectionLayout::Grid { columns: *columns },
                            geometry: Some(Rc::new(geometry)),
                        },
                    )?;
                } else {
                    sync_virtual_grid_runtime(
                        runtime_caches,
                        widget_states,
                        widget,
                        layout,
                        path,
                        VGridRuntime {
                            on_select: match items.selection() {
                                Some(VirtualSelectionWith::Single(callback)) => callback,
                                _ => widget.virtual_on_select(),
                            },
                            columns: *columns,
                            item_height: *item_height,
                            item_count: items.len(),
                            geometry,
                            keyed: true,
                        },
                    )?;
                }
            }
            Widget::VirtualGrid {
                columns,
                item_height,
                item_count,
                on_select,
                ..
            }
            | Widget::VirtualGridContent {
                columns,
                item_height,
                item_count,
                on_select,
                ..
            } => {
                sync_virtual_grid_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    VGridRuntime {
                        on_select: ChangeCallback::from_function(*on_select),
                        keyed: false,
                        columns: *columns,
                        item_height: *item_height,
                        item_count: *item_count,
                        geometry: grid_geometry::GridGeometry::new(
                            *item_count,
                            *columns,
                            *item_height,
                            None,
                        ),
                    },
                )?;
            }
            Widget::VirtualGridWithSelection {
                columns,
                item_height,
                item_count,
                ..
            }
            | Widget::VirtualGridContentWithSelection {
                columns,
                item_height,
                item_count,
                ..
            }
            | Widget::VirtualGridWith {
                columns,
                item_height,
                item_count,
                ..
            }
            | Widget::VirtualGridContentWith {
                columns,
                item_height,
                item_count,
                ..
            } => match widget.virtual_selection().unwrap() {
                VirtualSelectionWith::Single(on_select) => sync_virtual_grid_runtime(
                    runtime_caches,
                    widget_states,
                    widget,
                    layout,
                    path,
                    VGridRuntime {
                        on_select,
                        keyed: false,
                        columns: *columns,
                        item_height: *item_height,
                        item_count: *item_count,
                        geometry: grid_geometry::GridGeometry::new(
                            *item_count,
                            *columns,
                            *item_height,
                            None,
                        ),
                    },
                )?,
                selection => {
                    let (selected, on_change, on_activate) = virtual_multi_callbacks(selection);
                    let id = widget.resolved_id(path).unwrap();
                    sync_virtual_multi_selection_runtime(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        id,
                        layout,
                        selected,
                        VirtualMultiSelectionRuntime {
                            on_change,
                            on_activate,
                            item_count: *item_count,
                            item_height: *item_height,
                            layout: VirtualMultiSelectionLayout::Grid { columns: *columns },
                            geometry: None,
                        },
                    )?
                }
            },
            _ => {}
        }

        // Share child/node/path traversal for active and presentation-only
        // metadata. Disabled descendants never enter the registration above.
        match widget {
            Widget::TableOfContents { child, .. } => {
                let child_traversal = if traversal.disabled {
                    traversal
                        .node
                        .and_then(|node| layout_nodes(sources.taffy, node))
                        .map(|nodes| RuntimeMetadataTraversal {
                            node: Some(nodes.content),
                            abs: abs_pos,
                            spacing: traversal.spacing,
                            disabled: true,
                            direction: traversal.direction,
                        })
                } else {
                    sync_table_of_contents_runtime(
                        runtime_caches,
                        widget_states,
                        widget,
                        child,
                        sources.taffy,
                        traversal.node,
                        abs_pos,
                        traversal.spacing,
                        path,
                    )?
                };
                if let Some(child_traversal) = child_traversal {
                    path.push(0);
                    Self::sync_runtime_metadata_impl(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        sources,
                        child,
                        child_traversal,
                        path,
                    )?;
                    path.pop();
                }
            }
            Widget::InteractiveVirtualListContent { .. }
            | Widget::InteractiveVirtualListContentWith { .. }
            | Widget::InteractiveVirtualGridContent { .. }
            | Widget::InteractiveVirtualGridContentWith { .. }
            | Widget::InteractiveCarouselView { .. }
            | Widget::InteractiveCarouselViewWith { .. } => {
                // Disabled collections still need live presentation geometry for
                // painting and state liveness, without registering callbacks.
                if traversal.disabled {
                    let id = widget.resolved_id(path).unwrap();
                    if matches!(
                        widget,
                        Widget::InteractiveVirtualListContent { .. }
                            | Widget::InteractiveVirtualListContentWith { .. }
                    ) {
                        sync_virtual_list_viewport(widget_states, id, layout);
                    }
                    if let Widget::InteractiveCarouselView { items, config, .. }
                    | Widget::InteractiveCarouselViewWith { items, config, .. } = widget
                        && let Some(layout) = layout
                        && let Some(state) = widget_states
                            .get_mut(&id)
                            .and_then(WidgetState::as_carousel_mut)
                    {
                        state.sync_viewport(layout.size.width, config, items.len());
                    }
                }
                if traversal.disabled
                    && let Widget::InteractiveVirtualGridContent {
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
                    } = widget
                {
                    let id = widget.resolved_id(path).unwrap();
                    sync_virtual_grid_viewport(widget_states, id, layout);
                    if let Some(state) = widget_states
                        .get_mut(&id)
                        .and_then(WidgetState::as_vgrid_mut)
                    {
                        items.grid_geometry(*columns, *item_height).clamp(state);
                    }
                }
                Self::sync_interactive_virtual_item_metadata(
                    runtime_caches,
                    widget_states,
                    selection_states,
                    sources,
                    widget,
                    traversal,
                    path,
                )?;
            }
            Widget::Popover {
                anchor,
                content,
                open,
                on_dismiss,
                ..
            } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                if !traversal.disabled
                    && let Some(message) = on_dismiss
                {
                    insert_runtime_entry(
                        &mut runtime_caches.popover_dismiss,
                        resolved_id,
                        message.clone(),
                        "popover dismiss callbacks",
                    )?;
                }
                let node_children = Self::children_for(traversal.node, sources.taffy);
                if let Some(ws) = widget_states.get_mut(&resolved_id)
                    && let Some(popover) = ws.as_popover_mut()
                {
                    popover.set_open(*open && !traversal.disabled);
                    if let Some(anchor_node) = node_children.first().copied()
                        && let Ok(anchor_layout) = sources.taffy.layout(anchor_node)
                    {
                        popover.set_anchor_rect(
                            abs_pos.x + anchor_layout.location.x,
                            abs_pos.y + anchor_layout.location.y,
                            anchor_layout.size.width,
                            anchor_layout.size.height,
                        );
                    }
                }

                if let Some(anchor_node) = node_children.first().copied() {
                    path.push(0);
                    Self::sync_runtime_metadata_impl(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        sources,
                        anchor.as_ref(),
                        RuntimeMetadataTraversal {
                            node: Some(anchor_node),
                            abs: abs_pos,
                            spacing: traversal.spacing,
                            disabled: traversal.disabled,
                            direction: traversal.direction,
                        },
                        path,
                    )?;
                    path.pop();
                }

                if *open
                    && let Some(popup_node) = node_children.get(1).copied()
                    && let Some(content_node) = Self::first_child(Some(popup_node), sources.taffy)
                {
                    path.push(1);
                    Self::sync_runtime_metadata_impl(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        sources,
                        content.as_ref(),
                        RuntimeMetadataTraversal {
                            node: Some(content_node),
                            abs: Point::new(0.0, 0.0),
                            spacing: traversal.spacing,
                            disabled: traversal.disabled,
                            direction: traversal.direction,
                        },
                        path,
                    )?;
                    path.pop();
                }
            }
            Widget::Column { children, .. } | Widget::Row { children, .. } => {
                let node_children = Self::children_for(traversal.node, sources.taffy);
                for (i, child) in children.iter().enumerate() {
                    path.push(i);
                    Self::sync_runtime_metadata_impl(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        sources,
                        child,
                        RuntimeMetadataTraversal {
                            node: node_children.get(i).copied(),
                            abs: abs_pos,
                            spacing: traversal.spacing,
                            disabled: traversal.disabled,
                            direction: traversal.direction,
                        },
                        path,
                    )?;
                    path.pop();
                }
            }
            Widget::Drawer {
                open: true,
                child,
                options,
                on_event,
                ..
            } => {
                if !traversal.disabled {
                    runtime_caches.drawers.insert(
                        widget.resolved_id(path).unwrap(),
                        drawer_runtime::DrawerRuntime::new(*options, on_event.clone()),
                    );
                }
                let panel = traversal.node.and_then(|node| {
                    crate::widget::drawer::DrawerPanel::get(sources.taffy, node, abs_pos)
                });
                path.push(0);
                Self::sync_runtime_metadata_impl(
                    runtime_caches,
                    widget_states,
                    selection_states,
                    sources,
                    child,
                    RuntimeMetadataTraversal {
                        node: panel.as_ref().map(|panel| panel.content_node),
                        abs: panel.map_or(abs_pos, |panel| panel.body_origin()),
                        ..traversal
                    },
                    path,
                )?;
                path.pop();
            }
            Widget::Modal {
                visible: true,
                child,
                ..
            } => {
                use crate::layout::overlay_card::{modal_scroll_id, modal_viewport};
                if let Some(panel) = traversal
                    .node
                    .and_then(|node| modal_viewport(sources.taffy, node, abs_pos))
                {
                    let id = modal_scroll_id(widget.resolved_id(path).unwrap());
                    if traversal.disabled {
                        runtime_caches.disabled_scrolls.insert(id);
                    }
                    let offset = panel.scroll(widget_states, id).offset_y;
                    path.push(0);
                    Self::sync_runtime_metadata_impl(
                        runtime_caches,
                        widget_states,
                        selection_states,
                        sources,
                        child,
                        RuntimeMetadataTraversal {
                            node: Some(panel.document),
                            abs: panel.document_origin(offset),
                            ..traversal
                        },
                        path,
                    )?;
                    path.pop();
                }
            }
            Widget::Container { child, .. }
            | Widget::Accordion { child, .. }
            | Widget::Dialog { child, .. }
            | Widget::Modal {
                visible: false,
                child,
                ..
            }
            | Widget::PointerRegion { child, .. }
            | Widget::PointerRegionWith { child, .. }
            | Widget::ScrollView { child, .. }
            | Widget::Tooltip { child, .. }
            | Widget::TooltipWithKbd { child, .. }
            | Widget::ContextMenu { child, .. }
            | Widget::ContextMenuWith { child, .. } => {
                path.push(0);
                Self::sync_runtime_metadata_impl(
                    runtime_caches,
                    widget_states,
                    selection_states,
                    sources,
                    child.as_ref(),
                    RuntimeMetadataTraversal {
                        node: Self::first_child(traversal.node, sources.taffy),
                        abs: abs_pos,
                        spacing: traversal.spacing,
                        disabled: traversal.disabled,
                        direction: traversal.direction,
                    },
                    path,
                )?;
                path.pop();
            }
            // Active ButtonContent historically owns its child interaction.
            // Presentation-only traversal still needs to reach nested fields.
            Widget::ButtonContent { child, .. } if traversal.disabled => {
                path.push(0);
                Self::sync_runtime_metadata_impl(
                    runtime_caches,
                    widget_states,
                    selection_states,
                    sources,
                    child,
                    RuntimeMetadataTraversal {
                        node: Self::first_child(traversal.node, sources.taffy),
                        abs: abs_pos,
                        spacing: traversal.spacing,
                        disabled: true,
                        direction: traversal.direction,
                    },
                    path,
                )?;
                path.pop();
            }
            _ => {}
        }
        Ok(())
    }

    fn sync_interactive_virtual_item_metadata<Msg: Clone>(
        runtime_caches: &mut WidgetRuntimeCaches<Msg>,
        widget_states: &mut HashMap<u64, WidgetState>,
        selection_states: &mut HashMap<u64, VirtualMultiSelectionState>,
        sources: RuntimeMetadataSources<'_>,
        widget: &Widget<'_, Msg>,
        traversal: RuntimeMetadataTraversal,
        path: &mut Vec<usize>,
    ) -> Result<(), WidgetIdError> {
        let layout = traversal
            .node
            .and_then(|node| sources.taffy.layout(node).ok());
        let size = layout.map_or((260.0, 240.0), |layout| {
            (layout.size.width, layout.size.height)
        });
        let direction = traversal
            .node
            .and_then(|node| sources.taffy.style(node).ok())
            .map_or(crate::LayoutDirection::default(), |style| {
                match style.direction {
                    Direction::Rtl => crate::LayoutDirection::Rtl,
                    Direction::Ltr => crate::LayoutDirection::Ltr,
                }
            });
        let Some((items, frames)) = crate::render::virtual_items::visible_item_frames(
            widget,
            widget.resolved_id(path).unwrap(),
            size,
            widget_states,
            direction,
        ) else {
            return Ok(());
        };
        for (index, frame) in frames {
            let Some(key) = items.key_at(index) else {
                continue;
            };
            let Some(item) = items.build_item(index) else {
                continue;
            };
            let mut item_tree = TaffyTree::new();
            let node = if breadcrumb_runtime::needs_item_layout(&item) {
                let root = crate::layout::build_layout_tree(&mut item_tree, &item, direction);
                crate::layout::compute_layout_with_renderer(
                    &mut item_tree,
                    root,
                    crate::render::hit_test::virtual_item_physical_size((
                        frame.width(),
                        frame.height(),
                    )),
                    sources.renderer,
                );
                Some(root)
            } else {
                None
            };
            push_interactive_virtual_item_path(path, key);
            let result = seed_visible_item_animations(&item, widget_states, path).and_then(|()| {
                Self::sync_runtime_metadata_impl(
                    runtime_caches,
                    widget_states,
                    selection_states,
                    RuntimeMetadataSources {
                        taffy: if node.is_some() {
                            &item_tree
                        } else {
                            sources.taffy
                        },
                        ..sources
                    },
                    &item,
                    RuntimeMetadataTraversal {
                        node,
                        abs: Point::new(0.0, 0.0),
                        spacing: 8.0,
                        disabled: traversal.disabled,
                        direction,
                    },
                    path,
                )
            });
            pop_interactive_virtual_item_path(path);
            result?;
        }
        Ok(())
    }

    fn visible_input_width(
        layout: Option<&taffy::tree::Layout>,
        spacing: f32,
        leading_text_inset: f32,
    ) -> f32 {
        layout
            .map(|layout| (layout.size.width - spacing * 4.0 - leading_text_inset).max(1.0))
            .unwrap_or((260.0 - leading_text_inset).max(24.0))
    }

    fn visible_input_height(layout: Option<&taffy::tree::Layout>, spacing: f32) -> f32 {
        layout
            .map(|layout| (layout.size.height - spacing * 2.0).max(1.0))
            .unwrap_or(18.0)
    }

    fn sync_input_buffers(&mut self) {
        let theme = A::theme_for(&self.app_state);
        let focused_input = self.focused_input_id();
        let mut fs = self.font_system.borrow_mut();

        let presentations = self
            .runtime_caches
            .inputs
            .iter()
            .map(|(&id, runtime)| (id, runtime.presentation()))
            .chain(
                self.runtime_caches
                    .disabled_input_presentations
                    .iter()
                    .map(|(&id, runtime)| (id, runtime.presentation())),
            );
        for (id, runtime) in presentations {
            if runtime.model_value.is_some() {
                self.input_states.entry(id).or_insert_with(|| {
                    crate::input_state::InputWidgetState::new_with_limits(&mut fs, runtime.limits)
                });
            }
            let Some(state) = self.input_states.get_mut(&id) else {
                continue;
            };

            let model_replaced = match runtime.sync_model_value(state, &mut fs) {
                Ok(replaced) => replaced,
                Err(error) => {
                    // Model rejection is recoverable and distinct from widget ID
                    // validation; retain the last accepted text and report no text.
                    eprintln!(
                        "rutter: controlled TextInput value rejected; widget_id={id}; error={error}"
                    );
                    false
                }
            };
            if let Some(search) = self.runtime_caches.searches.get_mut(&id)
                && search.combo_box
            {
                search.refresh_results(&state.text());
                if model_replaced
                    && let Some(search_state) = self
                        .widget_states
                        .get_mut(&id)
                        .and_then(WidgetState::as_search_mut)
                {
                    search_state.hovered_option = None;
                }
                normalize_search_hover(&mut self.widget_states, id, search.results.len());
            }
            state.sync_layout(
                &mut fs,
                runtime.visible_w,
                theme.font_body,
                runtime.is_multiline,
            );

            if focused_input == Some(id) && (runtime.model_value.is_none() || model_replaced) {
                state.update_scroll(
                    &mut fs,
                    runtime.visible_w,
                    runtime.visible_h,
                    theme.font_body,
                    runtime.is_password,
                    runtime.is_multiline,
                );
            }
        }
    }

    fn children_for(node: Option<NodeId>, taffy: &TaffyTree<RutterContext>) -> Vec<NodeId> {
        node.and_then(|node| taffy.children(node).ok())
            .unwrap_or_default()
    }

    fn first_child(node: Option<NodeId>, taffy: &TaffyTree<RutterContext>) -> Option<NodeId> {
        Self::children_for(node, taffy).into_iter().next()
    }

    #[cfg(test)]
    fn sync_runtime_metadata_for_test<Msg: Clone>(
        runtime_caches: &mut WidgetRuntimeCaches<Msg>,
        widget_states: &mut HashMap<u64, WidgetState>,
        input_states: &HashMap<u64, crate::input_state::InputWidgetState>,
        taffy: &TaffyTree<RutterContext>,
        widget: &Widget<Msg>,
        root: NodeId,
        spacing: f32,
    ) {
        runtime_caches.clear();
        let mut selection_states = HashMap::new();
        let renderer = crate::render::RichTextRenderer::default();
        Self::sync_runtime_metadata(
            runtime_caches,
            widget_states,
            &mut selection_states,
            RuntimeMetadataSources {
                input_states,
                taffy,
                renderer: &renderer,
            },
            widget,
            Some(root),
            spacing,
        )
        .expect("test runtime metadata requires unique widget IDs");
    }

    pub fn redraw(&mut self, cursor_pos: Point) -> Result<(), RutterRunError> {
        self.try_redraw(cursor_pos)
    }

    pub fn try_redraw(&mut self, cursor_pos: Point) -> Result<(), RutterRunError> {
        self.try_redraw_with_native_menu(cursor_pos, None, None)
    }

    pub(crate) fn try_redraw_with_native_menu(
        &mut self,
        cursor_pos: Point,
        native_menu: Option<crate::render::NativeMenuKind>,
        native_paint_owner: Option<crate::render::NativeMenuKind>,
    ) -> Result<(), RutterRunError> {
        let window = match self.window.as_ref() {
            Some(w) => w.clone(),
            None => return Ok(()),
        };
        let phys = window.surface_size();
        if phys.width == 0 || phys.height == 0 {
            return Ok(());
        }

        self.maybe_snapshot();
        self.try_ensure_widget_states()?;
        self.try_ensure_layout(phys)?;
        let _ = self.prepare_drawer_preview(phys);
        let drawer_preview = self
            .drawer_capture
            .as_ref()
            .and_then(drawer_runtime::DrawerCapture::preview_tree);

        let theme = A::theme_for(&self.app_state);
        let widget_tree = A::view(&mut self.app_state);
        validate_runtime_reconstruction(self.widget_id_snapshot.as_ref(), &widget_tree)?;
        let lc = Point::new(
            cursor_pos.x / self.scale_factor,
            cursor_pos.y / self.scale_factor,
        );
        if let Some(adapter) = self.accessibility_adapter.as_mut() {
            adapter.update_if_active(|| {
                crate::accessibility::build_accessibility_update_with_native(
                    &self.taffy,
                    &widget_tree,
                    self.last_root_node,
                    AccessibilityInputs {
                        input_states: &self.input_states,
                        widget_states: &self.widget_states,
                        focused_widget_id: self.focused_widget_id,
                        viewport: (
                            phys.width as f32 / self.scale_factor,
                            phys.height as f32 / self.scale_factor,
                        ),
                        direction: A::locale().direction(),
                    },
                    self.native_menu_layout
                        .as_ref()
                        .filter(|(kind, _)| Some(*kind) == native_menu),
                    Some(self.image_cache.rich_text_renderer()),
                )
            });
        }

        {
            let backend =
                self.graphics_backend
                    .as_mut()
                    .ok_or(GraphicsError::BackendUnavailable {
                        operation: "begin frame",
                    })?;
            let canvas = backend.begin_frame()?;
            prepare_top_level_canvas(canvas, self.surface_config, &theme, self.scale_factor);

            draw_widgets_with_cache_and_custom_state(
                canvas,
                drawer_preview.unwrap_or(&self.taffy),
                self.last_root_node,
                &widget_tree,
                &mut self.font_system.borrow_mut(),
                &mut self.swash_cache,
                lc,
                PaintFocus {
                    widget: self.focused_widget_id,
                    shortcut_hint: self.shortcut_focus_hint,
                },
                &self.input_states,
                &self.widget_states,
                &self.custom_widget_states,
                &mut self.font_cache,
                &mut self.text_cache,
                &mut self.image_cache,
                self.cursor_blink.is_visible(),
                &theme,
                self.scale_factor,
                native_paint_owner,
                self.native_menu_layout
                    .as_ref()
                    .filter(|(kind, _)| Some(*kind) == native_menu),
            );
            if let Some(badge) = &self.active_drag_badge {
                crate::render::drag_badge::draw_drag_badge(
                    canvas,
                    badge,
                    self.last_mouse_pos,
                    (
                        phys.width as f32 / self.scale_factor,
                        phys.height as f32 / self.scale_factor,
                    ),
                    &mut self.font_cache,
                );
            }
        }

        let backend = self
            .graphics_backend
            .as_mut()
            .ok_or(GraphicsError::BackendUnavailable {
                operation: "end frame",
            })?;
        backend.end_frame()?;
        Ok(())
    }

    pub(crate) fn try_redraw_native_menu(
        &mut self,
        backend: &mut dyn GraphicsBackend,
        menu: crate::render::NativeMenuKind,
        origin: Point,
    ) -> Result<(), RutterRunError> {
        let parent_size = self
            .window
            .as_ref()
            .ok_or(GraphicsError::BackendUnavailable {
                operation: "painting native menu without a parent window",
            })?
            .surface_size();
        self.try_ensure_widget_states()?;
        self.try_ensure_layout(parent_size)?;
        let theme = A::theme_for(&self.app_state);
        let widget = A::view(&mut self.app_state);
        validate_runtime_reconstruction(self.widget_id_snapshot.as_ref(), &widget)?;
        let scale = backend.window().scale_factor() as f32;
        let canvas = backend.begin_frame()?;
        crate::render::draw_native_menu_with_surfaces(
            canvas,
            &self.taffy,
            self.last_root_node,
            &widget,
            &self.widget_states,
            menu,
            origin,
            (
                parent_size.width as f32 / self.scale_factor,
                parent_size.height as f32 / self.scale_factor,
            ),
            self.last_mouse_pos,
            &mut self.font_cache,
            &mut self.image_cache,
            &theme,
            scale,
            A::locale().direction(),
            self.native_menu_layout
                .as_ref()
                .map(|(_, surfaces)| surfaces.as_slice()),
        );
        backend.end_frame()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/theme_propagation_engine_unit_tests.rs"]
mod theme_propagation_tests;

#[cfg(test)]
#[path = "../../tests/unit/context_menu_engine_unit_tests.rs"]
mod context_menu_tests;

#[cfg(test)]
#[path = "../../tests/unit/dropdown_menu_engine_unit_tests.rs"]
mod dropdown_menu_tests;

#[cfg(test)]
#[path = "../../tests/unit/controlled_text_input_engine_unit_tests.rs"]
mod controlled_text_input_tests;

#[cfg(test)]
#[path = "../../tests/unit/widget_spacing_engine_unit_tests.rs"]
mod widget_spacing_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::HashSet};

    use crate::layout::build_taffy_tree;
    use crate::widget::{DialogAction, DialogPosition, InputState};
    use crate::widgets::table_of_contents::HeadingLevel;
    use cosmic_text::FontSystem;

    fn fs() -> Rc<RefCell<FontSystem>> {
        Rc::new(RefCell::new(FontSystem::new()))
    }

    fn base_style(width: f32, height: f32) -> Style {
        Style {
            size: taffy::geometry::Size {
                width: taffy::style::Dimension::length(width),
                height: taffy::style::Dimension::length(height),
            },
            ..Style::default()
        }
    }

    #[test]
    fn custom_runtime_state_survives_reorder_and_retires_after_removal() {
        let mut states = HashMap::from([(71, CustomWidgetState::default())]);
        states.get_mut(&71).unwrap().replace_bytes(&[9]).unwrap();

        reconcile_custom_widget_states(&mut states, &HashSet::from([71, 88]));
        assert_eq!(states.get(&71).unwrap().bytes(), &[9]);
        assert!(states.contains_key(&88));

        reconcile_custom_widget_states(&mut states, &HashSet::from([88]));
        assert!(!states.contains_key(&71));
    }

    #[test]
    fn live_clock_detection_traverses_button_content() {
        let widget = Widget::ButtonContent {
            label: "Live UTC time",
            child: Box::new(Widget::clock(
                crate::TimeZone::UTC,
                base_style(240.0, 40.0),
                "UTC clock",
            )),
            on_press: Msg::Submit,
            style: base_style(240.0, 40.0),
            color: None,
            variant: crate::widget::ButtonVariant::Ghost,
        };

        assert!(contains_live_clock(&widget));
    }

    #[test]
    fn search_runtime_refreshes_ranked_results_after_text_changes() {
        let items = ["Matrix", "O Senhor dos Anéis", "Star Wars"];
        let suggestions =
            crate::SearchSuggestions::new(&items, SearchMatcher::Fuzzy, 5, Some(Msg::Usize))
                .unwrap();
        let mut runtime = SearchRuntime::new(&suggestions.into(), "matrix");

        assert_eq!(runtime.results[0].index, 0);
        runtime.refresh_results("senhor");
        assert_eq!(runtime.results[0].index, 1);
        runtime.refresh_results("");
        assert!(runtime.results.is_empty());
    }

    #[test]
    fn search_input_width_reserves_the_leading_icon_inset() {
        let regular = RutterEngine::<DummyApp>::visible_input_width(None, 8.0, 0.0);
        let search =
            RutterEngine::<DummyApp>::visible_input_width(None, 8.0, SEARCH_BAR_LEADING_TEXT_INSET);

        assert_eq!(regular - search, SEARCH_BAR_LEADING_TEXT_INSET);
    }

    #[test]
    fn search_hover_is_cleared_when_results_shrink() {
        let search_id = 31;
        let mut states = HashMap::from([(
            search_id,
            WidgetState::Search(SearchState {
                hovered_option: Some(4),
                dismissed: false,
            }),
        )]);

        normalize_search_hover(&mut states, search_id, 2);

        let state = states
            .get(&search_id)
            .and_then(WidgetState::as_search)
            .unwrap();
        assert_eq!(state.hovered_option, None);
    }

    #[test]
    fn smooth_scroll_interpolation_reaches_and_clamps_its_destination() {
        let started_at = Instant::now();
        let halfway = smooth_scroll_progress(
            started_at + std::time::Duration::from_millis(125),
            started_at,
        );
        let final_progress = smooth_scroll_progress(
            started_at + std::time::Duration::from_millis(250),
            started_at,
        );

        assert!((halfway - 0.5).abs() < f32::EPSILON);
        assert_eq!(interpolate_scroll_offset(20.0, 120.0, halfway, 80.0), 70.0);
        assert_eq!(
            interpolate_scroll_offset(20.0, 120.0, final_progress, 80.0),
            80.0
        );
        assert_eq!(finite_scroll_offset(f32::NAN), 0.0);
    }

    #[test]
    fn table_of_contents_runtime_maps_focus_entries_to_heading_offsets() {
        let document: Widget<'_, Msg> = Widget::Column {
            style: Style::default(),
            children: vec![
                Widget::heading(HeadingLevel::H1, "Overview", base_style(320.0, 36.0)),
                Widget::Spacer {
                    style: base_style(320.0, 296.0),
                },
                Widget::heading(HeadingLevel::H2, "Installation", base_style(320.0, 32.0)),
            ],
        };
        let widget =
            Widget::table_of_contents("Contents", document, base_style(320.0, 220.0)).with_id(41);
        let mut states = HashMap::from([(41, WidgetState::Scroll(ScrollState::default()))]);
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, fs(), &states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(320, 220),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );
        let mut caches = WidgetRuntimeCaches::default();

        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut caches,
            &mut states,
            &HashMap::new(),
            &taffy,
            &widget,
            root,
            DummyApp::theme().spacing,
        );

        let entry_targets = caches
            .table_of_contents_entries
            .values()
            .map(|entry| entry.target_y)
            .collect::<Vec<_>>();
        let state = states.get(&41).and_then(WidgetState::as_scroll).unwrap();

        assert_eq!(caches.table_of_contents_entries.len(), 2);
        assert!(entry_targets.iter().any(|target| *target > 0.0));
        assert!(state.content_height > state.viewport_h);
    }

    #[test]
    fn collapsed_table_of_contents_registers_only_its_accordion_header() {
        let options = crate::TableOfContentsOptions::new(2)
            .unwrap()
            .with_accordion_state(false, Msg::Dismiss);
        let widget = Widget::table_of_contents_with_options(
            "Contents",
            Widget::heading(HeadingLevel::H2, "Overview", base_style(320.0, 36.0)),
            base_style(320.0, 220.0),
            options,
        )
        .with_id(44);
        let mut states = HashMap::from([(44, WidgetState::Scroll(ScrollState::default()))]);
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, fs(), &states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(320, 220),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );
        let mut caches = WidgetRuntimeCaches::default();

        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut caches,
            &mut states,
            &HashMap::new(),
            &taffy,
            &widget,
            root,
            DummyApp::theme().spacing,
        );

        let header = widget.table_of_contents_accordion_focus_id(&[]).unwrap();
        assert!(caches.accordions.contains_key(&header));
        assert!(caches.table_of_contents_entries.is_empty());
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Str(String),
        Float(f32),
        Float64(f64),
        Integer(i64),
        Usize(usize),
        Indices(Vec<usize>),
        Submit,
        Dismiss,
    }

    #[test]
    fn disabled_controls_keep_ids_but_leave_focus_order_and_runtime_callbacks() {
        fn controls(disabled: bool) -> Widget<'static, Msg> {
            Widget::Column {
                style: Style::default(),
                children: vec![
                    Widget::Button {
                        text: "Launch",
                        on_press: Msg::Submit,
                        style: base_style(120.0, 40.0),
                        color: None,
                        variant: crate::widget::ButtonVariant::Primary,
                    }
                    .enabled(!disabled),
                    Widget::slider(
                        0.5,
                        0.0,
                        1.0,
                        0.1,
                        Msg::Float,
                        base_style(120.0, 40.0),
                        "Level",
                    )
                    .with_id(43)
                    .enabled(!disabled),
                    Widget::text_input(
                        Msg::Str,
                        None,
                        base_style(120.0, 40.0),
                        "Name",
                        "",
                        InputState::Idle,
                        None,
                        false,
                    )
                    .with_id(44)
                    .enabled(!disabled),
                    Widget::select(
                        &["One", "Two"],
                        0,
                        Msg::Usize,
                        base_style(120.0, 40.0),
                        "Pick",
                        "",
                    )
                    .with_id(45)
                    .enabled(!disabled),
                    Widget::TabBar {
                        id: 46,
                        tabs: &["A", "B"],
                        active: 0,
                        on_change: Msg::Usize,
                        style: base_style(120.0, 40.0),
                    }
                    .enabled(!disabled),
                    Widget::Checkbox {
                        checked: false,
                        on_change: |_| Msg::Submit,
                        label: "Accept",
                        style: base_style(120.0, 40.0),
                    }
                    .enabled(!disabled),
                    Widget::Switch {
                        checked: false,
                        on_change: |_| Msg::Submit,
                        style: base_style(120.0, 40.0),
                    }
                    .enabled(!disabled),
                    Widget::counter(2, 0, 5, 1, Msg::Integer, base_style(120.0, 40.0), "Count")
                        .with_id(47)
                        .enabled(!disabled),
                    Widget::counter(
                        0.5,
                        0.0,
                        1.0,
                        0.25,
                        Msg::Float64,
                        base_style(120.0, 40.0),
                        "Amount",
                    )
                    .with_id(48)
                    .enabled(!disabled),
                ],
            }
        }
        let enabled = controls(false);
        let disabled = controls(true);
        let enabled_snapshot = validate_widget_id_snapshot(&enabled).unwrap();
        let disabled_snapshot = validate_widget_id_snapshot(&disabled).unwrap();
        enabled_snapshot
            .validate_transition_to(&disabled_snapshot)
            .unwrap();
        let mut focus_order = Vec::new();
        collect_focus_order(&enabled, &mut focus_order);
        assert!(!focus_order.is_empty());
        assert_eq!(focus_order.iter().filter(|&&id| id == 47).count(), 1);
        assert_eq!(focus_order.iter().filter(|&&id| id == 48).count(), 1);
        let mut disabled_order = Vec::new();
        collect_focus_order(&disabled, &mut disabled_order);
        assert!(disabled_order.is_empty());

        let mut taffy = TaffyTree::new();
        let states = HashMap::new();
        let root = build_taffy_tree(&mut taffy, &enabled, fs(), &states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(300, 300),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );
        let mut caches = WidgetRuntimeCaches::default();
        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut caches,
            &mut HashMap::new(),
            &HashMap::new(),
            &taffy,
            &enabled,
            root,
            DummyApp::theme().spacing,
        );
        caches.focus_order.clone_from(&focus_order);
        assert!(matches!(
            caches.counters.get(&47).map(|counter| &counter.config),
            Some(CounterConfig::Integer(_))
        ));
        assert!(matches!(
            caches.counters.get(&48).map(|counter| &counter.config),
            Some(CounterConfig::Float(_))
        ));
        assert_eq!(caches.counters.len(), 2);
        assert!(runtime_focus_is_live(&caches, 47));
        assert!(runtime_focus_is_live(&caches, 48));

        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut caches,
            &mut HashMap::new(),
            &HashMap::new(),
            &taffy,
            &disabled,
            root,
            DummyApp::theme().spacing,
        );
        assert!(caches.buttons.is_empty());
        assert!(caches.sliders.is_empty());
        assert!(caches.inputs.is_empty());
        assert!(caches.selects.is_empty());
        assert!(caches.tabs.is_empty());
        assert!(caches.checkboxes.is_empty());
        assert!(caches.switches.is_empty());
        assert!(caches.counters.is_empty());
        assert!(!runtime_focus_is_live(&caches, 47));
        assert!(!runtime_focus_is_live(&caches, 48));
        assert!(!runtime_focus_is_live(&caches, 43));
        assert!(!runtime_focus_is_live(&caches, 44));
        let mut states = HashMap::from([(
            45,
            WidgetState::Select(SelectState {
                is_open: true,
                hovered_option: Some(1),
            }),
        )]);
        close_inactive_selects(&caches, &mut states);
        let select = states.get(&45).and_then(WidgetState::as_select).unwrap();
        assert!(!select.is_open);
        assert!(select.hovered_option.is_none());
    }

    struct DummyApp;

    impl AppLogic for DummyApp {
        type State = ();
        type Message = Msg;

        fn new(_: &mut FontSystem) -> Self::State {}

        fn view<'a>(_: &'a mut Self::State) -> Widget<'a, Self::Message> {
            Widget::Spacer {
                style: Style::default(),
            }
        }

        fn update(_: &mut Self::State, _: Self::Message, _: &mut Clipboard) {}
    }

    #[test]
    fn runtime_metadata_collects_callbacks_and_layout_props() {
        let widget = Widget::Column {
            children: vec![
                Widget::TextInput {
                    id: 1,
                    model_value: None,
                    on_change: Msg::Str,
                    on_submit: Some(Msg::Submit),
                    style: base_style(200.0, 40.0),
                    label: "",
                    placeholder: "",
                    state: InputState::Idle,
                    error_msg: None,
                    is_password: true,
                },
                Widget::Slider {
                    id: 2,
                    value: 25.0,
                    min: 0.0,
                    max: 100.0,
                    step: 5.0,
                    on_change: Msg::Float,
                    style: base_style(240.0, 20.0),
                    label: "",
                },
                Widget::counter(
                    3,
                    -2,
                    8,
                    2,
                    Msg::Integer,
                    base_style(160.0, 40.0),
                    "Quantity",
                )
                .with_id(10),
                Widget::counter(
                    0.5,
                    -1.0,
                    2.0,
                    0.25,
                    Msg::Float64,
                    base_style(160.0, 40.0),
                    "Amount",
                )
                .with_id(11),
                Widget::Select {
                    id: 3,
                    options: &["A", "B"],
                    selected_index: 0,
                    on_change: Msg::Usize,
                    style: base_style(240.0, 40.0),
                    label: "",
                    placeholder: "",
                },
                Widget::TabBar {
                    id: 4,
                    tabs: &["One", "Two"],
                    active: 0,
                    on_change: Msg::Usize,
                    style: base_style(240.0, 40.0),
                },
                Widget::VirtualList {
                    id: 5,
                    item_height: 30.0,
                    item_count: 50,
                    items: &|_| None,
                    on_select: Msg::Usize,
                    style: base_style(240.0, 180.0),
                },
                Widget::VirtualGrid {
                    id: 7,
                    columns: 4,
                    item_height: 64.0,
                    item_count: 60,
                    items: &|_| None,
                    on_select: Msg::Usize,
                    style: base_style(240.0, 192.0),
                },
                Widget::CarouselView {
                    id: 9,
                    item_count: 100,
                    items: Box::new(|_| None),
                    on_select: Msg::Usize,
                    config: crate::CarouselConfig::weighted([1, 6, 1]).unwrap(),
                    style: base_style(240.0, 120.0),
                },
                Widget::Toast {
                    id: 6,
                    visible: true,
                    message: "done",
                    kind: crate::widget::ToastKind::Info,
                    position: crate::widget::ToastPosition::BottomRight,
                    duration_ms: 1000,
                    on_dismiss: Some(Msg::Dismiss),
                },
                Widget::Popover {
                    id: 8,
                    open: false,
                    anchor: Box::new(Widget::Button {
                        text: "Open",
                        on_press: Msg::Dismiss,
                        style: base_style(80.0, 32.0),
                        color: None,
                        variant: crate::widget::ButtonVariant::Ghost,
                    }),
                    content: Box::new(Widget::Spacer {
                        style: base_style(120.0, 80.0),
                    }),
                    on_dismiss: Some(Msg::Dismiss),
                    style: base_style(80.0, 32.0),
                    popup_style: base_style(120.0, 80.0),
                },
            ],
            style: Style::default(),
        };

        let mut widget_states = HashMap::from([
            (5, WidgetState::VList(VirtualListState::default())),
            (7, WidgetState::VGrid(VirtualGridState::default())),
            (9, WidgetState::Carousel(CarouselState::default())),
        ]);
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, fs(), &widget_states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(400, 500),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );

        let mut runtime_caches = WidgetRuntimeCaches::<Msg>::default();
        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut runtime_caches,
            &mut widget_states,
            &HashMap::new(),
            &taffy,
            &widget,
            root,
            DummyApp::theme().spacing,
        );

        assert_eq!(runtime_caches.input_order, vec![1]);
        let input = runtime_caches.inputs.get(&1).unwrap();
        let input_node = taffy.children(root).unwrap()[0];
        let expected_h = RutterEngine::<DummyApp>::visible_input_height(
            taffy.layout(input_node).ok(),
            DummyApp::theme().spacing,
        );
        assert_eq!(input.on_change.call("abc".into()), Msg::Str("abc".into()));
        assert_eq!(input.on_submit, Some(Msg::Submit));
        assert!(input.is_password);
        assert_eq!(input.leading_text_inset, 0.0);
        assert!((input.visible_w - 168.0).abs() < f32::EPSILON);
        assert!((input.visible_h - expected_h).abs() < f32::EPSILON);

        let slider = runtime_caches.sliders.get(&2).unwrap();
        assert_eq!(slider.min, 0.0);
        assert_eq!(slider.max, 100.0);
        assert_eq!(slider.step, 5.0);
        assert_eq!(slider.on_change.call(55.0), Msg::Float(55.0));

        let CounterConfig::Integer(counter) = &runtime_caches.counters.get(&10).unwrap().config
        else {
            panic!("integer counter must preserve its numeric mode");
        };
        assert_eq!(
            (counter.value, counter.min, counter.max, counter.step),
            (3, -2, 8, 2)
        );
        assert_eq!((counter.on_change)(5), Msg::Integer(5));

        let CounterConfig::Float(float_counter) = &runtime_caches.counters.get(&11).unwrap().config
        else {
            panic!("floating-point counter must preserve its numeric mode");
        };
        assert_eq!(
            (
                float_counter.value,
                float_counter.min,
                float_counter.max,
                float_counter.step,
            ),
            (0.5, -1.0, 2.0, 0.25)
        );
        assert_eq!((float_counter.on_change)(0.75), Msg::Float64(0.75));
        assert_eq!(runtime_caches.counters.len(), 2);

        let select = runtime_caches.selects.get(&3).unwrap();
        assert_eq!(select.selected_index, 0);
        assert_eq!(select.option_count, 2);
        assert_eq!(select.on_change.call(1), Msg::Usize(1));

        let tab = runtime_caches.tabs.get(&4).unwrap();
        assert_eq!(tab.tab_count, 2);
        assert_eq!(tab.focus_ids.len(), 2);
        assert_eq!(tab.on_change.call(1), Msg::Usize(1));

        let vlist = runtime_caches.vlists.get(&5).unwrap();
        assert_eq!(vlist.item_height, 30.0);
        assert_eq!(vlist.item_count, 50);
        assert_eq!(vlist.on_select.call(7), Msg::Usize(7));
        assert_eq!(
            widget_states
                .get(&5)
                .and_then(|s| s.as_vlist())
                .map(|s| s.viewport_h),
            Some(180.0)
        );

        let vgrid = runtime_caches.vgrids.get(&7).unwrap();
        assert_eq!(vgrid.columns, 4);
        assert_eq!(vgrid.item_height, 64.0);
        assert_eq!(vgrid.item_count, 60);
        assert_eq!(vgrid.on_select.call(9), Msg::Usize(9));
        assert_eq!(
            widget_states
                .get(&7)
                .and_then(|s| s.as_vgrid())
                .map(|s| (s.viewport_w, s.viewport_h)),
            Some((240.0, 192.0))
        );

        let carousel = runtime_caches.carousels.get(&9).unwrap();
        assert_eq!(carousel.item_count, 100);
        assert_eq!(carousel.on_select.call(11), Msg::Usize(11));
        assert_eq!(
            widget_states
                .get(&9)
                .and_then(WidgetState::as_carousel)
                .map(|state| state.viewport_width),
            Some(240.0)
        );

        assert_eq!(runtime_caches.toast_dismiss.get(&6), Some(&Msg::Dismiss));
        assert_eq!(runtime_caches.popover_dismiss.get(&8), Some(&Msg::Dismiss));
        runtime_caches.clear();
        assert!(runtime_caches.counters.is_empty());
    }

    fn interactive_runtime_button<'a>(index: usize) -> Option<Widget<'a, Msg>> {
        Some(Widget::Button {
            text: "Open",
            on_press: Msg::Usize(index),
            style: base_style(120.0, 40.0),
            color: None,
            variant: crate::ButtonVariant::Primary,
        })
    }

    #[test]
    fn interactive_virtual_runtime_registers_only_visible_keyed_child_callbacks() {
        let keys = [
            crate::VirtualItemKey::new(1).unwrap(),
            crate::VirtualItemKey::new(2).unwrap(),
            crate::VirtualItemKey::new(3).unwrap(),
            crate::VirtualItemKey::new(4).unwrap(),
        ];
        let items = crate::KeyedVirtualItems::try_new(&keys, &interactive_runtime_button).unwrap();
        let widget = Widget::interactive_virtual_list_content(
            40.0,
            items,
            Msg::Usize,
            base_style(120.0, 80.0),
        )
        .with_id(801);
        let mut states = HashMap::from([(
            801,
            WidgetState::VList(VirtualListState {
                viewport_h: 80.0,
                ..Default::default()
            }),
        )]);
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, fs(), &states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(120, 80),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );
        let mut caches = WidgetRuntimeCaches::<Msg>::default();

        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut caches,
            &mut states,
            &HashMap::new(),
            &taffy,
            &widget,
            root,
            DummyApp::theme().spacing,
        );

        let mut messages = caches.buttons.values().cloned().collect::<Vec<_>>();
        messages.sort_by_key(|message| match message {
            Msg::Usize(index) => *index,
            _ => usize::MAX,
        });
        assert_eq!(messages, vec![Msg::Usize(0), Msg::Usize(1), Msg::Usize(2)]);
    }

    #[test]
    fn interactive_virtual_children_follow_their_collection_in_tab_order() {
        let key = crate::VirtualItemKey::new(77).unwrap();
        let keys = [key];
        let items = crate::KeyedVirtualItems::try_new(&keys, &interactive_runtime_button).unwrap();
        let collection = Widget::interactive_virtual_list_content(
            40.0,
            items,
            Msg::Usize,
            base_style(120.0, 80.0),
        )
        .with_id(803);
        let following = Widget::Button {
            text: "Following",
            on_press: Msg::Usize(9),
            style: base_style(120.0, 40.0),
            color: None,
            variant: crate::ButtonVariant::Primary,
        }
        .with_id(804);
        let following_id = following.keyboard_focus_id(&[1]).unwrap();
        let widget = Widget::Column {
            children: vec![collection, following],
            style: Style::default(),
        };
        let states = HashMap::from([(
            803,
            WidgetState::VList(VirtualListState {
                viewport_h: 80.0,
                ..Default::default()
            }),
        )]);
        let mut focus_order = Vec::new();
        collect_focus_order(&widget, &mut focus_order);
        append_interactive_virtual_focus_order(&widget, &states, &mut focus_order, &mut Vec::new());
        let mut child_path = vec![0];
        push_interactive_virtual_item_path(&mut child_path, key);
        let child_id = interactive_runtime_button(0)
            .unwrap()
            .keyboard_focus_id(&child_path)
            .unwrap();

        assert_eq!(focus_order, vec![803, child_id, following_id]);
    }

    #[test]
    fn runtime_metadata_syncs_configured_collection_viewports() {
        let list_selection = [1, 3];
        let grid_selection = [2, 4];
        let widget = Widget::Column {
            children: vec![
                Widget::virtual_list_with_selection(
                    30.0,
                    50,
                    &|_| None,
                    crate::VirtualSelection::multiple(&list_selection, Msg::Indices),
                    base_style(240.0, 180.0),
                )
                .with_id(31),
                Widget::virtual_grid_with_selection(
                    4,
                    64.0,
                    60,
                    &|_| None,
                    crate::VirtualSelection::multiple(&grid_selection, Msg::Indices),
                    base_style(240.0, 192.0),
                )
                .with_id(32),
            ],
            style: Style::default(),
        };
        let mut widget_states = HashMap::from([
            (31, WidgetState::VList(VirtualListState::default())),
            (32, WidgetState::VGrid(VirtualGridState::default())),
        ]);
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, fs(), &widget_states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(400, 500),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );
        let mut runtime_caches = WidgetRuntimeCaches::<Msg>::default();

        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut runtime_caches,
            &mut widget_states,
            &HashMap::new(),
            &taffy,
            &widget,
            root,
            DummyApp::theme().spacing,
        );

        assert_eq!(
            runtime_caches
                .virtual_multi_selections
                .get(&31)
                .unwrap()
                .on_change
                .call(vec![1, 3]),
            Msg::Indices(vec![1, 3])
        );
        assert_eq!(
            widget_states
                .get(&31)
                .and_then(WidgetState::as_vlist)
                .map(|state| (state.viewport_h, state.selected_row)),
            Some((180.0, Some(1)))
        );
        assert_eq!(
            widget_states
                .get(&32)
                .and_then(WidgetState::as_vgrid)
                .map(|state| (state.viewport_w, state.viewport_h, state.selected_item)),
            Some((240.0, 192.0, Some(2)))
        );
    }

    #[test]
    fn runtime_metadata_keeps_hidden_children_registered() {
        let widget = Widget::Modal {
            id: 9,
            visible: false,
            child: Box::new(Widget::TextInput {
                id: 10,
                model_value: None,
                on_change: Msg::Str,
                on_submit: Some(Msg::Submit),
                style: base_style(220.0, 40.0),
                label: "",
                placeholder: "",
                state: InputState::Idle,
                error_msg: None,
                is_password: false,
            }),
            on_dismiss: None,
            style: Style::default(),
        };

        let widget_states = HashMap::new();
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &widget, fs(), &widget_states);
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(400, 300),
            fs(),
            &crate::render::RichTextRenderer::default(),
        );

        let mut runtime_caches = WidgetRuntimeCaches::<Msg>::default();
        let mut widget_states = HashMap::new();
        RutterEngine::<DummyApp>::sync_runtime_metadata_for_test(
            &mut runtime_caches,
            &mut widget_states,
            &HashMap::new(),
            &taffy,
            &widget,
            root,
            DummyApp::theme().spacing,
        );

        assert_eq!(runtime_caches.input_order, vec![10]);
        let input = runtime_caches.inputs.get(&10).unwrap();
        assert_eq!(
            input.on_change.call("hidden".into()),
            Msg::Str("hidden".into())
        );
        assert_eq!(input.on_submit, Some(Msg::Submit));
        assert!((input.visible_w - 260.0).abs() < f32::EPSILON);
        assert!(input.visible_h >= 18.0);
    }

    #[test]
    fn focus_order_expands_tab_bar_into_individual_tabs() {
        let tabbar = Widget::TabBar {
            id: 22,
            tabs: &["Home", "Explore", "Library"],
            active: 1,
            on_change: Msg::Usize,
            style: base_style(320.0, 40.0),
        };

        let mut focus_order = Vec::new();
        collect_focus_order(&tabbar, &mut focus_order);

        let expected = (0..3)
            .map(|index| tabbar.tab_focus_id(&[], index).unwrap())
            .collect::<Vec<_>>();

        assert_eq!(focus_order, expected);
        assert_ne!(focus_order[0], tabbar.resolved_id(&[]).unwrap());
    }

    #[test]
    fn focus_order_registers_carousel_as_one_keyboard_stop() {
        let carousel = Widget::CarouselView {
            id: 24,
            item_count: 20,
            items: Box::new(|_| None),
            on_select: Msg::Usize,
            config: crate::CarouselConfig::uncontained(200.0).unwrap(),
            style: base_style(600.0, 180.0),
        };
        let mut focus_order = Vec::new();
        collect_focus_order(&carousel, &mut focus_order);

        assert_eq!(focus_order, vec![24]);
    }

    #[test]
    fn focus_order_registers_counter_as_one_keyboard_stop() {
        let counter =
            Widget::counter(1, 0, 9, 1, Msg::Integer, base_style(160.0, 40.0), "Count").with_id(25);
        let mut focus_order = Vec::new();

        collect_focus_order(&counter, &mut focus_order);

        assert_eq!(focus_order, vec![25]);
    }

    #[test]
    fn visible_dialog_traps_focus_on_dialog_actions() {
        let dialog = Widget::Dialog {
            id: 30,
            title: "Confirm",
            message: "Proceed?",
            confirm_label: "Confirm",
            cancel_label: "Cancel",
            visible: true,
            on_confirm: Msg::Submit,
            on_cancel: Msg::Dismiss,
            on_dismiss: None,
            position: DialogPosition::Center,
            style: base_style(400.0, 240.0),
            child: Box::new(Widget::Spacer {
                style: Style::default(),
            }),
        };
        let cancel_id = dialog
            .dialog_action_focus_id(&[1], DialogAction::Cancel)
            .unwrap();
        let confirm_id = dialog
            .dialog_action_focus_id(&[1], DialogAction::Confirm)
            .unwrap();

        let widget = Widget::Column {
            style: Style::default(),
            children: vec![
                Widget::Button {
                    text: "Open",
                    on_press: Msg::Submit,
                    style: base_style(140.0, 40.0),
                    color: None,
                    variant: crate::widget::ButtonVariant::Primary,
                },
                dialog,
            ],
        };

        let mut focus_order = Vec::new();
        collect_focus_order(&widget, &mut focus_order);

        assert_eq!(focus_order, vec![cancel_id, confirm_id]);
    }
}
