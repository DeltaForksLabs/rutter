// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Horizontal, controlled application menus using the shared in-surface menu portal.
pub(crate) mod geometry;
mod model;
pub use geometry::MenubarContext;
pub use model::{
    MenubarError, MenubarMenu, MenubarModel, MenubarOptions, MenubarRadioGroup, MenubarRadioItem,
};

/// Resolves a stable top-level trigger ID in the bar's scoped identity space.
pub fn menu_id(owner: u64, key: u64) -> u64 {
    crate::widget::resolve_keyed_subwidget_id(
        owner,
        crate::widget::WidgetIdTag::MenubarMenu,
        &[key],
    )
}

pub(crate) fn radio_group_id(trigger: u64, level: &[usize], key: u64) -> u64 {
    let mut components = vec![key];
    components.extend(level.iter().map(|index| *index as u64));
    crate::widget::resolve_keyed_subwidget_id(
        trigger,
        crate::widget::WidgetIdTag::MenubarRadioGroup,
        &components,
    )
}

pub(crate) fn scroll_id(owner: u64, forward: bool) -> u64 {
    crate::widget::resolve_keyed_subwidget_id(
        owner,
        crate::widget::WidgetIdTag::MenubarScroll,
        &[u64::from(forward)],
    )
}

/// Retained roving selection; application checkbox/radio values stay in the model.
#[derive(Debug)]
pub struct MenubarState {
    pub(crate) active: Option<u64>,
    pub(crate) offset: f32,
    pub(crate) reveal: bool,
    pub(crate) geometry: Vec<(u64, f32, bool)>,
    pub(crate) viewport_width: f32,
}

impl Default for MenubarState {
    fn default() -> Self {
        Self {
            active: None,
            offset: 0.0,
            reveal: true,
            geometry: Vec::new(),
            viewport_width: 0.0,
        }
    }
}

impl<'a, Msg> crate::Widget<'a, Msg> {
    /// Creates a horizontal menubar. Tab enters once; arrows rove and reveal
    /// overflowed triggers. Inline scroll buttons provide pointer/accessibility
    /// access to overflow without extra Tab stops. Popups remain in the containing
    /// window's surface.
    ///
    /// ```
    /// use rutter::{DropdownMenuEntry as Entry, MenubarMenu, MenubarModel,
    ///     MenubarOptions, Widget};
    /// let model = MenubarModel::new(vec![MenubarMenu::new(1, "File", vec![
    ///     Entry::item("Save", 1_u8),
    ///     Entry::checkbox("Show grid", true, 2),
    ///     Entry::submenu("Export", vec![Entry::item("PNG", 3)]),
    /// ])]).unwrap();
    /// let _ = Widget::menubar(model, MenubarOptions::default(), Default::default());
    /// ```
    pub fn menubar(
        model: MenubarModel<'a, Msg>,
        options: MenubarOptions<'a>,
        style: taffy::Style,
    ) -> Self {
        Self::Menubar {
            id: crate::AUTO_ID,
            model,
            options,
            style,
        }
    }
}
