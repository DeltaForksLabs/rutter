// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache-2.0.

use skia_safe::Point;
use std::time::Instant;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::{RutterRunError, RutterRunner, is_activation_key, is_double_click};
use crate::app::AppLogic;
use crate::engine::VirtualMultiSelectionRuntime;
use crate::engine::virtual_selection::{
    VirtualMultiSelectionLayout, VirtualMultiSelectionState, virtual_selection_navigation_index,
};
use crate::engine::widget_state::WidgetState;

#[cfg(test)]
#[path = "keyed_selection_tests.rs"]
mod keyed_selection_tests;

#[cfg(test)]
#[path = "nested_keyed_selection_tests.rs"]
mod nested_keyed_selection_tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SelectionUpdate {
    Gesture,
    ActiveOnly,
}

#[derive(Clone, Copy)]
pub(super) enum VirtualMultiClick {
    Pressed {
        target: VirtualClickTarget,
        double: bool,
    },
    Released(VirtualClickTarget),
}

#[derive(Clone, Copy)]
pub(super) struct VirtualClickTarget {
    owner: u64,
    index: usize,
    time: Instant,
    position: Point,
}

impl VirtualClickTarget {
    fn contains(self, position: Point) -> bool {
        super::within_click_distance(position, self.position)
    }
}

