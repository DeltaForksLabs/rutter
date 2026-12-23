// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! One speculative font collection per runtime, independent of any native surface.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{MultiWindowAppLogic, MultiWindowRunner, RutterRunner, SurfaceId};
use crate::render::rich_text::PreparedPopupFonts;

#[derive(Default)]
pub(super) enum PopupFontPrewarm {
    #[default]
    Empty,
    Preparing(Receiver<PreparedPopupFonts>),
    Unavailable,
}

impl PopupFontPrewarm {
    fn prepare(&mut self) {
        if !matches!(self, Self::Empty) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        match thread::Builder::new()
            .name("rutter-popup-fonts".into())
            .spawn(move || match PreparedPopupFonts::prepare() {
                Ok(fonts) => {
                    // The runtime may have shut down before preparation finished.
                    let _ = sender.send(fonts);
                }
                Err(reason) => eprintln!("rutter: cannot prewarm popup fonts: {reason}"),
            }) {
            Ok(_) => *self = Self::Preparing(receiver),
            Err(error) => {
                eprintln!("rutter: cannot start popup font worker: {error}");
                *self = Self::Unavailable;
            }
        }
    }

    pub(super) fn take_ready(&mut self) -> Option<PreparedPopupFonts> {
        let Self::Preparing(receiver) = self else {
            return None;
        };
        match receiver.try_recv() {
            Ok(fonts) => {
                *self = Self::Empty;
                Some(fonts)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                *self = Self::Unavailable;
                None
            }
        }
    }
}

impl<A: MultiWindowAppLogic + 'static> MultiWindowRunner<A> {
    pub(super) fn is_visible_wayland_layer_parent(&self, surface: SurfaceId) -> bool {
        let Some(config) = self.surface_configs.get(&surface) else {
            return false;
        };
        config.is_visible()
            && (config.panel().is_some() || config.layer_shell().is_some())
            && self
                .surface_runners
                .get(&surface)
                .and_then(RutterRunner::native_window)
                .and_then(|window| window.window_handle().ok())
                .is_some_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)))
    }

    pub(super) fn prewarm_popup_fonts(&mut self) {
        if matches!(self.popup_fonts, PopupFontPrewarm::Empty)
            && self.arbitrary_popup().is_none()
            && self
                .surface_configs
                .keys()
                .any(|&surface| self.is_visible_wayland_layer_parent(surface))
        {
            self.popup_fonts.prepare();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn opening_before_font_preparation_finishes_takes_the_cold_path() {
        let (sender, receiver) = mpsc::channel();
        let mut prewarm = PopupFontPrewarm::Preparing(receiver);
        assert!(prewarm.take_ready().is_none());
        assert!(matches!(prewarm, PopupFontPrewarm::Preparing(_)));
        drop(sender);
        assert!(prewarm.take_ready().is_none());
        assert!(matches!(prewarm, PopupFontPrewarm::Unavailable));
    }

    #[test]
    fn completed_worker_result_is_consumed_once() {
        let mut prewarm = PopupFontPrewarm::default();
        prewarm.prepare();
        let PopupFontPrewarm::Preparing(receiver) = &prewarm else {
            panic!("popup font worker did not start");
        };
        let fonts = receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("worker should transfer a prepared font collection");
        let (sender, receiver) = mpsc::channel();
        assert!(sender.send(fonts).is_ok());
        let mut prewarm = PopupFontPrewarm::Preparing(receiver);
        assert!(prewarm.take_ready().is_some());
        assert!(matches!(prewarm, PopupFontPrewarm::Empty));
        assert!(prewarm.take_ready().is_none());
    }
}
