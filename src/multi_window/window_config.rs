// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::window::{WindowAttributes, WindowLevel as WinitWindowLevel};

/// Positive physical dimensions requested for a window's inner surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSize {
    width: u32,
    height: u32,
}

impl WindowSize {
    /// Validates positive width and height dimensions.
    /// ```
    /// let size = rutter::WindowSize::new(800, 600).unwrap();
    /// assert_eq!((size.width(), size.height()), (800, 600));
    /// ```
    pub const fn new(width: u32, height: u32) -> Result<Self, WindowConfigError> {
        if width == 0 || height == 0 {
            return Err(WindowConfigError::InvalidSize { width, height });
        }
        Ok(Self { width, height })
    }

    /// Returns the validated width.
    /// ```
    /// assert_eq!(rutter::WindowSize::new(320, 240).unwrap().width(), 320);
    /// ```
    pub const fn width(self) -> u32 {
        self.width
    }

    /// Returns the validated height.
    /// ```
    /// assert_eq!(rutter::WindowSize::new(320, 240).unwrap().height(), 240);
    /// ```
    pub const fn height(self) -> u32 {
        self.height
    }
}

/// Requested physical desktop coordinates for a native window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPosition {
    x: i32,
    y: i32,
}

impl WindowPosition {
    /// Creates a position; negative coordinates support monitors left or above the origin.
    /// ```
    /// let position = rutter::WindowPosition::new(-120, 80);
    /// assert_eq!((position.x(), position.y()), (-120, 80));
    /// ```
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Returns the requested horizontal coordinate.
    /// ```
    /// assert_eq!(rutter::WindowPosition::new(40, 20).x(), 40);
    /// ```
    pub const fn x(self) -> i32 {
        self.x
    }

    /// Returns the requested vertical coordinate.
    /// ```
    /// assert_eq!(rutter::WindowPosition::new(40, 20).y(), 20);
    /// ```
    pub const fn y(self) -> i32 {
        self.y
    }
}

/// Requested stacking level relative to other native windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowLevel {
    /// Requests placement below normal windows.
    AlwaysOnBottom,
    /// Uses the platform's normal window level.
    #[default]
    Normal,
    /// Requests placement above normal windows.
    AlwaysOnTop,
}

impl From<WindowLevel> for WinitWindowLevel {
    fn from(level: WindowLevel) -> Self {
        match level {
            WindowLevel::AlwaysOnBottom => Self::AlwaysOnBottom,
            WindowLevel::Normal => Self::Normal,
            WindowLevel::AlwaysOnTop => Self::AlwaysOnTop,
        }
    }
}

/// Determines what a close request does to the application registry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CloseBehavior {
    /// Removes only the requested surface.
    #[default]
    CloseSurface,
    /// Exits the entire application.
    ExitApplication,
}

/// Startup and lifecycle settings for one native window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowConfig {
    popup: Option<Box<super::PopupConfig>>,
    panel: Option<Box<winit::window::PanelConfig>>,
    layer_shell: Option<winit::window::LayerShellConfig>,
    input_region: winit::window::SurfaceInputRegion,
    title: String,
    transparent: bool,
    decorations: bool,
    resizable: bool,
    visible: bool,
    close_on_focus_loss: bool,
    inner_size: Option<WindowSize>,
    min_inner_size: Option<WindowSize>,
    max_inner_size: Option<WindowSize>,
    position: Option<WindowPosition>,
    window_level: WindowLevel,
    close_behavior: CloseBehavior,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            popup: None,
            panel: None,
            layer_shell: None,
            input_region: winit::window::SurfaceInputRegion::Full,
            title: "Rutter".to_string(),
            transparent: false,
            decorations: true,
            resizable: true,
            visible: true,
            close_on_focus_loss: false,
            inner_size: None,
            min_inner_size: None,
            max_inner_size: None,
            position: None,
            window_level: WindowLevel::default(),
            close_behavior: CloseBehavior::default(),
        }
    }
}

macro_rules! bool_window_setting {
    ($builder:ident, $accessor:ident, $field:ident, $description:literal) => {
        #[doc = concat!("Sets whether ", $description, ".\n```\nlet value = rutter::WindowConfig::default().", stringify!($builder), "(true);\nassert!(value.", stringify!($accessor), "());\n```")]
        pub const fn $builder(mut self, value: bool) -> Self {
            self.$field = value;
            self
        }
        #[doc = concat!("Reports whether ", $description, ".\n```\nlet value = rutter::WindowConfig::default().", stringify!($builder), "(true);\nassert!(value.", stringify!($accessor), "());\n```")]
        pub const fn $accessor(&self) -> bool {
            self.$field
        }
    };
}

