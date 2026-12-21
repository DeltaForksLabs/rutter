// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use winit::keyboard::{Key, NamedKey};

use super::RutterRunner;
use crate::app::AppLogic;
use crate::widget::id::WidgetIdError;

impl<A: AppLogic + 'static> RutterRunner<A> {
    pub(crate) fn process_accessibility_actions(&mut self) {
        let requests = self.engine.take_accessibility_actions();
        if requests.is_empty() {
            return;
        }
        let Some(size) = self
            .engine
            .window
            .as_ref()
            .map(|window| window.surface_size())
        else {
            return;
        };
        let refreshed = self
            .engine
            .try_ensure_widget_states()
            .and_then(|()| self.engine.try_ensure_layout(size));
        if let Err(error) = refreshed {
            self.fatal_error.get_or_insert_with(|| error.into());
            return;
        }
        match self.handle_accessibility_actions(requests, size) {
            Ok(true) => self.redraw(),
            Ok(false) => {}
            Err(error) => {
                self.fatal_error.get_or_insert_with(|| error.into());
            }
        }
    }

    fn handle_accessibility_actions(
        &mut self,
        requests: Vec<accesskit::ActionRequest>,
        size: winit::dpi::PhysicalSize<u32>,
    ) -> Result<bool, WidgetIdError> {
        let mut changed = false;
        for request in requests {
            if request.target_tree != accesskit::TreeId::ROOT {
                continue;
            }
            // An earlier request can replace callbacks or disable/remove its
            // target. Resolve every subsequent action against that publication.
            if self.engine.layout_dirty {
                self.engine.try_ensure_layout_for_input(size)?;
            }
            let custom = match request.data {
                Some(accesskit::ActionData::CustomAction(id)) => Some(id),
                _ => None,
            };
            changed |= self
                .file_tree_accessibility_action(request.target_node.0, request.action, custom)
                .unwrap_or_else(|| {
                    if request.action == accesskit::Action::CustomAction
                        && custom == Some(crate::engine::VIRTUAL_ACTIVATE_ACTION_ID)
                    {
                        return self.activate_current_virtual_multi_item(request.target_node.0);
                    }
                    self.handle_accessibility_action(request.action, request.target_node.0)
                });
        }
        Ok(changed)
    }

    fn handle_accessibility_action(&mut self, action: accesskit::Action, target: u64) -> bool {
        match action {
            accesskit::Action::Focus => {
                let handled = self.focus_accessibility_target(target);
                if handled {
                    self.engine.shortcut_focus_hint = true;
                }
                handled
            }
            accesskit::Action::Click => self.click_accessibility_target(target),
            accesskit::Action::Expand => self.expand_accessibility_target(target),
            accesskit::Action::Collapse => self.collapse_accessibility_target(target),
            accesskit::Action::Increment => self.adjust_accessibility_target(target, true),
            accesskit::Action::Decrement => self.adjust_accessibility_target(target, false),
            accesskit::Action::ScrollIntoView => self.reveal_table_accessibility_target(target),
            _ => false,
        }
    }

    fn focus_accessibility_target(&mut self, target: u64) -> bool {
        // Suggestions are only active for the currently focused input. Their
        // individual accessibility IDs are not stops in the tab order.
        if self.engine.runtime_caches.drawer_focus_scope.is_some()
            && self.focus_search_accessibility_target(target)
        {
            return true;
        }
        if !self.engine.runtime_caches.drawer_allows_focus(Some(target)) {
            return false;
        }
        if self.focus_table_accessibility_target(target) {
            return true;
        }
        if self.focus_search_accessibility_target(target) {
            return true;
        }
        if let Some((id, Some(path))) = self.dropdown_focus_target(target) {
            let reachable = self
                .engine
                .runtime_caches
                .dropdown_menus
                .get(&id)
                .is_some_and(|runtime| self.dropdown_path_is_reachable(id, &path, runtime));
            if !reachable {
                return false;
            }
            self.focus_dropdown_path(id, path);
            return true;
        }
        if !self.accessibility_focus_id_is_live(target) {
            return false;
        }
        self.focus_widget(Some(target));
        true
    }

    fn accessibility_focus_id_is_live(&self, target: u64) -> bool {
        if self
            .engine
            .runtime_caches
            .toast_frames
            .iter()
            .any(|frame| target == frame.control_id(true) || target == frame.control_id(false))
        {
            return self.toast_control_frame(target).is_some();
        }
        if self.engine.runtime_caches.drawer_focus_scope == Some(target) {
            return true;
        }
        if self
            .engine
            .runtime_caches
            .dropdown_menus
            .contains_key(&target)
        {
            return self
                .engine
                .runtime_caches
                .visible_dropdown_triggers
                .contains(&target);
        }
        if self.engine.runtime_caches.focus_order.contains(&target) {
            return true;
        }
        self.engine
            .runtime_caches
            .dropdown_menu_items
            .get(&target)
            .is_some_and(|item| {
                self.engine
                    .runtime_caches
                    .visible_dropdown_menus
                    .contains(&item.parent_id)
            })
    }

    fn click_accessibility_target(&mut self, target: u64) -> bool {
        if self.activate_toast_control(target) {
            return true;
        }
        if self.click_menubar_scroll_accessibility(target) {
            return true;
        }
        if self
            .dispatch_custom_accessibility_action(target, crate::CustomAccessibilityAction::Click)
        {
            return true;
        }
        if self.click_table_accessibility_target(target) {
            return true;
        }
        if self.click_search_accessibility_target(target) {
            return true;
        }
        if let Some((id, path)) = self.dropdown_focus_target(target) {
            if path.is_none()
                && !self
                    .engine
                    .runtime_caches
                    .visible_dropdown_triggers
                    .contains(&id)
            {
                return false;
            }
            if path.is_some() && !self.dropdown_is_open(id) {
                return false;
            }
            match path {
                Some(path) => self.activate_dropdown_entry(id, path),
                None => self.toggle_dropdown_menu(id, false),
            }
            return true;
        }
        if !self.focus_accessibility_target(target) {
            return false;
        }
        self.handle_focused_widget_key(&Key::Named(NamedKey::Enter), false)
    }

    fn expand_accessibility_target(&mut self, target: u64) -> bool {
        if self.is_search_accessibility_control(target) {
            return self.expand_search_accessibility_target(target);
        }
        let Some((id, path)) = self.dropdown_focus_target(target) else {
            return self.click_accessibility_target(target);
        };
        if path.is_none()
            && !self
                .engine
                .runtime_caches
                .visible_dropdown_triggers
                .contains(&id)
        {
            return false;
        }
        if let Some(path) = path.as_ref()
            && !self.dropdown_submenu_can_expand(id, path)
        {
            return false;
        }
        match path {
            Some(path) => self.activate_dropdown_entry(id, path),
            None if !self.dropdown_is_open(id) => self.toggle_dropdown_menu(id, false),
            None => {}
        }
        true
    }

    fn dropdown_submenu_can_expand(&self, id: u64, path: &[usize]) -> bool {
        let Some(runtime) = self.engine.runtime_caches.dropdown_menus.get(&id) else {
            return false;
        };
        if !self.dropdown_path_is_reachable(id, path, runtime) || runtime.is_disabled(path) {
            return false;
        }
        if runtime.entry_kind(path)
            != Some(crate::widgets::dropdown_menu::DropdownMenuEntryKind::Submenu)
        {
            return false;
        }
        self.engine
            .widget_states
            .get(&id)
            .and_then(crate::engine::widget_state::WidgetState::as_dropdown_menu)
            .is_some_and(|state| !state.open_submenu_path().starts_with(path))
    }

    fn collapse_accessibility_target(&mut self, target: u64) -> bool {
        if self.is_search_accessibility_control(target) {
            return self.collapse_search_accessibility_target(target);
        }
        let Some((id, path)) = self.dropdown_focus_target(target) else {
            return self.click_accessibility_target(target);
        };
        if path.is_none()
            && !self
                .engine
                .runtime_caches
                .visible_dropdown_triggers
                .contains(&id)
        {
            return false;
        }
        if let Some(path) = path {
            if !self.dropdown_submenu_can_collapse(id, &path) {
                return false;
            }
            let collapsed = self
                .dropdown_state_mut(id)
                .is_some_and(|state| state.collapse_to_submenu(path.clone()));
            if collapsed {
                self.focus_dropdown_path(id, path);
            }
        } else if self.dropdown_is_open(id) {
            self.close_dropdown_menu(id, true);
        } else {
            return false;
        }
        true
    }

    fn dropdown_submenu_can_collapse(&self, id: u64, path: &[usize]) -> bool {
        let Some(runtime) = self.engine.runtime_caches.dropdown_menus.get(&id) else {
            return false;
        };
        if !self.dropdown_path_is_reachable(id, path, runtime) {
            return false;
        }
        runtime.entry_kind(path)
            == Some(crate::widgets::dropdown_menu::DropdownMenuEntryKind::Submenu)
            && self
                .engine
                .widget_states
                .get(&id)
                .and_then(crate::engine::widget_state::WidgetState::as_dropdown_menu)
                .is_some_and(|state| state.open_submenu_path().starts_with(path))
    }

    fn adjust_accessibility_target(&mut self, target: u64, increment: bool) -> bool {
        let action = if increment {
            crate::CustomAccessibilityAction::Increment
        } else {
            crate::CustomAccessibilityAction::Decrement
        };
        if self.dispatch_custom_accessibility_action(target, action) {
            return true;
        }
        if !self.focus_accessibility_target(target) {
            return false;
        }
        // Numeric actions use direction-independent steps; keep the existing
        // previous/next routing for controls such as Select.
        let numeric = self.engine.runtime_caches.sliders.contains_key(&target)
            || self.engine.runtime_caches.counters.contains_key(&target);
        let key = match (numeric, increment) {
            (true, true) => NamedKey::ArrowUp,
            (true, false) => NamedKey::ArrowDown,
            (false, true) => NamedKey::ArrowRight,
            (false, false) => NamedKey::ArrowLeft,
        };
        self.handle_focused_widget_key(&Key::Named(key), false)
    }
}