impl<A: AppLogic + 'static> RutterRunner<A> {
    pub(super) fn press_virtual_multi_item(
        &mut self,
        id: u64,
        index: usize,
        time: Instant,
        previous: Option<VirtualMultiClick>,
    ) {
        let can_activate = self.engine.modifiers.state().is_empty()
            && self.virtual_multi_item_can_activate(id, index);
        if !self.select_virtual_multi_item(id, index) || !can_activate {
            return;
        }
        let position = self.engine.last_mouse_pos;
        let double = matches!(previous, Some(VirtualMultiClick::Released(click))
            if (click.owner, click.index) == (id, index)
                && is_double_click(time, click.time, position, click.position, false));
        self.virtual_multi_click = Some(VirtualMultiClick::Pressed {
            target: VirtualClickTarget {
                owner: id,
                index,
                time,
                position,
            },
            double,
        });
    }

    pub(super) fn cancel_virtual_multi_click_on_motion(&mut self) {
        if matches!(self.virtual_multi_click, Some(VirtualMultiClick::Pressed { target, .. })
            if !target.contains(self.engine.last_mouse_pos))
        {
            self.virtual_multi_click = None;
        }
    }

    pub(super) fn release_virtual_multi_click(&mut self) -> Result<bool, RutterRunError> {
        let Some(VirtualMultiClick::Pressed { target, double }) = self.virtual_multi_click.take()
        else {
            return Ok(false);
        };
        if !target.contains(self.engine.last_mouse_pos) {
            return Ok(false);
        }
        self.refresh_layout_before_keyboard_input()?;
        if self.virtual_multi_pointer_index_at_cursor(target.owner)? != Some(target.index) {
            return Ok(false);
        }
        if double {
            return Ok(self.activate_virtual_multi_item(target.owner, target.index));
        }
        if self.virtual_multi_item_can_activate(target.owner, target.index) {
            self.virtual_multi_click = Some(VirtualMultiClick::Released(target));
        }
        Ok(false)
    }

    pub(super) fn activate_current_virtual_multi_item(&mut self, owner: u64) -> bool {
        let Some(index) = self
            .engine
            .virtual_multi_selection_states
            .get(&owner)
            .and_then(VirtualMultiSelectionState::active)
        else {
            return false;
        };
        self.activate_virtual_multi_item(owner, index)
    }

    fn virtual_multi_item_can_activate(&mut self, owner: u64, index: usize) -> bool {
        let caches = &self.engine.runtime_caches;
        if !caches.focus_order.contains(&owner)
            || caches.viewport_geometry.hidden_focus.contains(&owner)
            || !caches
                .virtual_multi_selections
                .get(&owner)
                .is_some_and(|runtime| index < runtime.item_count && runtime.on_activate.is_some())
        {
            return false;
        }
        A::view(&mut self.engine.app_state).virtual_item_can_activate(
            owner,
            index,
            &self.engine.widget_states,
        )
    }

    fn activate_virtual_multi_item(&mut self, owner: u64, index: usize) -> bool {
        if !self.virtual_multi_item_can_activate(owner, index) {
            return false;
        }
        let message = self.engine.runtime_caches.virtual_multi_selections[&owner]
            .on_activate
            .as_ref()
            .unwrap()
            .call(index);
        self.deliver_message(message);
        self.engine.layout_dirty = true;
        true
    }

    pub(super) fn select_virtual_multi_item(&mut self, id: u64, index: usize) -> bool {
        if self.virtual_multi_item_disabled(id, index) {
            return false;
        }
        let modifiers = self.engine.modifiers.state();
        let selected = self.update_virtual_multi_selection(id, |state, item_count| {
            state.begin_pointer_selection(
                index,
                item_count,
                primary_selection_modifier(modifiers),
                modifiers.shift_key(),
            )
        });
        if selected {
            self.virtual_multi_pointer_capture = Some(id);
        }
        selected
    }

    pub(super) fn extend_virtual_multi_pointer_selection(&mut self, id: u64, index: usize) -> bool {
        if matches!(self.virtual_multi_click, Some(VirtualMultiClick::Pressed { target, .. })
            if (target.owner, target.index) != (id, index))
        {
            self.virtual_multi_click = None;
        }
        let Some(runtime) = self
            .engine
            .runtime_caches
            .virtual_multi_selections
            .get(&id)
            .cloned()
        else {
            return false;
        };
        if self
            .engine
            .virtual_multi_selection_states
            .get(&id)
            .is_some_and(|state| state.pointer_continuation_unchanged(index))
        {
            return true;
        }
        if self.virtual_multi_item_disabled(id, index) {
            return true;
        }
        self.update_virtual_multi_selection(id, |state, item_count| {
            if let Some(geometry) = runtime.geometry.as_deref() {
                state.extend_pointer_selection_with_geometry(
                    index,
                    item_count,
                    runtime.layout,
                    Some(geometry),
                )
            } else {
                state.extend_pointer_selection(index, item_count, runtime.layout)
            }
        })
    }

    pub(super) fn end_virtual_multi_pointer_selection(&mut self, id: u64) {
        if let Some(state) = self.engine.virtual_multi_selection_states.get_mut(&id) {
            state.end_pointer_selection();
        }
    }

    pub(super) fn scroll_virtual_multi_target(&mut self, id: u64, delta_y: f32) -> bool {
        let Some(runtime) = self
            .engine
            .runtime_caches
            .virtual_multi_selections
            .get(&id)
            .cloned()
        else {
            return false;
        };
        let Some(state) = self.engine.widget_states.get_mut(&id) else {
            return false;
        };
        scroll_virtual_multi_state(state, &runtime, delta_y)
    }

    pub(super) fn handle_virtual_multi_selection_key(
        &mut self,
        id: u64,
        key: &Key,
        repeat: bool,
    ) -> bool {
        let Some(runtime) = self
            .engine
            .runtime_caches
            .virtual_multi_selections
            .get(&id)
            .cloned()
        else {
            return false;
        };
        let modifiers = self.engine.modifiers.state();
        if non_primary_control_modifier(modifiers) {
            return false;
        }
        let handled = self.handle_virtual_multi_key_action(id, key, repeat, modifiers, &runtime);
        if handled {
            self.redraw();
        }
        handled
    }

    fn handle_virtual_multi_key_action(
        &mut self,
        id: u64,
        key: &Key,
        repeat: bool,
        modifiers: ModifiersState,
        runtime: &VirtualMultiSelectionRuntime<A::Message>,
    ) -> bool {
        if runtime.on_activate.is_some()
            && modifiers.is_empty()
            && *key == Key::Named(NamedKey::Enter)
        {
            if !repeat {
                self.activate_current_virtual_multi_item(id);
            }
            return true;
        }
        if primary_selection_modifier(modifiers) && is_select_all_key(key) {
            return repeat || self.select_all_virtual_multi_items(id);
        }
        if let Some(index) = self.virtual_multi_navigation_target(id, key, runtime) {
            return self.apply_virtual_multi_navigation(id, index, modifiers);
        }
        if runtime.geometry.is_some() && is_virtual_grid_navigation_key(key) {
            return true;
        }
        self.apply_virtual_multi_activation(id, key, repeat, modifiers, runtime.item_count)
    }

    fn virtual_multi_navigation_target(
        &mut self,
        id: u64,
        key: &Key,
        runtime: &VirtualMultiSelectionRuntime<A::Message>,
    ) -> Option<usize> {
        let active = self
            .engine
            .virtual_multi_selection_states
            .get(&id)
            .and_then(VirtualMultiSelectionState::active);
        let viewport_h = self.virtual_multi_viewport_height(id, runtime.layout);
        let Some(geometry) = &runtime.geometry else {
            return virtual_selection_navigation_index(
                runtime.layout,
                key,
                active,
                runtime.item_count,
                viewport_h,
                runtime.item_height,
            );
        };
        let mut target = geometry.navigation(key, active, viewport_h)?;
        let widget = A::view(&mut self.engine.app_state);
        loop {
            if !widget.interactive_item_disabled(id, target, &self.engine.widget_states) {
                return Some(target);
            }
            let next = match key {
                Key::Named(NamedKey::Home | NamedKey::ArrowRight) => {
                    (target + 1).min(runtime.item_count - 1)
                }
                Key::Named(NamedKey::End | NamedKey::ArrowLeft) => target.saturating_sub(1),
                Key::Named(NamedKey::ArrowUp | NamedKey::PageUp) => {
                    geometry.vertical(target, false)
                }
                _ => geometry.vertical(target, true),
            };
            if next == target {
                return active.filter(|&index| {
                    !widget.interactive_item_disabled(id, index, &self.engine.widget_states)
                });
            }
            target = next;
        }
    }

    fn apply_virtual_multi_navigation(
        &mut self,
        id: u64,
        index: usize,
        modifiers: ModifiersState,
    ) -> bool {
        if primary_selection_modifier(modifiers) && !modifiers.shift_key() {
            return self.update_virtual_multi_selection_action(
                id,
                SelectionUpdate::ActiveOnly,
                |state, item_count| {
                    state.move_active(index, item_count);
                    None
                },
            );
        }
        self.update_virtual_multi_selection(id, |state, item_count| {
            state.select(
                index,
                item_count,
                primary_selection_modifier(modifiers),
                modifiers.shift_key(),
            )
        })
    }

    fn apply_virtual_multi_activation(
        &mut self,
        id: u64,
        key: &Key,
        repeat: bool,
        modifiers: ModifiersState,
        item_count: usize,
    ) -> bool {
        if !is_activation_key(key) || item_count == 0 {
            return false;
        }
        if repeat && primary_selection_modifier(modifiers) && !modifiers.shift_key() {
            return true;
        }
        let Some(active) = self.virtual_multi_activation_target(id, item_count) else {
            return true;
        };
        self.update_virtual_multi_selection(id, |state, count| {
            state.select(
                active,
                count,
                primary_selection_modifier(modifiers),
                modifiers.shift_key(),
            )
        })
    }

    fn virtual_multi_activation_target(&mut self, id: u64, item_count: usize) -> Option<usize> {
        let active = self
            .engine
            .virtual_multi_selection_states
            .get(&id)
            .and_then(VirtualMultiSelectionState::active)
            .filter(|index| *index < item_count);
        if let Some(active) = active {
            return (!self.virtual_multi_item_disabled(id, active)).then_some(active);
        }
        if self
            .engine
            .runtime_caches
            .virtual_multi_selections
            .get(&id)
            .is_some_and(|runtime| runtime.geometry.is_some())
        {
            let widget = A::view(&mut self.engine.app_state);
            return (0..item_count).find(|&index| {
                !widget.interactive_item_disabled(id, index, &self.engine.widget_states)
            });
        }
        (item_count > 0).then_some(0)
    }

    fn select_all_virtual_multi_items(&mut self, id: u64) -> bool {
        self.update_virtual_multi_selection(id, |state, item_count| state.select_all(item_count))
    }

    fn update_virtual_multi_selection<F>(&mut self, id: u64, update: F) -> bool
    where
        F: FnOnce(&mut VirtualMultiSelectionState, usize) -> Option<Vec<usize>>,
    {
        self.update_virtual_multi_selection_action(id, SelectionUpdate::Gesture, update)
    }

    fn virtual_multi_item_disabled(&mut self, id: u64, index: usize) -> bool {
        if self
            .engine
            .runtime_caches
            .virtual_multi_selections
            .get(&id)
            .is_none_or(|runtime| runtime.geometry.is_none())
        {
            return false;
        }
        let widget = A::view(&mut self.engine.app_state);
        widget.interactive_item_disabled(id, index, &self.engine.widget_states)
    }

    fn update_virtual_multi_selection_action<F>(
        &mut self,
        id: u64,
        action: SelectionUpdate,
        update: F,
    ) -> bool
    where
        F: FnOnce(&mut VirtualMultiSelectionState, usize) -> Option<Vec<usize>>,
    {
        let Some(runtime) = self
            .engine
            .runtime_caches
            .virtual_multi_selections
            .get(&id)
            .cloned()
        else {
            return false;
        };
        let Some((selection, active, changed)) =
            self.apply_virtual_multi_state(id, &runtime, action, update)
        else {
            return false;
        };
        self.sync_virtual_multi_active(id, runtime.layout, active);
        let scrolled = self.scroll_to_virtual_multi_active(id, &runtime, active);
        self.dispatch_virtual_multi_selection(&runtime, selection);
        self.engine.layout_dirty |= changed || scrolled;
        true
    }

    fn apply_virtual_multi_state<F>(
        &mut self,
        id: u64,
        runtime: &VirtualMultiSelectionRuntime<A::Message>,
        action: SelectionUpdate,
        update: F,
    ) -> Option<(Option<Vec<usize>>, Option<usize>, bool)>
    where
        F: FnOnce(&mut VirtualMultiSelectionState, usize) -> Option<Vec<usize>>,
    {
        let state = self.engine.virtual_multi_selection_states.get_mut(&id)?;
        let previous_active = state.active();
        let before = (runtime.geometry.is_some() && action != SelectionUpdate::ActiveOnly)
            .then(|| state.selected_indices());
        let mut selection = update(state, runtime.item_count);
        if let Some(before) = before {
            let widget = A::view(&mut self.engine.app_state);
            selection = state.retain_eligible_selection(&before, |index| {
                !widget.interactive_item_disabled(id, index, &self.engine.widget_states)
            });
        }
        let changed = selection.is_some() || state.active() != previous_active;
        Some((selection, state.active(), changed))
    }

    fn sync_virtual_multi_active(
        &mut self,
        id: u64,
        layout: VirtualMultiSelectionLayout,
        active: Option<usize>,
    ) {
        match layout {
            VirtualMultiSelectionLayout::List => {
                if let Some(state) = self
                    .engine
                    .widget_states
                    .get_mut(&id)
                    .and_then(WidgetState::as_vlist_mut)
                {
                    state.selected_row = active;
                }
            }
            VirtualMultiSelectionLayout::Grid { .. } => {
                if let Some(state) = self
                    .engine
                    .widget_states
                    .get_mut(&id)
                    .and_then(WidgetState::as_vgrid_mut)
                {
                    state.selected_item = active;
                }
            }
        }
    }

    fn scroll_to_virtual_multi_active(
        &mut self,
        id: u64,
        runtime: &VirtualMultiSelectionRuntime<A::Message>,
        active: Option<usize>,
    ) -> bool {
        let Some(index) = active else {
            return false;
        };
        match runtime.layout {
            VirtualMultiSelectionLayout::List => {
                if let Some(state) = self
                    .engine
                    .widget_states
                    .get_mut(&id)
                    .and_then(WidgetState::as_vlist_mut)
                {
                    let before = state.scroll_y;
                    state.scroll_to_index(index, runtime.item_height, runtime.item_count);
                    return state.scroll_y != before;
                }
            }
            VirtualMultiSelectionLayout::Grid { columns } => {
                if let Some(state) = self
                    .engine
                    .widget_states
                    .get_mut(&id)
                    .and_then(WidgetState::as_vgrid_mut)
                {
                    let before = state.scroll_y;
                    if let Some(geometry) = &runtime.geometry {
                        geometry.reveal(state, index);
                    } else {
                        state.scroll_to_index(
                            index,
                            runtime.item_height,
                            runtime.item_count,
                            columns,
                        );
                    }
                    return state.scroll_y != before;
                }
            }
        }
        false
    }

    fn dispatch_virtual_multi_selection(
        &mut self,
        runtime: &VirtualMultiSelectionRuntime<A::Message>,
        selection: Option<Vec<usize>>,
    ) {
        let Some(selection) = selection else {
            return;
        };
        A::update(
            &mut self.engine.app_state,
            runtime.on_change.call(selection),
            &mut self.engine.clipboard,
        );
    }

    fn virtual_multi_viewport_height(&self, id: u64, layout: VirtualMultiSelectionLayout) -> f32 {
        match layout {
            VirtualMultiSelectionLayout::List => self
                .engine
                .widget_states
                .get(&id)
                .and_then(WidgetState::as_vlist)
                .map(|state| state.viewport_h),
            VirtualMultiSelectionLayout::Grid { .. } => self
                .engine
                .widget_states
                .get(&id)
                .and_then(WidgetState::as_vgrid)
                .map(|state| state.viewport_h),
        }
        .unwrap_or(0.0)
    }
}