impl WindowConfig {
    /// Sets native pointer/touch input geometry in surface-local logical pixels.
    /// Does not change alpha, keyboard focus, popup grabs or native shell roles.
    /// Non-default policies fail creation on unsupported backends.
    pub fn with_input_region(mut self, region: winit::window::SurfaceInputRegion) -> Self {
        self.input_region = region;
        self
    }

    /// Returns the owned input policy, preserved across native suspension/resume.
    pub fn input_region(&self) -> &winit::window::SurfaceInputRegion {
        &self.input_region
    }

    /// Opts into a native parented popup with ordinary application content.
    /// By default, Wayland requires opening inside the actual parent's input press
    /// callback; use [`super::PopupConfig::with_grab(false)`] for a non-grabbing popup.
    /// The runtime validates the live parent and rejects conflicting roles/geometry hints.
    /// Decorations and interactive resizing are disabled for this native role.
    pub fn with_popup(mut self, popup: super::PopupConfig) -> Self {
        self.set_popup(popup);
        self
    }

    /// Returns the validated popup request, if selected.
    pub fn popup(&self) -> Option<&super::PopupConfig> {
        self.popup.as_deref()
    }

    pub(crate) fn set_popup(&mut self, popup: super::PopupConfig) {
        self.popup = Some(Box::new(popup));
    }

    pub(crate) fn validate_popup(&self) -> Result<(), super::PopupConfigError> {
        if self.popup.is_some()
            && (self.panel.is_some()
                || self.layer_shell.is_some()
                || self.position.is_some()
                || self.inner_size.is_some()
                || self.min_inner_size.is_some()
                || self.max_inner_size.is_some()
                || self.window_level != WindowLevel::Normal
                || !self.visible
                || self.close_behavior != CloseBehavior::CloseSurface)
        {
            return Err(super::PopupConfigError::ConflictingWindowHints);
        }
        Ok(())
    }

    /// Requests a native Wayland layer panel or managed X11 EWMH dock.
    /// Unsupported backends and conflicting geometry hints fail at creation.
    pub fn with_panel(mut self, config: winit::window::PanelConfig) -> Self {
        self.panel = Some(Box::new(config));
        self
    }
    /// Returns the immutable native panel request.
    pub fn panel(&self) -> Option<&winit::window::PanelConfig> {
        self.panel.as_deref()
    }
    /// Requests a real Wayland layer surface. Creation fails if unavailable;
    /// ordinary window position/size/decorations hints do not define this role.
    /// ```
    /// use rutter::{LayerAnchors, LayerShellConfig, WindowConfig};
    /// let layer = LayerShellConfig::new("panel", LayerAnchors::TOP, 640, 32).unwrap();
    /// let window = WindowConfig::default().with_layer_shell(layer);
    /// assert_eq!(window.layer_shell().unwrap().logical_size(), (640, 32));
    /// ```
    pub fn with_layer_shell(mut self, config: winit::window::LayerShellConfig) -> Self {
        self.layer_shell = Some(config);
        self
    }
    /// Returns the native layer role request, if any.
    pub fn layer_shell(&self) -> Option<&winit::window::LayerShellConfig> {
        self.layer_shell.as_ref()
    }
    /// Sets the native window title.
    /// ```
    /// assert_eq!(rutter::WindowConfig::default().with_title("Editor").title(), "Editor");
    /// ```
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Returns the configured native window title.
    /// ```
    /// assert_eq!(rutter::WindowConfig::default().title(), "Rutter");
    /// ```
    pub fn title(&self) -> &str {
        &self.title
    }

    bool_window_setting!(
        with_transparent,
        is_transparent,
        transparent,
        "compositor transparency is requested"
    );
    bool_window_setting!(
        with_decorations,
        has_decorations,
        decorations,
        "native decorations are requested"
    );
    bool_window_setting!(
        with_resizable,
        is_resizable,
        resizable,
        "the native window may be resized"
    );
    bool_window_setting!(
        with_visible,
        is_visible,
        visible,
        "the native window is initially visible"
    );
    bool_window_setting!(
        with_close_on_focus_loss,
        closes_on_focus_loss,
        close_on_focus_loss,
        "the surface closes after gaining and then losing native focus"
    );

    /// Validates and sets the requested inner dimensions.
    /// ```
    /// let config = rutter::WindowConfig::default().with_inner_size(800, 600).unwrap();
    /// assert_eq!(config.inner_size().unwrap().width(), 800);
    /// ```
    pub fn with_inner_size(mut self, width: u32, height: u32) -> Result<Self, WindowConfigError> {
        self.inner_size = Some(WindowSize::new(width, height)?);
        Ok(self)
    }

    /// Returns the requested inner dimensions, if specified.
    /// ```
    /// assert!(rutter::WindowConfig::default().inner_size().is_none());
    /// ```
    pub const fn inner_size(&self) -> Option<WindowSize> {
        self.inner_size
    }

