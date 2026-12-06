// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

/// A passive keyboard key or chord, with labels in logical reading order.
///
/// The labels describe keys; they do not register a keyboard shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kbd<'a> {
    /// One keycap with the given label.
    Key(&'a str),
    /// One keycap per label. An empty slice displays no keycaps.
    Group(&'a [&'a str]),
}

impl<'a> Kbd<'a> {
    /// Returns the original labels in logical reading order.
    pub fn labels(&self) -> &[&'a str] {
        match self {
            Self::Key(label) => std::slice::from_ref(label),
            Self::Group(labels) => labels,
        }
    }

    /// Returns the full label for assistive technology, joining a chord with ` + `.
    pub fn accessible_label(&self) -> String {
        self.labels().join(" + ")
    }
}
