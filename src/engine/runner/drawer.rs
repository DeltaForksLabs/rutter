use skia_safe::Point;
use winit::event::PointerKind;

use super::{RutterRunner, logical_cursor_position};
use crate::engine::drawer_runtime::DrawerCapture;
use crate::{AppLogic, DrawerDismissReason, DrawerEvent, RutterRunError};

impl<A: AppLogic + 'static> RutterRunner<A> {
    pub(super) fn send_drawer_event(&mut self, id: u64, event: DrawerEvent) {
        if let Some(runtime) = self.engine.runtime_caches.drawers.get(&id) {
            let message = runtime.callback.call(event);
            A::update(
                &mut self.engine.app_state,
                message,
                &mut self.engine.clipboard,
            );
            self.engine.layout_dirty = true;
            self.redraw();
        }
    }

    pub(super) fn dismiss_front_drawer(&mut self) -> bool {
        let caches = &self.engine.runtime_caches;
        let Some(id) = caches
            .viewport_geometry
            .drawers
            .last()
            .map(|frame| frame.id)
            .or(caches.drawer_focus_scope)
        else {
            return false;
        };
        self.cancel_drawer_capture();
        self.send_drawer_event(id, DrawerEvent::Dismiss(DrawerDismissReason::Escape));
        true
    }

    pub(super) fn begin_drawer_capture(&mut self, id: u64, pointer: PointerKind, start: Point) {
        let caches = &self.engine.runtime_caches;
        if let Some(frame) = caches
            .drawer_handle_at(start)
            .filter(|frame| frame.id == id)
            && let Some(drawer) = caches.drawers.get(&id)
        {
            self.engine.drawer_capture = Some(DrawerCapture {
                pointer,
                frame,
                start,
                generation: drawer.generation,
                preview_fraction: None,
                preview: None,
            });
        }
    }

    pub(super) fn drawer_has_pointer(&self, pointer: PointerKind) -> bool {
        self.engine
            .drawer_capture
            .as_ref()
            .is_some_and(|capture| capture.pointer == pointer)
    }

    pub(super) fn move_drawer_capture(
        &mut self,
        pointer: PointerKind,
        position: winit::dpi::PhysicalPosition<f64>,
    ) {
        let Some(capture) = self
            .engine
            .drawer_capture
            .as_mut()
            .filter(|capture| capture.pointer == pointer)
        else {
            return;
        };
        let end = logical_cursor_position(position, self.engine.scale_factor);
        let preview = self
            .engine
            .runtime_caches
            .captured_drawer(capture)
            .and_then(|drawer| {
                drawer
                    .options()
                    .swipe_preview(capture.frame.host, capture.start, end)
            });
        if preview != capture.preview_fraction {
            capture.preview_fraction = preview;
            self.redraw();
        }
    }

    fn take_drawer_capture(&mut self) -> Option<DrawerCapture> {
        let capture = self.engine.drawer_capture.take()?;
        if capture.pointer == PointerKind::Mouse {
            self.mouse_down = false;
        }
        if capture.preview_fraction.is_some() {
            self.redraw();
        }
        Some(capture)
    }

    pub(super) fn cancel_drawer_capture(&mut self) {
        self.take_drawer_capture();
    }

    pub(super) fn release_drawer_capture(
        &mut self,
        pointer: PointerKind,
        position: winit::dpi::PhysicalPosition<f64>,
    ) -> Result<bool, RutterRunError> {
        if !self.drawer_has_pointer(pointer) {
            return Ok(false);
        }
        let capture = self.take_drawer_capture().unwrap();
        // The live layout is paint-only; refresh the controlled view before
        // validating the original handle and resolving the release gesture.
        self.refresh_layout_before_keyboard_input()?;
        let caches = &self.engine.runtime_caches;
        let end = logical_cursor_position(position, self.engine.scale_factor);
        if let Some(drawer) = caches.captured_drawer(&capture)
            && let Some(event) =
                drawer
                    .options()
                    .swipe_event(capture.frame.host, capture.start, end)
        {
            self.send_drawer_event(capture.frame.id, event);
        }
        Ok(true)
    }

    pub(super) fn touch_drawer_press(
        &mut self,
        pointer: PointerKind,
        position: winit::dpi::PhysicalPosition<f64>,
    ) -> Result<(), RutterRunError> {
        if self.engine.drawer_capture.is_some() || self.mouse_down {
            return Ok(());
        }
        self.refresh_layout_before_keyboard_input()?;
        if self
            .engine
            .runtime_caches
            .viewport_geometry
            .drawers
            .is_empty()
            || self.pointer_region_overlay_blocks()
        {
            return Ok(());
        }
        let point = logical_cursor_position(position, self.engine.scale_factor);
        let widget = A::view(&mut self.engine.app_state);
        super::validate_runtime_reconstruction(self.engine.widget_id_snapshot.as_ref(), &widget)?;
        let hit = crate::render::hit_test::hit_test_with_resources(
            &widget,
            &self.engine.taffy,
            self.engine.last_root_node,
            point,
            Point::default(),
            &self.engine.widget_states,
            &crate::render::RichTextResources::new(Some(
                self.engine.image_cache.rich_text_renderer(),
            )),
        );
        drop(widget);
        if let Some(crate::render::hit_test::HitResult::DrawerHandle(id)) = hit {
            self.begin_drawer_capture(id, pointer, point);
        } else if let Some(id) = self.engine.runtime_caches.outside_drawer_at(point) {
            self.send_drawer_event(id, DrawerEvent::Dismiss(DrawerDismissReason::OutsidePress));
        }
        Ok(())
    }
}