    /// Validates and sets the minimum inner dimensions.
    /// ```
    /// let config = rutter::WindowConfig::default().with_min_inner_size(320, 200).unwrap();
    /// assert_eq!(config.min_inner_size().unwrap().height(), 200);
    /// ```
    pub fn with_min_inner_size(
        mut self,
        width: u32,
        height: u32,
    ) -> Result<Self, WindowConfigError> {
        self.min_inner_size = Some(WindowSize::new(width, height)?);
        validate_size_bounds(self.min_inner_size, self.max_inner_size)?;
        Ok(self)
    }

    /// Returns the minimum inner dimensions, if specified.
    /// ```
    /// assert!(rutter::WindowConfig::default().min_inner_size().is_none());
    /// ```
    pub const fn min_inner_size(&self) -> Option<WindowSize> {
        self.min_inner_size
    }

    /// Validates and sets the maximum inner dimensions.
    /// ```
    /// let config = rutter::WindowConfig::default().with_max_inner_size(1280, 900).unwrap();
    /// assert_eq!(config.max_inner_size().unwrap().width(), 1280);
    /// ```
    pub fn with_max_inner_size(
        mut self,
        width: u32,
        height: u32,
    ) -> Result<Self, WindowConfigError> {
        self.max_inner_size = Some(WindowSize::new(width, height)?);
        validate_size_bounds(self.min_inner_size, self.max_inner_size)?;
        Ok(self)
    }

    /// Returns the maximum inner dimensions, if specified.
    /// ```
    /// assert!(rutter::WindowConfig::default().max_inner_size().is_none());
    /// ```
    pub const fn max_inner_size(&self) -> Option<WindowSize> {
        self.max_inner_size
    }

    /// Sets the requested physical desktop position.
    /// ```
    /// let config = rutter::WindowConfig::default().with_position(-40, 120);
    /// assert_eq!(config.position().unwrap(), rutter::WindowPosition::new(-40, 120));
    /// ```
    pub const fn with_position(mut self, x: i32, y: i32) -> Self {
        self.position = Some(WindowPosition::new(x, y));
        self
    }

    /// Returns the requested desktop position, if specified.
    /// ```
    /// assert!(rutter::WindowConfig::default().position().is_none());
    /// ```
    pub const fn position(&self) -> Option<WindowPosition> {
        self.position
    }

    /// Sets the requested native stacking level.
    /// ```
    /// let config = rutter::WindowConfig::default()
    ///     .with_window_level(rutter::WindowLevel::AlwaysOnTop);
    /// assert_eq!(config.window_level(), rutter::WindowLevel::AlwaysOnTop);
    /// ```
    pub const fn with_window_level(mut self, window_level: WindowLevel) -> Self {
        self.window_level = window_level;
        self
    }

    /// Returns the requested native stacking level.
    /// ```
    /// assert_eq!(rutter::WindowConfig::default().window_level(), rutter::WindowLevel::Normal);
    /// ```
    pub const fn window_level(&self) -> WindowLevel {
        self.window_level
    }

    /// Sets how the runtime handles a close request.
    /// ```
    /// let config = rutter::WindowConfig::default()
    ///     .with_close_behavior(rutter::CloseBehavior::ExitApplication);
    /// assert_eq!(config.close_behavior(), rutter::CloseBehavior::ExitApplication);
    /// ```
    pub const fn with_close_behavior(mut self, close_behavior: CloseBehavior) -> Self {
        self.close_behavior = close_behavior;
        self
    }

    /// Returns the configured close behavior.
    /// ```
    /// assert_eq!(rutter::WindowConfig::default().close_behavior(), rutter::CloseBehavior::CloseSurface);
    /// ```
    pub const fn close_behavior(&self) -> CloseBehavior {
        self.close_behavior
    }

    pub(crate) fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub(crate) fn set_input_region(&mut self, region: winit::window::SurfaceInputRegion) {
        self.input_region = region;
    }

    pub(crate) fn set_layer_keyboard_interactivity(
        &mut self,
        interactivity: winit::window::LayerKeyboardInteractivity,
    ) {
        let layer = self
            .layer_shell
            .take()
            .expect("validated layer configuration");
        self.layer_shell = Some(layer.with_keyboard_interactivity(interactivity));
    }

    pub(crate) fn window_attributes(&self) -> WindowAttributes {
        let attributes = WindowAttributes::default()
            .with_title(self.title.clone())
            .with_visible(self.visible)
            .with_transparent(self.transparent)
            .with_decorations(self.decorations)
            .with_resizable(self.resizable)
            .with_window_level(self.window_level.into());
        self.apply_geometry(attributes)
    }

