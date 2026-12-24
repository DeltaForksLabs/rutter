// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.
use crate::app::{
    ContextMenuTarget, LogicalPointerPosition, SecondaryPointerContext, ShortcutEvent,
    ShortcutOutcome,
};
use crate::engine::run_error::RutterRunError;
use crate::i18n::Locale;
use crate::input_limits::{InputKind, InputLimits};
use crate::pointer::SelectedTextDrag;
use crate::render::text::TextShapeCacheLimits;
use crate::widget::Widget;
use arboard::Clipboard;
use cosmic_text::FontSystem;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::hash::Hash;
use std::time::Instant;
use winit::error::EventLoopError;
mod ingress;
mod popup;
mod window_config;
pub(crate) use ingress::MessageIngress;
pub use ingress::{
    MAX_MESSAGE_INGRESS_CAPACITY, MessageIngressConfig, MessageIngressConfigError,
    MessageIngressError, MultiWindowMessageSender,
};
pub use popup::{PopupAnchor, PopupConfig, PopupConfigError, PopupConstraints, PopupDirection};
pub use window_config::{
    CloseBehavior, WindowConfig, WindowConfigError, WindowLevel, WindowPosition, WindowSize,
};
pub use winit::window::{
    Layer, LayerAnchors, LayerExclusiveZone, LayerKeyboardInteractivity, LayerMargins, LayerOutput,
    LayerShellConfig, LayerShellConfigError, MAX_SURFACE_INPUT_RECTANGLES, PanelConfig,
    PanelConfigError, PanelEdge, PanelFocus, PanelMargins, PanelOutput, SurfaceInputRect,
    SurfaceInputRectangles, SurfaceInputRegion, SurfaceInputRegionError,
};
/// Stable application-owned identity for one logical surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SurfaceId(u64);
impl SurfaceId {
    /// Identity of the default initial surface.
    /// ```
    /// assert_eq!(rutter::multi_window::SurfaceId::PRIMARY.get(), 0);
    /// ```
    pub const PRIMARY: Self = Self(0);
    /// Creates a logical surface identity from an application-defined value.
    /// ```
    /// assert_eq!(rutter::multi_window::SurfaceId::new(7).get(), 7);
    /// ```
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
    /// Returns the application-defined identity value.
    /// ```
    /// assert_eq!(rutter::multi_window::SurfaceId::new(9).get(), 9);
    /// ```
    pub const fn get(self) -> u64 {
        self.0
    }
}
/// Describes one logical surface requested from the runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRequest {
    pub surface: SurfaceId,
    pub window: WindowConfig,
}
impl SurfaceRequest {
    /// Creates a request pairing a logical identity with window settings.
    /// ```
    /// use rutter::multi_window::{SurfaceId, SurfaceRequest, WindowConfig};
    /// assert_eq!(SurfaceRequest::new(SurfaceId::PRIMARY, WindowConfig::default()).surface, SurfaceId::PRIMARY);
    /// ```
    pub fn new(surface: SurfaceId, window: WindowConfig) -> Self {
        Self { surface, window }
    }
}
/// Runtime operations emitted by application updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceCommand {
    /// Creates and registers a new logical surface.
    /// An already-open popup ID is closed/recreated; ordinary duplicate IDs fail.
    Open(SurfaceRequest),
    /// Closes and unregisters one logical surface.
    Close(SurfaceId),
    /// Changes native visibility and preserves it across suspension and resume.
    /// Hiding a popup closes it; hiding its parent also closes the popup.
    SetVisible { surface: SurfaceId, visible: bool },
    /// Updates native pointer/touch geometry and requests a frame for its commit.
    /// Retained only after native success, or deferred while suspended. Does not
    /// change alpha, keyboard interactivity, shell roles or popup grabs.
    SetInputRegion {
        surface: SurfaceId,
        region: SurfaceInputRegion,
    },
    /// Queues keyboard policy on a live layer surface and requests its commit frame.
    /// `OnDemand` requires layer-shell v4. Success is not a focus grant or denial;
    /// observe `SurfaceEvent::FocusChanged`. Retains successful policy across resume
    /// and defers while suspended. Unsupported roles/backends return an error.
    SetLayerKeyboardInteractivity {
        surface: SurfaceId,
        interactivity: LayerKeyboardInteractivity,
    },
    /// Requests an asynchronous redraw without invalidating layout.
    RequestRedraw(SurfaceId),
    /// Stops the complete multi-window application.
    Exit,
}

