// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;

impl<A: MultiWindowAppLogic + 'static> MultiWindowRunner<A> {
    pub(super) fn apply_surface_commands(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        commands: Vec<SurfaceCommand>,
    ) -> Result<(), MultiWindowRunError> {
        for command in commands {
            if self.apply_surface_command(event_loop, command)? {
                return Ok(());
            }
        }
        self.synchronize_popup_size()?;
        self.exit_if_no_surfaces(event_loop);
        Ok(())
    }

    fn apply_surface_command(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        command: SurfaceCommand,
    ) -> Result<bool, MultiWindowRunError> {
        match command {
            SurfaceCommand::Open(request) => self.open_surface(event_loop, request)?,
            SurfaceCommand::Close(surface) => self.close_surface(surface)?,
            SurfaceCommand::SetVisible { surface, visible } => {
                self.set_surface_visibility(surface, visible)?;
            }
            SurfaceCommand::RequestRedraw(surface) => self.request_surface_redraw(surface)?,
            SurfaceCommand::SetInputRegion { surface, region } => {
                self.set_surface_input_region(surface, region)?;
            }
            SurfaceCommand::SetLayerKeyboardInteractivity {
                surface,
                interactivity,
            } => {
                self.set_layer_keyboard_interactivity(surface, interactivity)?;
            }
            SurfaceCommand::Exit => {
                event_loop.exit();
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn close_surface(&mut self, surface: SurfaceId) -> Result<(), MultiWindowRunError> {
        if !self.surface_configs.contains_key(&surface) {
            return Err(MultiWindowRunError::UnknownLogicalSurface(surface));
        }
        self.close_popup_children(surface);
        self.routes.remove_surface(surface);
        self.focus_acquired_surfaces.remove(&surface);
        self.surface_configs.remove(&surface);
        if let Some(runner) = self.surface_runners.get_mut(&surface) {
            runner.release_surface();
        }
        self.surface_runners.remove(&surface);
        self.notify_surface_closed(surface);
        Ok(())
    }

    pub(super) fn apply_automatic_surface_close(
        &mut self,
        surface: SurfaceId,
        closes_automatically: bool,
    ) -> Result<bool, MultiWindowRunError> {
        if !closes_automatically {
            return Ok(false);
        }
        self.close_surface(surface)?;
        Ok(true)
    }

    pub(super) fn set_surface_visibility(
        &mut self,
        surface: SurfaceId,
        visible: bool,
    ) -> Result<(), MultiWindowRunError> {
        self.config_for(surface)?;
        if !visible {
            if self.config_for(surface)?.popup().is_some() {
                return self.close_surface(surface);
            }
            self.close_popup_children(surface);
        }
        self.runner_for_mut(surface)?.set_surface_visible(visible);
        self.surface_configs
            .get_mut(&surface)
            .expect("registered surface config must remain present")
            .set_visible(visible);
        Ok(())
    }

    pub(super) fn request_surface_redraw(
        &mut self,
        surface: SurfaceId,
    ) -> Result<(), MultiWindowRunError> {
        self.config_for(surface)?;
        self.runner_for_mut(surface)?.request_surface_redraw();
        Ok(())
    }

    pub(super) fn set_surface_input_region(
        &mut self,
        surface: SurfaceId,
        region: crate::SurfaceInputRegion,
    ) -> Result<(), MultiWindowRunError> {
        self.config_for(surface)?;
        let runner = self.runner_for_mut(surface)?;
        if let Some(window) = runner.native_window() {
            window
                .set_surface_input_region(&region)
                .map_err(|source| MultiWindowRunError::InputRegion { surface, source })?;
            runner.request_surface_redraw();
        }
        let config = self
            .surface_configs
            .get_mut(&surface)
            .expect("registered surface config must remain present");
        config.set_input_region(region);
        Ok(())
    }

    pub(super) fn set_layer_keyboard_interactivity(
        &mut self,
        surface: SurfaceId,
        interactivity: crate::LayerKeyboardInteractivity,
    ) -> Result<(), MultiWindowRunError> {
        if self.config_for(surface)?.layer_shell().is_none() {
            return Err(MultiWindowRunError::LayerKeyboardInteractivity {
                surface,
                source: winit::error::NotSupportedError::new(
                    "runtime keyboard policy requires an explicit layer-shell configuration",
                )
                .into(),
            });
        }
        let runner = self.runner_for_mut(surface)?;
        if let Some(window) = runner.native_window() {
            window
                .set_layer_keyboard_interactivity(interactivity)
                .map_err(|source| MultiWindowRunError::LayerKeyboardInteractivity {
                    surface,
                    source,
                })?;
            runner.request_surface_redraw();
        }
        self.surface_configs
            .get_mut(&surface)
            .expect("registered surface config must remain present")
            .set_layer_keyboard_interactivity(interactivity);
        Ok(())
    }
}
