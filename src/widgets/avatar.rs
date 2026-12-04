// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Passive user portraits. Encoded raster sources are borrowed; no I/O is performed.
use crate::{
    i18n::LayoutDirection,
    spacing,
    widget::{WidgetIdTag, resolve_keyed_subwidget_id},
};
use skia_safe::{Color, Rect};
use std::{collections::HashSet, fmt};
use unicode_segmentation::UnicodeSegmentation;

/// Invalid portrait or group configuration. No private user text is included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarError {
    BlankName,
    InvalidDiameter,
    InvalidInitials,
    BlankStatus,
    BlankNotificationLabel,
    BlankGroupLabel,
    EmptyGroup,
    ZeroMemberKey,
    DuplicateMemberKey(u64),
    ZeroVisibleLimit,
}
impl fmt::Display for AvatarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlankName => f.write_str("avatar requires a nonblank accessible user name"),
            Self::InvalidDiameter => f.write_str("avatar diameter must be finite and within 24..=512 logical pixels"),
            Self::InvalidInitials => f.write_str("avatar initials require one or two nonblank grapheme clusters without control characters"),
            Self::BlankStatus => f.write_str("avatar status requires nonblank accessible text"),
            Self::BlankNotificationLabel => f.write_str("avatar notifications require a nonblank accessible label"),
            Self::BlankGroupLabel => f.write_str("avatar group requires a nonblank accessible label"),
            Self::EmptyGroup => f.write_str("avatar group requires at least one member"),
            Self::ZeroMemberKey => f.write_str("avatar member key must be nonzero"),
            Self::DuplicateMemberKey(key) => write!(f, "duplicate avatar member key {key}"),
            Self::ZeroVisibleLimit => f.write_str("avatar group visible limit must be positive"),
        }
    }
}
impl std::error::Error for AvatarError {}

/// Logical portrait diameters; these are control dimensions, not spacing tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarSize {
    Small,
    Medium,
    #[default]
    Large,
    ExtraLarge,
    Hero,
}
impl AvatarSize {
    pub const fn diameter(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Medium => 32.0,
            Self::Large => 48.0,
            Self::ExtraLarge => 64.0,
            Self::Hero => 96.0,
        }
    }
}

/// A validated visual user model, usable in a passive group or as a menu trigger.
///
/// Raster images use center-cover cropping. SVG profiles are unsupported and
/// advance to the next fallback. Initials are explicit (never inferred from a
/// person's name); without initials the final fallback is a neutral silhouette.
#[derive(Debug, Clone)]
pub struct Avatar<'a> {
    name: &'a str,
    pub(crate) primary: Option<&'a [u8]>,
    pub(crate) alternate: Option<&'a [u8]>,
    pub(crate) initials: Option<&'a str>,
    diameter: f32,
    pub(crate) status: Option<(Color, &'a str)>,
    pub(crate) notifications: Option<(u64, &'a str)>,
}
impl<'a> Avatar<'a> {
    pub fn new(name: &'a str) -> Result<Self, AvatarError> {
        if blank_label(name) {
            return Err(AvatarError::BlankName);
        }
        Ok(Self {
            name,
            primary: None,
            alternate: None,
            initials: None,
            diameter: AvatarSize::Large.diameter(),
            status: None,
            notifications: None,
        })
    }
    pub fn name(&self) -> &'a str {
        self.name
    }
    pub fn diameter(&self) -> f32 {
        self.diameter
    }
    /// Sets the preferred circle diameter from a named size. Resize by setting
    /// this property rather than by setting `Style::size`, which only changes
    /// the available layout box. The portrait shrinks if that box is smaller.
    pub fn with_size(mut self, size: AvatarSize) -> Self {
        self.diameter = size.diameter();
        self
    }
    pub fn with_diameter(mut self, diameter: f32) -> Result<Self, AvatarError> {
        validate_diameter(diameter)?;
        self.diameter = diameter;
        Ok(self)
    }
    pub fn with_image(mut self, encoded: &'a [u8]) -> Self {
        self.primary = Some(encoded);
        self
    }
    pub fn with_alternate_image(mut self, encoded: &'a [u8]) -> Self {
        self.alternate = Some(encoded);
        self
    }
    pub fn with_initials(mut self, initials: &'a str) -> Result<Self, AvatarError> {
        let initials = initials.trim();
        if initials.is_empty()
            || initials.graphemes(true).count() > 2
            || initials.chars().any(char::is_control)
        {
            return Err(AvatarError::InvalidInitials);
        }
        self.initials = Some(initials);
        Ok(self)
    }
    /// Status is a dot at logical bottom-end with full accessible text.
    pub fn with_status(mut self, color: Color, label: &'a str) -> Result<Self, AvatarError> {
        if blank_label(label) {
            return Err(AvatarError::BlankStatus);
        }
        self.status = Some((color, label));
        Ok(self)
    }
    /// Zero hides the badge. Values above 99 paint `99+`, retaining the full count.
    /// The application supplies the localized notification noun/description.
    pub fn with_notifications(mut self, count: u64, label: &'a str) -> Result<Self, AvatarError> {
        if blank_label(label) {
            return Err(AvatarError::BlankNotificationLabel);
        }
        self.notifications = (count > 0).then_some((count, label));
        Ok(self)
    }
    pub fn accessible_label(&self) -> String {
        let mut label = self.name.to_owned();
        if let Some((_, status)) = self.status {
            label.push_str(&format!(", {status}"));
        }
        if let Some((count, noun)) = self.notifications {
            label.push_str(&format!(", {count} {noun}"));
        }
        label
    }
}
fn validate_diameter(diameter: f32) -> Result<(), AvatarError> {
    if !diameter.is_finite() || !(24.0..=512.0).contains(&diameter) {
        return Err(AvatarError::InvalidDiameter);
    }
    Ok(())
}
fn blank_label(label: &str) -> bool {
    crate::text_controls::normalize_text_controls(
        label,
        crate::text_controls::TextControlPolicy::FlattenLineBreaks,
    )
    .trim()
    .is_empty()
}