/// Native lifecycle events exposed to application logic for one surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceEvent {
    /// Reports whether the native window gained or lost keyboard focus.
    FocusChanged(bool),
}

/// Actual configured drawable metrics, independent of requested panel geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceMetrics {
    /// Actual physical buffer dimensions used by the renderer.
    pub physical_size: (u32, u32),
    /// Compositor-configured logical viewport, without fractional buffer rounding.
    pub logical_size: (f64, f64),
    /// Physical pixels per logical pixel.
    pub scale_factor: f64,
    /// Compositor's stable output name when advertised/entered; None is unknown.
    pub output_name: Option<String>,
    /// Negotiated native role version; None for ordinary Settings windows.
    pub layer_shell_version: Option<u32>,
}

/// Elm-style application contract for a runtime with multiple native windows.
pub trait MultiWindowAppLogic {
    type State: Clone;
    type Message: Clone + Debug;
    /// Creates the state used by [`MultiWindowRunner::run`](crate::MultiWindowRunner::run).
    /// Injected startup through [`MultiWindowRunner::run_with`](crate::MultiWindowRunner::run_with)
    /// or [`MultiWindowRunner::run_with_state`](crate::MultiWindowRunner::run_with_state) bypasses
    /// this hook.
    fn new(font_system: &mut FontSystem) -> Self::State;
    /// Returns surfaces for the default runner startup path.
    ///
    /// The default contains only [`SurfaceId::PRIMARY`]. Injected startup bypasses this hook.
    fn initial_surfaces() -> Vec<SurfaceRequest> {
        vec![SurfaceRequest::new(
            SurfaceId::PRIMARY,
            WindowConfig::default(),
        )]
    }
    /// Produces the widget tree for one logical surface.
    fn view<'a>(state: &'a mut Self::State, surface: SurfaceId) -> Widget<'a, Self::Message>;
    /// Observes a surface after its native window and backend are committed.
    fn surface_created(_state: &mut Self::State, _surface: SurfaceId) {}
    /// Observes initial configured size and subsequent size/scale/output changes.
    /// Called on the existing runner thread; invalidate renderer-neutral layout here.
    fn surface_metrics_changed(
        _state: &mut Self::State,
        _surface: SurfaceId,
        _metrics: SurfaceMetrics,
    ) {
    }
    /// Observes logical removal after the native route has been retired.
    /// Includes native popup dismissal, transient discard on suspension, and shutdown.
    fn surface_closed(_state: &mut Self::State, _surface: SurfaceId) {}
    /// Processes one native surface event and returns requested runtime operations.
    ///
    /// Temporary surfaces can opt into automatic focus-loss closure through
    /// [`WindowConfig::with_close_on_focus_loss`]. Override this hook when focus must also mutate
    /// application state or issue additional commands.
    ///
    /// ```
    /// use rutter::{SurfaceCommand, SurfaceEvent, SurfaceId};
    ///
    /// fn focus_commands(surface: SurfaceId, event: SurfaceEvent) -> Vec<SurfaceCommand> {
    ///     match event {
    ///         SurfaceEvent::FocusChanged(false) => vec![SurfaceCommand::Close(surface)],
    ///         SurfaceEvent::FocusChanged(true) => Vec::new(),
    ///     }
    /// }
    /// ```
    fn surface_event(
        _state: &mut Self::State,
        _surface: SurfaceId,
        _event: SurfaceEvent,
    ) -> Vec<SurfaceCommand> {
        Vec::new()
    }
    /// Observes native mouse entry/movement (`Some`) and leave (`None`).
    ///
    /// Positions are surface-local logical pixels, scaled once by the host. Reports
    /// include unpressed movement over child controls, independently of hit testing.
    /// This hook neither captures nor consumes input and does not request focus.
    /// Native menu windows are not reported as their owning application surface.
    /// Return `None` (the default) only when application state is unchanged and
    /// no commands are needed. The host then skips revision changes and model
    /// publication, preserving other surfaces' cached layouts. Do not mutate
    /// state and return `None`: that mutation would not be published.
    ///
    /// Return `Some(Vec::new())` to explicitly publish a state change, or
    /// `Some(commands)` to publish and perform runtime actions. These responses
    /// use the normal revision, command and wakeup lifecycle. Include
    /// [`SurfaceCommand::RequestRedraw`] for visual changes; publication alone
    /// does not request a frame.
    fn surface_pointer_hovered(
        _state: &mut Self::State,
        _surface: SurfaceId,
        _position: Option<LogicalPointerPosition>,
    ) -> Option<Vec<SurfaceCommand>> {
        None
    }
    /// Processes a source-aware message and returns requested runtime operations.
    fn update(
        state: &mut Self::State,
        surface: SurfaceId,
        message: Self::Message,
        clipboard: &mut Clipboard,
    ) -> Vec<SurfaceCommand>;
    /// Observes an unclaimed secondary-button press on one logical surface.
    ///
    /// The returned commands can open a separate popup surface at a position
    /// derived from the source surface and logical client coordinates.
    fn secondary_pointer_pressed(
        _state: &mut Self::State,
        _surface: SurfaceId,
        _position: LogicalPointerPosition,
    ) -> Vec<SurfaceCommand> {
        Vec::new()
    }
    /// Observes an unclaimed secondary-button press with native positioning context.
    ///
    /// The default forwards logical coordinates to [`Self::secondary_pointer_pressed`], preserving
    /// existing implementations while allowing native popup placement where desktop coordinates
    /// are available.
    fn secondary_pointer_pressed_with_context(
        state: &mut Self::State,
        surface: SurfaceId,
        context: SecondaryPointerContext,
    ) -> Vec<SurfaceCommand> {
        Self::secondary_pointer_pressed(state, surface, context.client_position())
    }
    /// Produces a message to process before an in-surface context menu opens on one surface.
    ///
    /// Return a selection message for the targeted menu so [`Self::update`] applies the state
    /// transition before the menu overlay is rendered. Use stable manual context-menu IDs when
    /// mapping a target to shared application data. [`ContextMenuTarget::virtual_item`] identifies
    /// the pressed row or cell when a menu wraps a virtual list or grid.
    ///
    /// ```rust
    /// use rutter::{ContextMenuTarget, SurfaceId};
    ///
    /// #[derive(Clone, Debug, PartialEq)]
    /// enum FileMessage { Select(u64) }
    ///
    /// fn context_menu_message(
    ///     _surface: SurfaceId,
    ///     target: ContextMenuTarget,
    /// ) -> Option<FileMessage> {
    ///     Some(FileMessage::Select(target.id()))
    /// }
    /// ```
    fn context_menu_opening(
        _state: &Self::State,
        _surface: SurfaceId,
        _target: ContextMenuTarget,
    ) -> Option<Self::Message> {
        None
    }
    /// Native menu failure on the invoking surface, with the same fallback
    /// contract as `AppLogic::native_menu_unavailable`.
    fn native_menu_unavailable(
        _state: &Self::State,
        _surface: SurfaceId,
        _failure: crate::app::NativeMenuFailure,
    ) -> Option<Self::Message> {
        None
    }

    /// Matches a pressed key delivered to one focused Rutter surface.
    ///
    /// This hook is surface-local and does not register a global desktop shortcut. Return
    /// [`ShortcutOutcome::Message`] to route a typed message through [`Self::update`], or leave
    /// unmatched events as [`ShortcutOutcome::Ignored`] so normal input and widget behavior runs.
    ///
    /// ```rust
    /// use rutter::{ShortcutEvent, ShortcutKey, ShortcutNamedKey, ShortcutOutcome, SurfaceId};
    ///
    /// #[derive(Clone, Debug)]
    /// enum Message { Close }
    ///
    /// fn shortcut(surface: SurfaceId, event: ShortcutEvent) -> ShortcutOutcome<Message> {
    ///     match (surface, event.key) {
    ///         (_, ShortcutKey::Named(ShortcutNamedKey::Escape)) => ShortcutOutcome::Message(Message::Close),
    ///         _ => ShortcutOutcome::Ignored,
    ///     }
    /// }
    ///
    /// let _ = shortcut;
    /// ```
    fn shortcut(
        _state: &Self::State,
        _surface: SurfaceId,
        _event: ShortcutEvent,
    ) -> ShortcutOutcome<Self::Message> {
        ShortcutOutcome::Ignored
    }
    /// Returns the next monotonic deadline for application-owned timed work.
    ///
    /// Return `None` to disable wakeups without polling or redraws. Rutter calls this after
    /// startup and state transitions, then waits with its event-loop-owned monotonic clock.
    ///
    /// ```
    /// use std::time::{Duration, Instant};
    ///
    /// fn next_minute_boundary(now: Instant) -> Option<Instant> {
    ///     Some(now + Duration::from_secs(60))
    /// }
    /// ```
    fn next_wakeup(_state: &Self::State, _now: Instant) -> Option<Instant> {
        None
    }

    /// Optionally controls the logical size of an already-open native popup.
    ///
    /// After applying window commands, the runner compares this size with the
    /// last request and adjusts the same popup and anchor without a new grab.
    /// Return `None` to leave its requested size unchanged. Use the open
    /// request for initial size and [`SurfaceMetrics`] for configured size;
    /// the compositor may constrain it or ignore live resizing (Wayland
    /// requires `xdg_popup` v3). No other window roles are affected.
    fn popup_size(_state: &Self::State, _surface: SurfaceId) -> Option<WindowSize> {
        None
    }

    /// Handles one due application wakeup on Rutter's event-loop thread.
    ///
    /// Return normal [`SurfaceCommand`] values to redraw or change affected surfaces, then return
    /// a replacement deadline from [`Self::next_wakeup`] when more timed work remains.
    ///
    /// ```
    /// use rutter::{SurfaceCommand, SurfaceId};
    ///
    /// let commands = vec![SurfaceCommand::RequestRedraw(SurfaceId::PRIMARY)];
    /// assert_eq!(commands.len(), 1);
    /// ```
    fn wakeup(_state: &mut Self::State, _now: Instant) -> Vec<SurfaceCommand> {
        Vec::new()
    }
    /// Returns the application theme.
    fn theme() -> crate::theme::Theme {
        crate::theme::Theme::default()
    }
    /// Resolves the application theme from its current shared state.
    ///
    /// The default delegates to [`Self::theme`], preserving existing implementations.
    ///
    /// ```rust
    /// use rutter::{MultiWindowAppLogic, Theme};
    ///
    /// fn active_theme<A: MultiWindowAppLogic>(state: &A::State) -> Theme {
    ///     A::theme_for(state)
    /// }
    /// ```
    fn theme_for(_state: &Self::State) -> crate::theme::Theme {
        Self::theme()
    }
    /// Returns the locale used for layout direction and catalogs.
    fn locale() -> Locale {
        Locale::default()
    }
    /// Returns limits for one resolved input.
    fn input_limits(_id: u64, kind: InputKind) -> InputLimits {
        InputLimits::for_kind(kind)
    }

    /// Opts one resolved input ID on a surface into dragging a highlighted substring.
    /// Defaults to ordinary text selection with no drag source.
    fn selected_text_drag(
        _state: &Self::State,
        _surface: SurfaceId,
        _id: u64,
    ) -> Option<SelectedTextDrag<Self::Message>> {
        None
    }
    /// Captured declaration preferred over the legacy selected-text hook.
    fn selected_text_drag_with(
        _state: &Self::State,
        _surface: SurfaceId,
        _id: u64,
    ) -> Option<crate::SelectedTextDragWith<Self::Message>> {
        None
    }
    /// Returns the runtime's shaping-cache budget.
    fn text_shape_cache_limits() -> TextShapeCacheLimits {
        TextShapeCacheLimits::default()
    }
}
/// Describes controlled failures in the multi-window runtime.
#[derive(Debug)]
pub enum MultiWindowRunError {
    /// Updating layer keyboard policy failed; the previous policy is retained.
    LayerKeyboardInteractivity {
        surface: SurfaceId,
        source: winit::error::RequestError,
    },
    /// Applying native input geometry failed; the previous policy is retained.
    InputRegion {
        surface: SurfaceId,
        source: winit::error::RequestError,
    },
    /// A native popup request failed validation or live-parent resolution.
    Popup {
        surface: SurfaceId,
        parent: SurfaceId,
        reason: String,
    },
    EventLoop(EventLoopError),
    Surface(SurfaceId, RutterRunError),
    MessageIngressConfig(MessageIngressConfigError),
    DuplicateLogicalSurface(SurfaceId),
    NativeRouteConflict {
        surface: SurfaceId,
        native: String,
    },
    UnknownLogicalSurface(SurfaceId),
    EmptyInitialSurfaces,
    Startup(Box<dyn Error + Send + Sync>),
}
impl Display for MultiWindowRunError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LayerKeyboardInteractivity { surface, source } => write!(
                formatter,
                "setting layer keyboard interactivity for surface {surface:?} failed: {source}; expected a live supported layer surface"
            ),
            Self::InputRegion { surface, source } => write!(
                formatter,
                "setting native input region for surface {surface:?} failed: {source}; expected a live supported native surface"
            ),
            Self::Popup {
                surface,
                parent,
                reason,
            } => write!(
                formatter,
                "native popup {surface:?} with parent {parent:?} failed: {reason}"
            ),
            Self::EventLoop(error) => write!(formatter, "event loop failed: {error}"),
            Self::Surface(surface, error) => write!(
                formatter,
                "surface {surface:?} failed: {error}; expected successful initialization or an operation on its isolated runtime"
            ),
            Self::MessageIngressConfig(error) => {
                write!(formatter, "invalid message ingress configuration: {error}")
            }
            Self::DuplicateLogicalSurface(surface) => write!(
                formatter,
                "surface {surface:?} is already registered; expected each logical surface ID to have one owner"
            ),
            Self::NativeRouteConflict { surface, native } => write!(
                formatter,
                "surface {surface:?} received existing native window route {native}; expected each committed Winit WindowId to be unique"
            ),
            Self::UnknownLogicalSurface(surface) => write!(
                formatter,
                "surface {surface:?} is not registered; expected a committed logical surface"
            ),
            Self::EmptyInitialSurfaces => formatter.write_str(
                "initial surface registry is empty; expected at least one logical surface",
            ),
            Self::Startup(error) => write!(
                formatter,
                "multi-window startup failed: {error}; expected the injected state factory to initialize successfully"
            ),
        }
    }
}
impl Error for MultiWindowRunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::LayerKeyboardInteractivity { source, .. } => Some(source),
            Self::InputRegion { source, .. } => Some(source),
            Self::EventLoop(error) => Some(error),
            Self::Surface(_, error) => Some(error),
            Self::MessageIngressConfig(error) => Some(error),
            Self::Startup(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}
