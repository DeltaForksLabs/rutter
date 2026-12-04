// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Compact native labels. Adornments are decorative, in logical start/end order.

use crate::{i18n::LayoutDirection, render::RichTextRenderer, spacing};
use skia_safe::Color;
use taffy::prelude::*;

pub(crate) const FONT_SIZE: f32 = 12.0;
pub(crate) const ART_SIZE: f32 = 12.0;
pub(crate) const INTERACTIVE_MIN: f32 = 32.0;

/// Theme-relative appearance, resolved against the current theme when painted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    Primary,
    #[default]
    Secondary,
    Success,
    Danger,
    Outline,
}

/// Decorative artwork. SVG colors and artwork direction are preserved.
/// Invalid/oversized SVGs paint nothing; the reserved slot remains stable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BadgeAdornment<'a> {
    #[default]
    None,
    Svg(&'a [u8]),
    /// Uses the badge foreground and shares one animation phase across slots.
    Spinner,
}

/// Invalid badge input. Geometry values must be finite and in 0..=1024.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeError {
    EmptyLabel,
    InvalidBorderWidth,
    InvalidRadius,
}

impl std::fmt::Display for BadgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::EmptyLabel => "badge requires a nonblank visible and accessible label",
            Self::InvalidBorderWidth => "badge border width must be finite and in 0..=1024",
            Self::InvalidRadius => "badge radius must be finite and in 0..=1024",
        })
    }
}
impl std::error::Error for BadgeError {}

#[derive(Debug, Clone)]
pub(crate) enum BadgeActivation<Msg> {
    Passive,
    Action(Msg),
    Link(Msg),
}

/// A validated, single-line badge with no nested interactive children.
///
/// A nonblank visible label is required; icon-only badges are not supported.
/// Spinners mark this node busy, without live announcements or disabling actions.
#[derive(Debug, Clone)]
pub struct Badge<'a, Msg> {
    label: &'a str,
    accessible_label: Option<&'a str>,
    pub(crate) variant: BadgeVariant,
    pub(crate) start: BadgeAdornment<'a>,
    pub(crate) end: BadgeAdornment<'a>,
    pub(crate) colors: Option<(Color, Color)>,
    pub(crate) border: Option<(Color, f32)>,
    pub(crate) radius: Option<f32>,
    pub(crate) activation: BadgeActivation<Msg>,
}

impl<'a, Msg> Badge<'a, Msg> {
    /// Creates a passive Secondary badge, rejecting labels empty after text normalization.
    pub fn new(label: &'a str) -> Result<Self, BadgeError> {
        validate_label(label)?;
        Ok(Self {
            label,
            accessible_label: None,
            variant: BadgeVariant::default(),
            start: BadgeAdornment::None,
            end: BadgeAdornment::None,
            colors: None,
            border: None,
            radius: None,
            activation: BadgeActivation::Passive,
        })
    }