/// Stable application-owned identity, unrelated to the display name or position.
#[derive(Debug, Clone)]
pub struct AvatarMember<'a> {
    key: u64,
    avatar: Avatar<'a>,
}
impl<'a> AvatarMember<'a> {
    pub fn new(key: u64, avatar: Avatar<'a>) -> Result<Self, AvatarError> {
        if key == 0 {
            return Err(AvatarError::ZeroMemberKey);
        }
        Ok(Self { key, avatar })
    }
    pub fn key(&self) -> u64 {
        self.key
    }
    pub fn avatar(&self) -> &Avatar<'a> {
        &self.avatar
    }
}

/// Nonempty, passive group with equal-sized, spaced peers in logical order.
/// Members wrap at the allocated width. Only the explicit limit omits members;
/// the optional counter counts exactly those supplied but omitted members.
#[derive(Debug, Clone)]
pub struct AvatarGroup<'a> {
    label: &'a str,
    members: Vec<AvatarMember<'a>>,
    limit: usize,
    counter: bool,
    diameter: f32,
}
impl<'a> AvatarGroup<'a> {
    pub fn new(label: &'a str, members: Vec<AvatarMember<'a>>) -> Result<Self, AvatarError> {
        if blank_label(label) {
            return Err(AvatarError::BlankGroupLabel);
        }
        if members.is_empty() {
            return Err(AvatarError::EmptyGroup);
        }
        let mut keys = HashSet::new();
        for member in &members {
            if !keys.insert(member.key) {
                return Err(AvatarError::DuplicateMemberKey(member.key));
            }
        }
        let limit = members.len();
        Ok(Self {
            label,
            members,
            limit,
            counter: true,
            diameter: AvatarSize::Large.diameter(),
        })
    }
    pub fn label(&self) -> &'a str {
        self.label
    }
    pub fn members(&self) -> &[AvatarMember<'a>] {
        &self.members
    }
    pub fn visible_count(&self) -> usize {
        self.limit.min(self.members.len())
    }
    pub fn omitted_count(&self) -> usize {
        self.members.len() - self.visible_count()
    }
    pub fn shows_counter(&self) -> bool {
        self.counter && self.omitted_count() > 0
    }
    pub fn with_visible_limit(mut self, limit: usize) -> Result<Self, AvatarError> {
        if limit == 0 {
            return Err(AvatarError::ZeroVisibleLimit);
        }
        self.limit = limit;
        Ok(self)
    }
    pub fn with_counter(mut self, show: bool) -> Self {
        self.counter = show;
        self
    }
    /// Groups intentionally normalize member diameters to this shared size.
    pub fn with_size(mut self, size: AvatarSize) -> Self {
        self.diameter = size.diameter();
        self
    }
    pub fn with_diameter(mut self, diameter: f32) -> Result<Self, AvatarError> {
        validate_diameter(diameter)?;
        self.diameter = diameter;
        Ok(self)
    }
    pub fn context(&self) -> AvatarContext {
        AvatarContext {
            diameter: self.diameter,
            slots: self.visible_count() + usize::from(self.shows_counter()),
        }
    }
}

/// Owned intrinsic geometry retained by Taffy; contains no user images or names.
#[derive(Debug, Clone, PartialEq)]
pub struct AvatarContext {
    pub(crate) diameter: f32,
    pub(crate) slots: usize,
}
impl AvatarContext {
    pub(crate) fn preferred_width(&self) -> f32 {
        self.slots as f32 * (self.diameter + spacing::SM) - spacing::SM
    }
    pub(crate) fn columns(&self, width: f32) -> usize {
        (((width + spacing::SM) / (self.diameter + spacing::SM)).floor() as usize)
            .max(1)
            .min(self.slots)
    }
    pub(crate) fn height(&self, width: f32) -> f32 {
        self.slots.div_ceil(self.columns(width)) as f32 * (self.diameter + spacing::SM)
            - spacing::SM
    }
    pub(crate) fn rect(&self, index: usize, bounds: Rect, direction: LayoutDirection) -> Rect {
        let columns = self.columns(bounds.width());
        let d = self.diameter.min(bounds.width().max(0.0));
        let advance = (index % columns) as f32 * (self.diameter + spacing::SM);
        let x = if direction == LayoutDirection::Rtl {
            bounds.right - d - advance
        } else {
            bounds.left + advance
        };
        Rect::from_xywh(
            x,
            bounds.top + (index / columns) as f32 * (self.diameter + spacing::SM),
            d,
            d,
        )
    }
}
pub(crate) fn member_id(owner: u64, key: u64) -> u64 {
    resolve_keyed_subwidget_id(owner, WidgetIdTag::AvatarMember, &[key])
}
pub(crate) fn counter_id(owner: u64) -> u64 {
    resolve_keyed_subwidget_id(owner, WidgetIdTag::AvatarCounter, &[])
}

/// Largest requested circle centered inside the allocated content rectangle.
pub(crate) fn face_rect(bounds: Rect, diameter: f32) -> Rect {
    let d = diameter.min(bounds.width()).min(bounds.height()).max(0.0);
    Rect::from_xywh(
        bounds.center_x() - d / 2.0,
        bounds.center_y() - d / 2.0,
        d,
        d,
    )
}