    pub(crate) fn surface_config(&self) -> crate::app::SurfaceConfig {
        if self.transparent {
            return crate::app::SurfaceConfig::transparent();
        }
        crate::app::SurfaceConfig::default()
    }

    fn apply_geometry(&self, mut attributes: WindowAttributes) -> WindowAttributes {
        if let Some(panel) = self.panel() {
            attributes = attributes.with_panel(panel.clone());
        }
        if let Some(layer) = self.layer_shell.clone() {
            attributes = attributes.with_layer_shell(layer);
        }
        attributes.surface_size = self.inner_size.map(window_size_to_winit);
        attributes.min_surface_size = self.min_inner_size.map(window_size_to_winit);
        attributes.max_surface_size = self.max_inner_size.map(window_size_to_winit);
        attributes.position = self.position.map(window_position_to_winit);
        attributes
    }
}

fn window_size_to_winit(size: WindowSize) -> winit::dpi::Size {
    PhysicalSize::new(size.width(), size.height()).into()
}

fn window_position_to_winit(position: WindowPosition) -> winit::dpi::Position {
    PhysicalPosition::new(position.x(), position.y()).into()
}

fn validate_size_bounds(
    minimum: Option<WindowSize>,
    maximum: Option<WindowSize>,
) -> Result<(), WindowConfigError> {
    let (Some(minimum), Some(maximum)) = (minimum, maximum) else {
        return Ok(());
    };
    if minimum.width <= maximum.width && minimum.height <= maximum.height {
        return Ok(());
    }
    Err(WindowConfigError::InvalidSizeBounds { minimum, maximum })
}

/// Reports invalid native-window configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowConfigError {
    /// One or both dimensions are zero.
    InvalidSize { width: u32, height: u32 },
    /// A minimum dimension exceeds its corresponding maximum.
    InvalidSizeBounds {
        minimum: WindowSize,
        maximum: WindowSize,
    },
}

impl Display for WindowConfigError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize { width, height } => write!(
                formatter,
                "invalid window dimensions {width}x{height}; expected width > 0 and height > 0"
            ),
            Self::InvalidSizeBounds { minimum, maximum } => write!(
                formatter,
                "invalid window size bounds {}x{}..={}x{}; expected each minimum dimension to be less than or equal to its maximum",
                minimum.width(),
                minimum.height(),
                maximum.width(),
                maximum.height()
            ),
        }
    }
}

impl Error for WindowConfigError {}

#[cfg(test)]
mod layer_shell_tests {
    use super::*;
    use crate::{LayerAnchors, LayerExclusiveZone, LayerMargins, LayerOutput, LayerShellConfig};

    #[test]
    fn neutral_panel_clone_defaults_and_conflicting_hints() {
        let panel = crate::PanelConfig::new("panel", crate::PanelEdge::Top, 0, 32).unwrap();
        assert!(WindowConfig::default().panel().is_none());
        let config = WindowConfig::default().with_panel(panel.clone());
        assert_eq!(config.clone().panel(), Some(&panel));
        assert_eq!(config.window_attributes().panel, Some(panel));
        assert!(config.window_attributes().validate_panel().is_ok());
        assert!(
            config
                .clone()
                .with_inner_size(800, 600)
                .unwrap()
                .window_attributes()
                .validate_panel()
                .is_err()
        );
        let layer = LayerShellConfig::new("conflict", LayerAnchors::TOP, 200, 32).unwrap();
        assert!(
            config
                .with_layer_shell(layer)
                .window_attributes()
                .validate_panel()
                .is_err()
        );
    }

    #[test]
    fn layer_shell_role_survives_geometry_hints_and_cloning() {
        let role = LayerShellConfig::new("quasar-panel", LayerAnchors::BOTTOM, 420, 32)
            .unwrap()
            .with_output(LayerOutput::Name("DP-2".into()))
            .unwrap()
            .with_margins(LayerMargins {
                bottom: 8,
                left: -4,
                ..Default::default()
            })
            .with_exclusive_zone(LayerExclusiveZone::Reserve(40))
            .unwrap();
        let window = WindowConfig::default()
            .with_layer_shell(role.clone())
            .with_inner_size(800, 600)
            .unwrap();
        assert_eq!(window.layer_shell(), Some(&role));
        assert_eq!(
            window.window_attributes().window_type(),
            winit::window::WindowType::LayerShell
        );
        assert_eq!(window.clone().window_attributes().layer_shell, Some(role));
        assert_eq!(window.layer_shell().unwrap().logical_size(), (420, 32));
    }

    #[test]
    fn ordinary_settings_keep_default_native_role() {
        assert!(WindowConfig::default().layer_shell().is_none());
        assert!(
            WindowConfig::default()
                .window_attributes()
                .layer_shell
                .is_none()
        );
    }
}