    /// Original visible text, retained in full when painting ellipsizes it.
    pub fn label(&self) -> &'a str {
        self.label
    }
    /// Full, untruncated accessible text, independent of the allocated width.
    pub fn accessible_label(&self) -> &'a str {
        self.accessible_label.unwrap_or(self.label)
    }
    /// Overrides the full accessible name with another nonblank label.
    pub fn with_accessible_label(mut self, label: &'a str) -> Result<Self, BadgeError> {
        validate_label(label)?;
        self.accessible_label = Some(label);
        Ok(self)
    }
    /// Selects theme-relative colors; an explicit color pair takes precedence.
    pub fn with_variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }
    /// Sets the logical leading decorative slot (right in RTL).
    pub fn with_start(mut self, adornment: BadgeAdornment<'a>) -> Self {
        self.start = adornment;
        self
    }
    /// Sets the logical trailing decorative slot (left in RTL).
    pub fn with_end(mut self, adornment: BadgeAdornment<'a>) -> Self {
        self.end = adornment;
        self
    }
    /// Replaces both surface colors together, avoiding accidental theme contrast mismatches.
    pub fn with_colors(mut self, background: Color, foreground: Color) -> Self {
        self.colors = Some((background, foreground));
        self
    }
    /// Sets an inset border. Width must be finite and in 0..=1024 logical pixels.
    pub fn with_border(mut self, color: Color, width: f32) -> Result<Self, BadgeError> {
        if !valid_geometry(width) {
            return Err(BadgeError::InvalidBorderWidth);
        }
        self.border = Some((color, width));
        Ok(self)
    }
    /// Sets corner radius, finite and in 0..=1024, clamped to the painted bounds.
    pub fn with_radius(mut self, radius: f32) -> Result<Self, BadgeError> {
        if !valid_geometry(radius) {
            return Err(BadgeError::InvalidRadius);
        }
        self.radius = Some(radius);
        Ok(self)
    }
    /// Button semantics: pointer/accessibility click and Enter or Space.
    pub fn on_press(mut self, message: Msg) -> Self {
        self.activation = BadgeActivation::Action(message);
        self
    }
    /// Link semantics: pointer/accessibility click and Enter. The application
    /// handles navigation; the framework does not open URLs implicitly.
    pub fn on_follow(mut self, message: Msg) -> Self {
        self.activation = BadgeActivation::Link(message);
        self
    }
    /// Whether this model carries an action or link message, before `Widget::enabled`.
    pub fn is_interactive(&self) -> bool {
        self.message().is_some()
    }
    /// Whether either decorative slot requests animation and accessible busy state.
    pub fn has_spinner(&self) -> bool {
        matches!(self.start, BadgeAdornment::Spinner) || matches!(self.end, BadgeAdornment::Spinner)
    }
    pub(crate) fn is_link(&self) -> bool {
        matches!(self.activation, BadgeActivation::Link(_))
    }
    pub(crate) fn message(&self) -> Option<&Msg> {
        match &self.activation {
            BadgeActivation::Passive => None,
            BadgeActivation::Action(msg) | BadgeActivation::Link(msg) => Some(msg),
        }
    }
}

fn validate_label(label: &str) -> Result<(), BadgeError> {
    let normalized = crate::text_controls::normalize_text_controls(
        label,
        crate::text_controls::TextControlPolicy::FlattenLineBreaks,
    );
    if normalized.trim().is_empty() {
        Err(BadgeError::EmptyLabel)
    } else {
        Ok(())
    }
}
fn valid_geometry(value: f32) -> bool {
    value.is_finite() && (0.0..=1024.0).contains(&value)
}

pub(crate) fn layout_style(style: &Style, interactive: bool) -> Style {
    let mut style = style.clone();
    // Taffy owns padding. An explicitly supplied inset replaces, never stacks
    // with, the default compact inset (an all-zero inset selects the default).
    if style.padding == Rect::zero() {
        style.padding = Rect {
            left: LengthPercentage::length(spacing::SM),
            right: LengthPercentage::length(spacing::SM),
            top: LengthPercentage::length(spacing::XS),
            bottom: LengthPercentage::length(spacing::XS),
        };
    }
    if style.min_size.width == Dimension::auto() {
        style.min_size.width = Dimension::length(if interactive { INTERACTIVE_MIN } else { 0.0 });
    }
    if interactive && style.min_size.height == Dimension::auto() {
        style.min_size.height = Dimension::length(INTERACTIVE_MIN);
    }
    style
}

/// Owned intrinsic measurement input for the public layout context.
#[derive(Debug, Clone, PartialEq)]
pub struct BadgeContext {
    label: String,
    slots: usize,
}

impl BadgeContext {
    pub(crate) fn new<Msg>(badge: &Badge<'_, Msg>) -> Self {
        Self {
            label: badge.label.to_owned(),
            slots: usize::from(badge.start != BadgeAdornment::None)
                + usize::from(badge.end != BadgeAdornment::None),
        }
    }
    pub(crate) fn measure(
        &self,
        renderer: &RichTextRenderer,
        direction: LayoutDirection,
    ) -> Size<f32> {
        let text = renderer.measure_single_line(&self.label, FONT_SIZE, direction);
        Size {
            width: text.width + self.slots as f32 * (ART_SIZE + spacing::XS),
            height: text.height.max(if self.slots > 0 { ART_SIZE } else { 0.0 }),
        }
    }
}