fn primary_selection_modifier(modifiers: ModifiersState) -> bool {
    if cfg!(target_os = "macos") {
        return modifiers.meta_key();
    }
    modifiers.control_key()
}

fn non_primary_control_modifier(modifiers: ModifiersState) -> bool {
    cfg!(target_os = "macos") && modifiers.control_key() && !modifiers.meta_key()
}

fn is_select_all_key(key: &Key) -> bool {
    matches!(key, Key::Character(value) if value.to_lowercase() == "a")
}

fn is_virtual_grid_navigation_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::Home
                | NamedKey::End
                | NamedKey::PageUp
                | NamedKey::PageDown
        )
    )
}

fn scroll_virtual_multi_state<Msg>(
    state: &mut WidgetState,
    runtime: &VirtualMultiSelectionRuntime<Msg>,
    delta_y: f32,
) -> bool {
    match runtime.layout {
        VirtualMultiSelectionLayout::List => state.as_vlist_mut().is_some_and(|list| {
            list.scroll_by(delta_y, runtime.item_height, runtime.item_count);
            true
        }),
        VirtualMultiSelectionLayout::Grid { columns } => state.as_vgrid_mut().is_some_and(|grid| {
            if let Some(geometry) = &runtime.geometry {
                geometry.scroll_by(grid, delta_y);
            } else {
                grid.scroll_by(delta_y, runtime.item_height, runtime.item_count, columns);
            }
            true
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_all_key_is_case_insensitive() {
        assert!(is_select_all_key(&Key::Character("A".into())));
        assert!(is_select_all_key(&Key::Character("a".into())));
        assert!(!is_select_all_key(&Key::Character("b".into())));
    }

    #[test]
    fn multi_selection_wheel_scrolls_list_and_grid_states() {
        let list_runtime = VirtualMultiSelectionRuntime {
            on_change: crate::ChangeCallback::new(|_| ()),
            on_activate: None,
            item_count: 20,
            item_height: 20.0,
            layout: VirtualMultiSelectionLayout::List,
            geometry: None,
        };
        let grid_runtime = VirtualMultiSelectionRuntime {
            on_change: crate::ChangeCallback::new(|_| ()),
            on_activate: None,
            item_count: 20,
            item_height: 20.0,
            layout: VirtualMultiSelectionLayout::Grid { columns: 2 },
            geometry: None,
        };
        let mut list = WidgetState::VList(crate::engine::widget_state::VirtualListState {
            viewport_h: 100.0,
            ..Default::default()
        });
        let mut grid = WidgetState::VGrid(crate::engine::widget_state::VirtualGridState {
            viewport_h: 100.0,
            ..Default::default()
        });

        assert!(scroll_virtual_multi_state(&mut list, &list_runtime, 40.0));
        assert!(scroll_virtual_multi_state(&mut grid, &grid_runtime, 40.0));
        assert_eq!(list.as_vlist().map(|state| state.scroll_y), Some(40.0));
        assert_eq!(grid.as_vgrid().map(|state| state.scroll_y), Some(40.0));
    }
}