impl From<EventLoopError> for MultiWindowRunError {
    fn from(error: EventLoopError) -> Self {
        Self::EventLoop(error)
    }
}
impl From<MessageIngressConfigError> for MultiWindowRunError {
    fn from(error: MessageIngressConfigError) -> Self {
        Self::MessageIngressConfig(error)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceRouteRegistrationError<NativeId> {
    DuplicateLogical(SurfaceId),
    DuplicateNative(NativeId),
}
pub(crate) struct SurfaceRoutes<NativeId> {
    native_by_surface: HashMap<SurfaceId, NativeId>,
    surface_by_native: HashMap<NativeId, SurfaceId>,
}
impl<NativeId: Copy + Eq + Hash> SurfaceRoutes<NativeId> {
    pub(crate) fn new() -> Self {
        Self {
            native_by_surface: HashMap::new(),
            surface_by_native: HashMap::new(),
        }
    }
    pub(crate) fn register_committed(
        &mut self,
        surface: SurfaceId,
        native: NativeId,
    ) -> Result<(), SurfaceRouteRegistrationError<NativeId>> {
        if self.native_by_surface.contains_key(&surface) {
            return Err(SurfaceRouteRegistrationError::DuplicateLogical(surface));
        }
        if self.surface_by_native.contains_key(&native) {
            return Err(SurfaceRouteRegistrationError::DuplicateNative(native));
        }
        self.native_by_surface.insert(surface, native);
        self.surface_by_native.insert(native, surface);
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn native_for(&self, surface: SurfaceId) -> Option<NativeId> {
        self.native_by_surface.get(&surface).copied()
    }
    pub(crate) fn surface_for(&self, native: NativeId) -> Option<SurfaceId> {
        self.surface_by_native.get(&native).copied()
    }
    pub(crate) fn remove_surface(&mut self, surface: SurfaceId) -> Option<NativeId> {
        let native = self.native_by_surface.remove(&surface)?;
        self.surface_by_native.remove(&native);
        Some(native)
    }
    #[cfg(test)]
    pub(crate) fn remove_native(&mut self, native: NativeId) -> Option<SurfaceId> {
        let surface = self.surface_by_native.remove(&native)?;
        self.native_by_surface.remove(&surface);
        Some(surface)
    }
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.native_by_surface.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.native_by_surface.clear();
        self.surface_by_native.clear();
    }
}
#[cfg(test)]
#[path = "../../tests/unit/multi_window_unit_tests.rs"]
mod tests;
