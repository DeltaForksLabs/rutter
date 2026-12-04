// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;

impl<A: AppLogic + 'static> RutterRunner<A> {
    pub(super) fn menubar_focus_changed(&mut self, focus: Option<u64>, reveal: bool) {
        let Some(trigger) = focus
            .and_then(|id| self.dropdown_focus_target(id))
            .map(|(id, _)| id)
        else {
            return;
        };
        let Some(owner) = self
            .engine
            .runtime_caches
            .menubar_triggers
            .get(&trigger)
            .copied()
        else {
            return;
        };
        let bar = self.engine.runtime_caches.menubars.get_mut(&owner).unwrap();
        let Some((_, key)) = bar.triggers.iter().find(|(id, _)| *id == trigger) else {
            return;
        };
        if let Some(WidgetState::Menubar(state)) = self.engine.widget_states.get_mut(&owner) {
            state.active = Some(*key);
            state.reveal |= reveal;
        }
        if let Some(previous) = bar.active {
            for id in &mut self.engine.runtime_caches.focus_order {
                if *id == previous {
                    *id = trigger;
                }
            }
        }
        bar.active = Some(trigger);
    }

    pub(super) fn handle_menubar_key(&mut self, key: &Key) -> bool {
        let Some((trigger, path)) = self
            .engine
            .focused_widget_id
            .and_then(|id| self.dropdown_focus_target(id))
        else {
            return false;
        };
        let Some(owner) = self
            .engine
            .runtime_caches
            .menubar_triggers
            .get(&trigger)
            .copied()
        else {
            return false;
        };
        if matches!(key, Key::Named(NamedKey::Escape)) {
            if let Some(state) = self.dropdown_state_mut(trigger)
                && state.collapse_submenu()
            {
                let path = state.active_path().map(<[usize]>::to_vec);
                if let Some(path) = path {
                    self.focus_dropdown_path(trigger, path);
                }
                self.redraw();
                return true;
            }
            return false;
        }
        let horizontal = matches!(key, Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight));
        if path.is_some() && horizontal {
            // Nested submenu navigation has priority over switching top menus.
            if self.handle_dropdown_key(self.engine.focused_widget_id.unwrap(), key) {
                return true;
            }
        }
        let bar = &self.engine.runtime_caches.menubars[&owner];
        let index = bar
            .triggers
            .iter()
            .position(|(id, _)| *id == trigger)
            .unwrap_or(0);
        let next = match key {
            Key::Named(NamedKey::Home) if path.is_none() => 0,
            Key::Named(NamedKey::End) if path.is_none() => bar.triggers.len() - 1,
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight) => {
                let forward = matches!(
                    (key, A::locale().direction()),
                    (
                        Key::Named(NamedKey::ArrowRight),
                        crate::i18n::LayoutDirection::Ltr
                    ) | (
                        Key::Named(NamedKey::ArrowLeft),
                        crate::i18n::LayoutDirection::Rtl
                    )
                );
                if forward {
                    (index + 1) % bar.triggers.len()
                } else {
                    (index + bar.triggers.len() - 1) % bar.triggers.len()
                }
            }
            _ => return false,
        };
        let next = bar.triggers[next].0;
        let open = self.dropdown_is_open(trigger);
        self.close_dropdown_menu(trigger, false);
        self.focus_widget(Some(next));
        if open {
            let path = self.dropdown_boundary_path(next, true);
            self.open_dropdown_menu(next, path);
        }
        self.redraw();
        true
    }

    pub(super) fn menubar_sibling_click(
        &self,
        hit: &Option<HitResult<A::Message>>,
        overlay: &DropdownMenuOverlayHit,
    ) -> bool {
        let Some(HitResult::DropdownMenuToggle(trigger)) = hit else {
            return false;
        };
        let Some(owner) = self.engine.runtime_caches.menubar_triggers.get(trigger) else {
            return false;
        };
        let current = match overlay {
            DropdownMenuOverlayHit::Dismiss { id } | DropdownMenuOverlayHit::Trigger { id } => id,
            _ => return false,
        };
        self.engine.runtime_caches.menubar_triggers.get(current) == Some(owner)
    }

    /// Scroll controls are not menu entries and do not acquire document focus.
    pub(super) fn scroll_menubar(&mut self, owner: u64, forward: bool) -> bool {
        let control_id = crate::widgets::menubar::scroll_id(owner, forward);
        if !self
            .engine
            .runtime_caches
            .viewport_geometry
            .menubar_controls
            .contains_key(&control_id)
        {
            return false;
        }
        let Some(bar) = self.engine.runtime_caches.menubars.get(&owner) else {
            return false;
        };
        let Some(scroll) = bar.scroll else {
            return false;
        };
        let delta = if forward {
            scroll.page_width
        } else {
            -scroll.page_width
        };
        let offset = (bar.offset + delta).clamp(0.0, scroll.max_offset);
        if offset == bar.offset {
            return true;
        }
        let hidden: Vec<_> = bar
            .ranges
            .iter()
            .filter(|(_, start, end)| *end <= offset || *start >= offset + scroll.page_width)
            .map(|(id, _, _)| *id)
            .collect();
        for id in hidden {
            if !self.dropdown_is_open(id) {
                continue;
            }
            let owns_focus = self
                .engine
                .focused_widget_id
                .and_then(|focus| self.dropdown_focus_target(focus))
                .is_some_and(|(trigger, _)| trigger == id);
            self.close_dropdown_menu(id, false);
            if owns_focus {
                // Restore the same roving trigger without undoing pointer scroll.
                self.engine.focused_widget_id = Some(id);
                self.engine.pending_focus_reveal = false;
            }
        }
        if let Some(WidgetState::Menubar(state)) = self.engine.widget_states.get_mut(&owner) {
            state.offset = offset;
            state.reveal = false;
        }
        self.engine.layout_dirty = true;
        self.redraw();
        true
    }

    pub(super) fn click_menubar_scroll_accessibility(&mut self, target: u64) -> bool {
        let control = self
            .engine
            .runtime_caches
            .menubars
            .iter()
            .find_map(|(owner, bar)| {
                bar.scroll?
                    .controls
                    .iter()
                    .find(|control| {
                        control.enabled
                            && crate::widgets::menubar::scroll_id(*owner, control.forward) == target
                    })
                    .map(|control| (*owner, control.forward))
            });
        control.is_some_and(|(owner, forward)| self.scroll_menubar(owner, forward))
    }

    pub(super) fn menubar_scroll_click(
        &mut self,
        hit: &Option<HitResult<A::Message>>,
        overlay: Option<&DropdownMenuOverlayHit>,
        button: MouseButton,
    ) -> bool {
        let Some(HitResult::MenubarScroll { owner, forward }) = hit else {
            return false;
        };
        if button != MouseButton::Left {
            return false;
        }
        // Foreground popup bodies win; only the same bar's outside/trigger route
        // intentionally reaches a scroll control. No dismissal click-through.
        if let Some(overlay) = overlay {
            let current = match overlay {
                DropdownMenuOverlayHit::Dismiss { id } | DropdownMenuOverlayHit::Trigger { id } => {
                    id
                }
                _ => return false,
            };
            if self.engine.runtime_caches.menubar_triggers.get(current) != Some(owner) {
                return false;
            }
        }
        self.scroll_menubar(*owner, *forward)
    }

    pub(super) fn hover_menubar_sibling(&mut self) -> Result<bool, RutterRunError> {
        let Some((open, owner)) = self
            .engine
            .runtime_caches
            .menubar_triggers
            .iter()
            .find(|(trigger, _)| self.dropdown_is_open(**trigger))
            .map(|(id, owner)| (*id, *owner))
        else {
            return Ok(false);
        };
        let size = self.engine.window.as_ref().unwrap().surface_size();
        let viewport = (
            size.width as f32 / self.engine.scale_factor,
            size.height as f32 / self.engine.scale_factor,
        );
        let widget = A::view(&mut self.engine.app_state);
        validate_runtime_reconstruction(self.engine.widget_id_snapshot.as_ref(), &widget)?;
        let triggers =
            crate::render::select_overlay::collector::collect_dropdown_triggers_with_resources(
                &widget,
                &self.engine.taffy,
                self.engine.last_root_node,
                &self.engine.widget_states,
                viewport,
                &crate::render::RichTextResources::new(Some(
                    self.engine.image_cache.rich_text_renderer(),
                )),
            );
        let next = triggers
            .iter()
            .find(|trigger| {
                trigger.id != open
                    && self.engine.runtime_caches.menubar_triggers.get(&trigger.id) == Some(&owner)
                    && skia_safe::Contains::contains(
                        &trigger.visible_anchor,
                        self.engine.last_mouse_pos,
                    )
            })
            .map(|trigger| trigger.id);
        drop(widget);
        if let Some(next) = next {
            self.close_dropdown_menu(open, false);
            let path = self.dropdown_boundary_path(next, true);
            self.open_dropdown_menu(next, path);
            self.redraw();
            return Ok(true);
        }
        Ok(false)
    }
}
