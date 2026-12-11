// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use accesskit::Action;
use winit::keyboard::{Key, NamedKey};

use super::RutterRunner;
use crate::engine::widget_state::WidgetState;
use crate::{AppLogic, FileTreeEvent, FileTreeKey, FileTreeKind, FileTreeModel, LayoutDirection};

impl<A: AppLogic + 'static> RutterRunner<A> {
    pub(super) fn press_file_tree(
        &mut self,
        owner: u64,
        key: FileTreeKey,
        disclosure: bool,
        double: bool,
    ) {
        let Some(model) = self.file_tree_model(owner) else {
            return;
        };
        if !self.focus_file_tree_row(owner, key) {
            return;
        }
        let item = model.item(key).unwrap();
        let event = match (item.kind(), disclosure, double) {
            (FileTreeKind::Folder, true, _) | (FileTreeKind::Folder, _, true) => {
                expansion(key, !item.is_expanded())
            }
            (FileTreeKind::File, _, true) => FileTreeEvent::Open(key),
            _ => FileTreeEvent::Select(key),
        };
        self.send_file_tree_event(owner, event);
    }

    pub(super) fn handle_file_tree_key(&mut self, owner: u64, key: &Key, repeat: bool) -> bool {
        let Some(model) = self.file_tree_model(owner) else {
            return false;
        };
        let active = self
            .engine
            .widget_states
            .get(&owner)
            .and_then(WidgetState::as_file_tree)
            .and_then(|state| state.active);
        let rtl = self.engine.control_direction(owner) == LayoutDirection::Rtl;
        if matches!(key, Key::Character(text) if text == " ") {
            if !repeat && let Some(active) = active {
                self.send_file_tree_event(owner, FileTreeEvent::Select(active));
            }
            return true;
        }
        let Key::Named(key) = key else {
            return false;
        };
        let next = match key {
            NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::Home | NamedKey::End => {
                next_row(&model, active, *key)
            }
            NamedKey::ArrowLeft | NamedKey::ArrowRight => {
                if let Some(active) = active {
                    self.file_tree_inline_key(
                        owner,
                        &model,
                        active,
                        (*key == NamedKey::ArrowRight) != rtl,
                    );
                }
                return true;
            }
            NamedKey::Enter => {
                if !repeat && let Some(active) = active {
                    self.press_file_tree(owner, active, false, true);
                }
                return true;
            }
            _ => return false,
        };
        if let Some(next) = next {
            self.focus_file_tree_row(owner, next);
            self.redraw();
        }
        true
    }

    fn file_tree_inline_key(
        &mut self,
        owner: u64,
        model: &FileTreeModel,
        key: FileTreeKey,
        forward: bool,
    ) {
        let Some(index) = model.enabled_index(key) else {
            return;
        };
        let item = model.item(key).unwrap();
        let row = model.rows()[index];
        if item.kind() == FileTreeKind::Folder && item.is_expanded() != forward {
            self.send_file_tree_event(owner, expansion(key, forward));
            return;
        }
        let target = if forward {
            model.rows()[index + 1..]
                .iter()
                .take_while(|child| child.depth > row.depth)
                .find(|child| child.enabled)
                .map(|row| model.row_item(*row).key())
        } else {
            row.parent
                .and_then(|parent| model.replacement(model.row_item(model.rows()[parent]).key()))
        };
        if let Some(target) = target {
            self.focus_file_tree_row(owner, target);
            self.redraw();
        }
    }

    pub(super) fn file_tree_accessibility_action(
        &mut self,
        target: u64,
        action: Action,
        custom: Option<i32>,
    ) -> Option<bool> {
        let &(owner, key) = self.engine.runtime_caches.file_tree_targets.get(&target)?;
        if !self.file_tree_owner_accepts_input(owner) {
            return Some(false);
        }
        let model = self.file_tree_model(owner)?;
        let item = model.item(key)?;
        let event = match action {
            Action::Focus => return Some(self.focus_file_tree_row(owner, key)),
            Action::ScrollIntoView => {
                let index = model.enabled_index(key)?;
                let state = self
                    .engine
                    .widget_states
                    .get_mut(&owner)?
                    .as_file_tree_mut()?;
                state.reveal(index);
                return Some(true);
            }
            Action::Click => FileTreeEvent::Select(key),
            Action::Expand | Action::Collapse if item.kind() == FileTreeKind::Folder => {
                let expanded = action == Action::Expand;
                if item.is_expanded() == expanded {
                    return Some(false);
                }
                expansion(key, expanded)
            }
            Action::CustomAction
                if custom == Some(crate::file_tree::OPEN_ACTION_ID)
                    && item.kind() == FileTreeKind::File =>
            {
                FileTreeEvent::Open(key)
            }
            _ => return Some(false),
        };
        if matches!(action, Action::Click | Action::CustomAction)
            && !self.focus_file_tree_row(owner, key)
        {
            return Some(false);
        }
        Some(self.send_file_tree_event(owner, event))
    }

    fn file_tree_model(&self, owner: u64) -> Option<FileTreeModel> {
        Some(
            self.engine
                .runtime_caches
                .file_trees
                .get(&owner)?
                .model
                .clone(),
        )
    }

    fn file_tree_owner_accepts_input(&self, owner: u64) -> bool {
        let caches = &self.engine.runtime_caches;
        caches.focus_order.contains(&owner)
            && !caches.viewport_geometry.hidden_focus.contains(&owner)
    }

    fn focus_file_tree_row(&mut self, owner: u64, key: FileTreeKey) -> bool {
        if !self.file_tree_owner_accepts_input(owner) {
            return false;
        }
        let Some(index) = self
            .engine
            .runtime_caches
            .file_trees
            .get(&owner)
            .and_then(|tree| tree.model.enabled_index(key))
        else {
            return false;
        };
        let Some(state) = self
            .engine
            .widget_states
            .get_mut(&owner)
            .and_then(WidgetState::as_file_tree_mut)
        else {
            return false;
        };
        state.active = Some(key);
        state.active_index = Some(index);
        state.reveal(index);
        self.focus_widget(Some(owner));
        true
    }

    fn send_file_tree_event(&mut self, owner: u64, event: FileTreeEvent) -> bool {
        if !self.file_tree_owner_accepts_input(owner) {
            return false;
        }
        let Some(tree) = self.engine.runtime_caches.file_trees.get(&owner) else {
            return false;
        };
        let message = tree.on_event.call(event);
        self.deliver_message(message);
        self.invalidate_and_redraw();
        true
    }
}

fn expansion(key: FileTreeKey, expanded: bool) -> FileTreeEvent {
    FileTreeEvent::SetExpanded { key, expanded }
}

fn next_row(
    model: &FileTreeModel,
    active: Option<FileTreeKey>,
    nav: NamedKey,
) -> Option<FileTreeKey> {
    let rows = model.rows();
    let index = active.and_then(|key| model.enabled_index(key));
    let row = match nav {
        NamedKey::ArrowUp => rows[..index.unwrap_or(rows.len())]
            .iter()
            .rev()
            .find(|row| row.enabled),
        NamedKey::ArrowDown => rows[index.map_or(0, |index| index + 1)..]
            .iter()
            .find(|row| row.enabled),
        NamedKey::Home => rows.iter().find(|row| row.enabled),
        NamedKey::End => rows.iter().rev().find(|row| row.enabled),
        _ => None,
    }?;
    Some(model.row_item(*row).key())
}
