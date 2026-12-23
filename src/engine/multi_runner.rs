// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use cosmic_text::FontSystem;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::WindowId;

mod app_adapter;
#[cfg(test)]
mod input_region_tests;
#[cfg(all(test, target_os = "linux"))]
mod layer_shell_integration;
#[cfg(all(test, target_os = "linux"))]
mod minimized_integration;
#[cfg(all(test, target_os = "linux"))]
mod native_menu_integration;
#[cfg(all(test, target_os = "linux"))]
mod pointer_hover_native_tests;
#[cfg(test)]
mod pointer_hover_tests;
mod popup;
mod popup_fonts;
#[cfg(test)]
mod publication_tests;
mod startup;
mod surface_commands;
mod surface_events;
mod surface_metrics;
mod wakeup;
#[cfg(all(test, target_os = "linux"))]
mod x11_panel_integration;

use self::app_adapter::{SurfaceAppAdapter, SurfaceAppState};
use self::popup_fonts::PopupFontPrewarm;
use self::wakeup::ApplicationWakeupScheduler;
use super::RutterEngine;
use super::gpu::BackendType;
use super::runner::RutterRunner;
use crate::multi_window::{
    CloseBehavior, MessageIngress, MultiWindowAppLogic, MultiWindowRunError, SurfaceCommand,
    SurfaceEvent, SurfaceId, SurfaceRequest, SurfaceRouteRegistrationError, SurfaceRoutes,
    WindowConfig,
};
use crate::render::rich_text::PreparedPopupFonts;

type SurfaceRunner<A> = RutterRunner<SurfaceAppAdapter<A>>;

#[derive(Debug, Default)]
struct MultiWindowBackendPreference {
    retained: Option<BackendType>,
}

impl MultiWindowBackendPreference {
    fn required_backend(&self) -> Option<BackendType> {
        self.retained
    }

    fn retain_committed(&mut self, backend: BackendType) {
        self.retained.get_or_insert(backend);
    }
}

/// Owns multiple Rutter windows and routes each native event to one logical surface.
pub struct MultiWindowRunner<A: MultiWindowAppLogic> {
    font_system: Rc<RefCell<FontSystem>>,
    canonical_state: A::State,
    revision: u128,
    pending_surfaces: Vec<SurfaceRequest>,
    surface_configs: BTreeMap<SurfaceId, WindowConfig>,
    surface_runners: BTreeMap<SurfaceId, SurfaceRunner<A>>,
    surface_metrics: BTreeMap<SurfaceId, crate::multi_window::SurfaceMetrics>,
    routes: SurfaceRoutes<WindowId>,
    focus_acquired_surfaces: HashSet<SurfaceId>,
    backend_preference: MultiWindowBackendPreference,
    native_surfaces_active: bool,
    fatal_error: Option<MultiWindowRunError>,
    accessibility_waker: Option<EventLoopProxy>,
    completion_error: Option<Rc<RefCell<Option<MultiWindowRunError>>>>,
    application_wakeup_scheduler: ApplicationWakeupScheduler,
    message_ingress: Option<MessageIngress<A::Message>>,
    popup_fonts: PopupFontPrewarm,
}

