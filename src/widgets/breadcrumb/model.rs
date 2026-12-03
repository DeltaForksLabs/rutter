// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use crate::DropdownMenuEntry;

/// A stable, application-keyed level in a breadcrumb path.
#[derive(Debug, Clone)]
pub struct BreadcrumbItem<'a, Msg> {
    pub(crate) key: u64,
    pub(crate) label: &'a str,
    pub(crate) kind: BreadcrumbKind<'a, Msg>,
}

#[derive(Debug, Clone)]
pub(crate) enum BreadcrumbKind<'a, Msg> {
    Link(Option<Msg>),
    Group(Vec<DropdownMenuEntry<'a, Msg>>),
    Current,
}

impl<'a, Msg> BreadcrumbItem<'a, Msg> {
    /// Creates an ancestor which dispatches a message when activated.
    pub fn link(key: u64, label: &'a str, message: Msg) -> Self {
        Self {
            key,
            label,
            kind: BreadcrumbKind::Link(Some(message)),
        }
    }

    /// Keeps an unavailable ancestor visible without accepting activation.
    pub fn disabled(key: u64, label: &'a str) -> Self {
        Self {
            key,
            label,
            kind: BreadcrumbKind::Link(None),
        }
    }

    /// Creates a dropdown level. Entries support nested menus, disabled commands,
    /// checkboxes and radio items, just like [`crate::Widget::dropdown_menu`].
    pub fn group(key: u64, label: &'a str, entries: Vec<DropdownMenuEntry<'a, Msg>>) -> Self {
        Self {
            key,
            label,
            kind: BreadcrumbKind::Group(entries),
        }
    }

    /// Creates the terminal, non-interactive current page.
    pub fn current(key: u64, label: &'a str) -> Self {
        Self {
            key,
            label,
            kind: BreadcrumbKind::Current,
        }
    }

    pub fn key(&self) -> u64 {
        self.key
    }
    pub fn label(&self) -> &'a str {
        self.label
    }
    pub(crate) fn interactive(&self) -> bool {
        matches!(
            self.kind,
            BreadcrumbKind::Link(Some(_)) | BreadcrumbKind::Group(_)
        )
    }
    pub(crate) fn entries(&self) -> Option<&[DropdownMenuEntry<'a, Msg>]> {
        match &self.kind {
            BreadcrumbKind::Group(entries) => Some(entries),
            _ => None,
        }
    }
    pub(crate) fn message(&self) -> Option<&Msg> {
        match &self.kind {
            BreadcrumbKind::Link(message) => message.as_ref(),
            _ => None,
        }
    }
    pub(crate) fn is_current(&self) -> bool {
        matches!(self.kind, BreadcrumbKind::Current)
    }
}

/// Invalid path structure or typography. Keys must be nonzero and unique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreadcrumbError {
    EmptyPath,
    InvalidKey(u64),
    DuplicateKey(u64),
    EmptyLabel(u64),
    InvalidCurrentPage,
    InvalidFontSize,
}

impl std::fmt::Display for BreadcrumbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyPath => f.write_str("breadcrumb requires at least a current page"),
            Self::InvalidKey(key) => write!(f, "breadcrumb key {key} must be nonzero"),
            Self::DuplicateKey(key) => write!(f, "duplicate breadcrumb key {key}"),
            Self::EmptyLabel(key) => write!(f, "breadcrumb key {key} requires a nonempty label"),
            Self::InvalidCurrentPage => {
                f.write_str("breadcrumb requires exactly one terminal current page")
            }
            Self::InvalidFontSize => {
                f.write_str("breadcrumb font size must be finite and greater than zero")
            }
        }
    }
}
impl std::error::Error for BreadcrumbError {}

/// Validated path in logical root-to-current order, independent of text direction.
#[derive(Debug, Clone)]
pub struct BreadcrumbModel<'a, Msg> {
    items: Vec<BreadcrumbItem<'a, Msg>>,
    // A canonical projection permits borrowing any contiguous collapsed range.
    // Messages are copied at construction, never evaluated during measurement.
    ancestors: Vec<DropdownMenuEntry<'a, Msg>>,
}

impl<'a, Msg: Clone> BreadcrumbModel<'a, Msg> {
    pub fn new(items: Vec<BreadcrumbItem<'a, Msg>>) -> Result<Self, BreadcrumbError> {
        if items.is_empty() {
            return Err(BreadcrumbError::EmptyPath);
        }
        let mut keys = std::collections::HashSet::new();
        for (index, item) in items.iter().enumerate() {
            if item.key == 0 {
                return Err(BreadcrumbError::InvalidKey(item.key));
            }
            if !keys.insert(item.key) {
                return Err(BreadcrumbError::DuplicateKey(item.key));
            }
            if item.label.trim().is_empty() {
                return Err(BreadcrumbError::EmptyLabel(item.key));
            }
            if item.is_current() != (index == items.len() - 1) {
                return Err(BreadcrumbError::InvalidCurrentPage);
            }
        }
        let ancestors = items[..items.len() - 1]
            .iter()
            .map(|item| {
                match &item.kind {
                    BreadcrumbKind::Link(Some(message)) => {
                        DropdownMenuEntry::item(item.label, message.clone())
                    }
                    BreadcrumbKind::Link(None) => DropdownMenuEntry::disabled_item(item.label),
                    BreadcrumbKind::Group(entries) => {
                        DropdownMenuEntry::submenu(item.label, entries.clone())
                    }
                    BreadcrumbKind::Current => unreachable!("validated terminal page"),
                }
                .with_key(item.key)
            })
            .collect();
        Ok(Self { items, ancestors })
    }
}

impl<'a, Msg> BreadcrumbModel<'a, Msg> {
    pub fn items(&self) -> &[BreadcrumbItem<'a, Msg>] {
        &self.items
    }
    pub(crate) fn ancestors(&self) -> &[DropdownMenuEntry<'a, Msg>] {
        &self.ancestors
    }
}

/// Decorative separator; never appears in the accessibility tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreadcrumbSeparator<'a> {
    /// A chevron which mirrors automatically in RTL.
    #[default]
    Chevron,
    /// Custom single-line text, with an optional separate RTL presentation.
    Text {
        text: &'a str,
        rtl_text: Option<&'a str>,
    },
}

/// Presentation labels and typography. Direction follows the application locale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreadcrumbOptions<'a> {
    pub separator: BreadcrumbSeparator<'a>,
    pub label: &'a str,
    pub overflow_label: &'a str,
    font_size: f32,
}

impl Default for BreadcrumbOptions<'_> {
    fn default() -> Self {
        Self {
            separator: BreadcrumbSeparator::Chevron,
            label: "Breadcrumb",
            overflow_label: "More ancestors",
            font_size: 14.0,
        }
    }
}

impl BreadcrumbOptions<'_> {
    pub fn with_font_size(mut self, size: f32) -> Result<Self, BreadcrumbError> {
        if !size.is_finite() || size <= 0.0 {
            return Err(BreadcrumbError::InvalidFontSize);
        }
        self.font_size = size;
        Ok(self)
    }
    pub fn font_size(&self) -> f32 {
        self.font_size
    }
}

impl<'a> BreadcrumbOptions<'a> {
    /// Replaces the decorative separator, optionally with RTL-specific text.
    pub fn with_separator(mut self, separator: BreadcrumbSeparator<'a>) -> Self {
        self.separator = separator;
        self
    }

    /// Localizes the navigation landmark and overflow trigger names.
    pub fn with_labels(mut self, label: &'a str, overflow_label: &'a str) -> Self {
        self.label = label;
        self.overflow_label = overflow_label;
        self
    }
}