impl<A: MultiWindowAppLogic + 'static> MultiWindowRunner<A> {
    fn open_surface(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        request: SurfaceRequest,
    ) -> Result<(), MultiWindowRunError> {
        let replacing_popup = request.window.popup().is_some()
            && self
                .surface_configs
                .get(&request.surface)
                .is_some_and(|config| config.popup().is_some());
        if !replacing_popup {
            self.ensure_surface_is_available(request.surface)?;
        }
        let attributes = self.surface_attributes(&request)?;
        if request.window.popup().is_some() {
            self.prepare_popup_open();
        }
        self.ensure_surface_is_available(request.surface)?;
        let prepared = request
            .window
            .popup()
            .filter(|popup| self.is_visible_wayland_layer_parent(popup.parent()))
            .and_then(|_| self.popup_fonts.take_ready());
        let mut runner = self.build_surface_runner(&request, prepared)?;
        if let Some(popup) = request.window.popup()
            && let Some(parent) = self.surface_runners.get(&popup.parent())
        {
            runner.set_transient_keyboard_modifiers(parent.transient_keyboard_modifiers());
        }
        let required_backend = self.backend_preference.required_backend();
        let surface = request.surface;
        let (native, committed_backend) = runner.resume_surface_with_setup(
            event_loop,
            attributes,
            required_backend,
            |window| Self::apply_initial_input_region(surface, &request.window, window),
            |error| surface_error(surface, error.into()),
        )?;
        Self::validate_committed_popup(&request, &runner)?;
        self.register_committed_surface(request, native, runner)?;
        self.backend_preference.retain_committed(committed_backend);
        self.notify_surface_created(surface);
        self.notify_surface_metrics(surface);
        Ok(())
    }

    fn ensure_surface_is_available(&self, surface: SurfaceId) -> Result<(), MultiWindowRunError> {
        if self.surface_configs.contains_key(&surface) {
            return Err(MultiWindowRunError::DuplicateLogicalSurface(surface));
        }
        Ok(())
    }

    fn build_surface_runner(
        &self,
        request: &SurfaceRequest,
        prepared: Option<PreparedPopupFonts>,
    ) -> Result<SurfaceRunner<A>, MultiWindowRunError> {
        let app_state =
            SurfaceAppState::new(request.surface, self.canonical_state.clone(), self.revision);
        let engine = RutterEngine::with_popup_fonts(
            app_state,
            self.font_system.clone(),
            request.window.surface_config(),
            prepared,
        )
        .map_err(|error| surface_error(request.surface, error))?;
        if let Some(waker) = self.accessibility_waker.clone() {
            engine.set_accessibility_waker(waker);
        }
        Ok(RutterRunner::with_engine(engine))
    }

    fn register_committed_surface(
        &mut self,
        request: SurfaceRequest,
        native: WindowId,
        runner: SurfaceRunner<A>,
    ) -> Result<(), MultiWindowRunError> {
        self.routes
            .register_committed(request.surface, native)
            .map_err(|error| route_error(request.surface, error))?;
        self.surface_configs.insert(request.surface, request.window);
        self.surface_runners.insert(request.surface, runner);
        Ok(())
    }

    fn resume_registered_surfaces(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
    ) -> Result<(), MultiWindowRunError> {
        let surfaces: Vec<SurfaceId> = self.surface_configs.keys().copied().collect();
        for surface in surfaces {
            self.resume_registered_surface(event_loop, surface)?;
        }
        Ok(())
    }

    fn resume_registered_surface(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        surface: SurfaceId,
    ) -> Result<(), MultiWindowRunError> {
        let attributes = self.config_for(surface)?.window_attributes();
        let config = self.config_for(surface)?.clone();
        let required_backend = self.backend_preference.required_backend();
        let runner = self.runner_for_mut(surface)?;
        let (native, committed_backend) = runner.resume_surface_with_setup(
            event_loop,
            attributes,
            required_backend,
            |window| Self::apply_initial_input_region(surface, &config, window),
            |error| surface_error(surface, error.into()),
        )?;
        self.routes
            .register_committed(surface, native)
            .map_err(|error| route_error(surface, error))?;
        self.backend_preference.retain_committed(committed_backend);
        Ok(())
    }

    fn apply_initial_input_region(
        surface: SurfaceId,
        config: &WindowConfig,
        window: &dyn winit::window::Window,
    ) -> Result<(), MultiWindowRunError> {
        // Fresh native surfaces already have Full input. Avoid unsupported API
        // calls for every ordinary window on backends without this opt-in API.
        if config.input_region() == &crate::SurfaceInputRegion::Full {
            return Ok(());
        }
        window
            .set_surface_input_region(config.input_region())
            .map_err(|source| MultiWindowRunError::InputRegion { surface, source })
    }

    fn start_pending_surfaces(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
    ) -> Result<(), MultiWindowRunError> {
        let requests = std::mem::take(&mut self.pending_surfaces);
        for request in requests {
            self.open_surface(event_loop, request)?;
        }
        Ok(())
    }

    fn config_for(&self, surface: SurfaceId) -> Result<&WindowConfig, MultiWindowRunError> {
        self.surface_configs
            .get(&surface)
            .ok_or(MultiWindowRunError::UnknownLogicalSurface(surface))
    }

    fn runner_for_mut(
        &mut self,
        surface: SurfaceId,
    ) -> Result<&mut SurfaceRunner<A>, MultiWindowRunError> {
        self.surface_runners
            .get_mut(&surface)
            .ok_or(MultiWindowRunError::UnknownLogicalSurface(surface))
    }

    fn synchronize_and_apply(&mut self, event_loop: &dyn ActiveEventLoop, surface: SurfaceId) {
        let commands = match self.synchronize_surface_state(surface) {
            Ok(commands) => commands,
            Err(error) => return self.terminate_for_error(event_loop, error),
        };
        if let Err(error) = self.apply_surface_commands(event_loop, commands) {
            self.terminate_for_error(event_loop, error);
        }
    }

    /// Returns no commands for a retired surface, without exposing it to the application.
    fn deliver_external_message(
        &mut self,
        surface: SurfaceId,
        message: A::Message,
    ) -> Result<Option<Vec<SurfaceCommand>>, MultiWindowRunError> {
        if !self.surface_configs.contains_key(&surface) {
            return Ok(None);
        }
        self.runner_for_mut(surface)?.deliver_message(message);
        self.synchronize_surface_state(surface).map(Some)
    }

    fn drain_external_messages(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(ingress) = &self.message_ingress else {
            return;
        };
        for (surface, message) in ingress.drain_batch() {
            let commands = match self.deliver_external_message(surface, message) {
                Ok(Some(commands)) => commands,
                Ok(None) => continue,
                Err(error) => return self.terminate_for_error(event_loop, error),
            };
            if let Err(error) = self.apply_surface_commands(event_loop, commands) {
                return self.terminate_for_error(event_loop, error);
            }
            if schedule_iteration_stops(event_loop.exiting(), self.fatal_error.is_some()) {
                return;
            }
        }
    }

    fn synchronize_surface_state(
        &mut self,
        surface: SurfaceId,
    ) -> Result<Vec<SurfaceCommand>, MultiWindowRunError> {
        let published_revision = self.revision;
        let source = self.runner_for_mut(surface)?.app_state_mut();
        if source.revision == published_revision {
            return Ok(Vec::new());
        }
        let model = source.model.clone();
        let revision = source.revision;
        let commands = std::mem::take(&mut source.commands);
        self.publish_surface_state(model, revision);
        Ok(commands)
    }

    fn publish_surface_state(&mut self, model: A::State, revision: u128) {
        self.canonical_state = model.clone();
        self.revision = revision;
        self.synchronize_surface_models(model, revision);
        for runner in self.surface_runners.values_mut() {
            runner.invalidate_and_redraw();
        }
    }

    fn publish_wakeup_state(&mut self, model: A::State, revision: u128) {
        self.canonical_state = model.clone();
        self.revision = revision;
        self.synchronize_surface_models(model, revision);
    }

    fn synchronize_surface_models(&mut self, model: A::State, revision: u128) {
        for runner in self.surface_runners.values_mut() {
            let state = runner.app_state_mut();
            state.model = model.clone();
            state.revision = revision;
            // Publication is a legitimate model transition, even when no parent
            // redraw is requested before a native popup receives its next event.
            runner.invalidate_published_model();
        }
    }

    fn notify_surface_created(&mut self, surface: SurfaceId) {
        A::surface_created(&mut self.canonical_state, surface);
        self.revision += 1;
        let model = self.canonical_state.clone();
        self.publish_surface_state(model, self.revision);
    }

    fn notify_surface_closed(&mut self, surface: SurfaceId) {
        self.surface_metrics.remove(&surface);
        A::surface_closed(&mut self.canonical_state, surface);
        self.revision += 1;
        let model = self.canonical_state.clone();
        self.publish_surface_state(model, self.revision);
    }

    fn handle_close_request(&mut self, event_loop: &dyn ActiveEventLoop, surface: SurfaceId) {
        let behavior = match self.config_for(surface) {
            Ok(config) => config.close_behavior(),
            Err(error) => return self.terminate_for_error(event_loop, error),
        };
        match behavior {
            CloseBehavior::CloseSurface => {
                if let Err(error) = self.close_surface(surface) {
                    self.terminate_for_error(event_loop, error);
                    return;
                }
                self.exit_if_no_surfaces(event_loop);
            }
            CloseBehavior::ExitApplication => event_loop.exit(),
        }
    }

    fn handle_destroyed(&mut self, event_loop: &dyn ActiveEventLoop, native: WindowId) {
        let Some(surface) = self.routes.surface_for(native) else {
            return;
        };
        if let Err(error) = self.close_surface(surface) {
            self.terminate_for_error(event_loop, error);
            return;
        }
        self.exit_if_no_surfaces(event_loop);
    }

    fn process_all_schedules(&mut self, event_loop: &dyn ActiveEventLoop) -> Option<Instant> {
        let surfaces: Vec<SurfaceId> = self.surface_runners.keys().copied().collect();
        let mut earliest = None;
        for surface in surfaces {
            let Some(runner) = self.surface_runners.get_mut(&surface) else {
                continue;
            };
            earliest = minimum_deadline(earliest, runner.process_scheduled_work());
            self.synchronize_and_apply(event_loop, surface);
            if schedule_iteration_stops(event_loop.exiting(), self.fatal_error.is_some()) {
                return None;
            }
        }
        earliest
    }

    fn process_application_wakeup(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        now: Instant,
    ) -> Option<Instant> {
        let poll = self
            .application_wakeup_scheduler
            .poll::<A>(&mut self.canonical_state, now);
        let Some(commands) = poll.commands else {
            return poll.deadline;
        };
        self.revision += 1;
        self.publish_wakeup_state(self.canonical_state.clone(), self.revision);
        if let Err(error) = self.apply_surface_commands(event_loop, commands) {
            self.terminate_for_error(event_loop, error);
            return None;
        }
        A::next_wakeup(&self.canonical_state, now).filter(|deadline| *deadline > now)
    }

    fn next_redraw_deadline(&self, now: Instant) -> Option<Instant> {
        self.surface_runners
            .values()
            .filter_map(|runner| runner.next_redraw_deadline(now))
            .min()
    }

    fn schedule_after_event(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !self.native_surfaces_active || self.fatal_error.is_some() {
            return;
        }
        let now = Instant::now();
        let application = self.process_application_wakeup(event_loop, now);
        if event_loop.exiting() || self.fatal_error.is_some() {
            return;
        }
        // Event/render delivery can introduce a clock after new_events polled
        // scheduled work. Do not replace that clock's timer with an idle Wait.
        let surface = self.next_redraw_deadline(now);
        set_wait_deadline(event_loop, minimum_deadline(application, surface));
    }

    fn release_native_surfaces(&mut self) {
        self.discard_arbitrary_popups();
        self.routes.clear();
        // A resumed native lifetime must publish its initial configure again.
        self.surface_metrics.clear();
        self.focus_acquired_surfaces.clear();
        for runner in self.surface_runners.values_mut() {
            runner.release_surface();
        }
        self.native_surfaces_active = false;
    }

    fn exit_if_no_surfaces(&self, event_loop: &dyn ActiveEventLoop) {
        if self.surface_runners.is_empty() {
            event_loop.exit();
        }
    }

    fn terminate_for_error(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        error: MultiWindowRunError,
    ) {
        if self.fatal_error.is_none() {
            self.fatal_error = Some(error);
        }
        event_loop.exit();
    }
}

impl<A: MultiWindowAppLogic + 'static> ApplicationHandler for MultiWindowRunner<A> {
    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        let surfaces: Vec<SurfaceId> = self.surface_runners.keys().copied().collect();
        for surface in surfaces {
            let Some(runner) = self.surface_runners.get_mut(&surface) else {
                continue;
            };
            runner.refresh_async_toasts();
            runner.process_accessibility_actions();
            if let Some(error) = runner.take_fatal_error() {
                self.terminate_for_error(event_loop, surface_error(surface, error));
                return;
            }
            self.synchronize_and_apply(event_loop, surface);
            if schedule_iteration_stops(event_loop.exiting(), self.fatal_error.is_some()) {
                return;
            }
        }
        if self.native_surfaces_active {
            self.drain_external_messages(event_loop);
        }
        if schedule_iteration_stops(event_loop.exiting(), self.fatal_error.is_some()) {
            return;
        }
        self.schedule_after_event(event_loop);
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.fatal_error.is_some() || self.native_surfaces_active {
            return;
        }
        self.application_wakeup_scheduler.begin_event_cycle();
        let result = if self.surface_runners.is_empty() {
            self.start_pending_surfaces(event_loop)
        } else {
            self.resume_registered_surfaces(event_loop)
        };
        match result {
            Ok(()) => {
                self.native_surfaces_active = true;
                if let Some(ingress) = &self.message_ingress {
                    ingress.rearm();
                }
                self.schedule_after_event(event_loop);
            }
            Err(error) => self.terminate_for_error(event_loop, error),
        }
    }

    fn destroy_surfaces(&mut self, _: &dyn ActiveEventLoop) {
        self.release_native_surfaces();
    }

    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, _: StartCause) {
        self.application_wakeup_scheduler.begin_event_cycle();
        if self.fatal_error.is_some() {
            event_loop.exit();
            return;
        }
        if !self.native_surfaces_active {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let surface_deadline = self.process_all_schedules(event_loop);
        if event_loop.exiting() || self.fatal_error.is_some() {
            return;
        }
        let application_deadline = self.process_application_wakeup(event_loop, Instant::now());
        if event_loop.exiting() || self.fatal_error.is_some() {
            return;
        }
        set_wait_deadline(
            event_loop,
            minimum_deadline(surface_deadline, application_deadline),
        );
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.fatal_error.is_some() {
            return;
        }
        if self.native_surfaces_active {
            if let Err(error) = self.coordinate_native_transients() {
                self.terminate_for_error(event_loop, error);
                return;
            }
            let surfaces: Vec<_> = self.surface_runners.keys().copied().collect();
            for surface in surfaces {
                let Some(runner) = self.surface_runners.get_mut(&surface) else {
                    continue;
                };
                let result = runner.sync_native_menu(event_loop);
                if let Err(error) = result {
                    self.terminate_for_error(event_loop, surface_error(surface, error));
                    return;
                }
                // Native-menu synchronization can deliver an application message.
                // Commit it before a metrics hook publishes the shared model.
                self.synchronize_and_apply(event_loop, surface);
                if event_loop.exiting() || self.fatal_error.is_some() {
                    return;
                }
                self.notify_surface_metrics(surface);
            }
            if !event_loop.exiting() && self.fatal_error.is_none() {
                self.prewarm_popup_fonts();
            }
        }
        self.schedule_after_event(event_loop);
        if let Some(deadline) = self
            .surface_runners
            .values()
            .filter_map(RutterRunner::pending_native_menu_deadline)
            .min()
        {
            let deadline = match event_loop.control_flow() {
                ControlFlow::WaitUntil(scheduled) => deadline.min(scheduled),
                _ => deadline,
            };
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        native: WindowId,
        event: WindowEvent,
    ) {
        let popup_surface = self.surface_runners.iter().find_map(|(surface, runner)| {
            (runner.native_menu_window_id() == Some(native)).then_some(*surface)
        });
        let Some(surface) = popup_surface.or_else(|| self.routes.surface_for(native)) else {
            return;
        };
        if popup_surface.is_some() {
            self.dispatch_surface_event(event_loop, surface, native, event);
            self.schedule_after_event(event_loop);
            return;
        }
        match self.popup_lifecycle_event(surface, &event) {
            Ok(true) => {
                self.schedule_after_event(event_loop);
                return;
            }
            Ok(false) => {}
            Err(error) => return self.terminate_for_error(event_loop, error),
        }
        if let Some((popup, popup_native)) = self.popup_keyboard_target(surface, &event) {
            if let WindowEvent::ModifiersChanged(modifiers) = &event
                && let Some(parent) = self.surface_runners.get_mut(&surface)
            {
                parent.set_transient_keyboard_modifiers(*modifiers);
            }
            self.dispatch_surface_event(event_loop, popup, popup_native, event);
            self.schedule_after_event(event_loop);
            return;
        }
        match event {
            WindowEvent::CloseRequested => self.handle_close_request(event_loop, surface),
            WindowEvent::Destroyed => self.handle_destroyed(event_loop, native),
            event => self.dispatch_surface_event(event_loop, surface, native, event),
        }
        self.schedule_after_event(event_loop);
    }
}

impl<A: MultiWindowAppLogic> Drop for MultiWindowRunner<A> {
    fn drop(&mut self) {
        // Configs retain parent identities until every native child is dropped.
        // No 'static bound is needed to retire routes and notify the canonical model.
        let mut surfaces: Vec<_> = self.surface_configs.keys().copied().collect();
        surfaces.sort_by_key(|surface| self.surface_configs[surface].popup().is_none());
        for surface in surfaces {
            self.routes.remove_surface(surface);
            self.surface_runners.remove(&surface);
            self.surface_configs.remove(&surface);
            A::surface_closed(&mut self.canonical_state, surface);
        }
        if let Some(ingress) = &self.message_ingress {
            ingress.close();
        }
        if let Some(completion_error) = &self.completion_error {
            *completion_error.borrow_mut() = self.fatal_error.take();
        }
    }
}

fn validate_initial_surfaces(requests: &[SurfaceRequest]) -> Result<(), MultiWindowRunError> {
    if requests.is_empty() {
        return Err(MultiWindowRunError::EmptyInitialSurfaces);
    }
    let mut surfaces = HashSet::new();
    for request in requests {
        if !surfaces.insert(request.surface) {
            return Err(MultiWindowRunError::DuplicateLogicalSurface(
                request.surface,
            ));
        }
    }
    Ok(())
}

fn route_error<NativeId: std::fmt::Debug>(
    surface: SurfaceId,
    error: SurfaceRouteRegistrationError<NativeId>,
) -> MultiWindowRunError {
    match error {
        SurfaceRouteRegistrationError::DuplicateLogical(surface) => {
            MultiWindowRunError::DuplicateLogicalSurface(surface)
        }
        SurfaceRouteRegistrationError::DuplicateNative(native) => {
            MultiWindowRunError::NativeRouteConflict {
                surface,
                native: format!("{native:?}"),
            }
        }
    }
}

fn surface_error(
    surface: SurfaceId,
    error: crate::engine::run_error::RutterRunError,
) -> MultiWindowRunError {
    MultiWindowRunError::Surface(surface, error)
}

fn minimum_deadline(current: Option<Instant>, candidate: Option<Instant>) -> Option<Instant> {
    match (current, candidate) {
        (Some(current), Some(candidate)) => Some(current.min(candidate)),
        (Some(current), None) => Some(current),
        (None, candidate) => candidate,
    }
}

fn schedule_iteration_stops(event_loop_exiting: bool, fatal_error: bool) -> bool {
    event_loop_exiting || fatal_error
}

fn set_wait_deadline(event_loop: &dyn ActiveEventLoop, deadline: Option<Instant>) {
    event_loop.set_control_flow(control_flow_for(deadline));
}

fn control_flow_for(deadline: Option<Instant>) -> ControlFlow {
    deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
}

#[cfg(test)]
#[path = "../../tests/unit/multi_runner_unit_tests.rs"]
mod tests;
