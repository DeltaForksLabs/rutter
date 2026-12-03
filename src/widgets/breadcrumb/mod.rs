// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

pub(crate) mod geometry;
mod model;
mod widgets;

pub use geometry::BreadcrumbContext;
pub use model::{
    BreadcrumbError, BreadcrumbItem, BreadcrumbModel, BreadcrumbOptions, BreadcrumbSeparator,
};

use crate::widget::{WidgetIdTag, resolve_keyed_subwidget_id};

pub(crate) fn item_id(owner: u64, key: u64) -> u64 {
    resolve_keyed_subwidget_id(owner, WidgetIdTag::BreadcrumbItem, &[key])
}

pub(crate) fn overflow_id(owner: u64) -> u64 {
    resolve_keyed_subwidget_id(owner, WidgetIdTag::BreadcrumbOverflow, &[])
}

pub(crate) fn menu_item_id(trigger: u64, path: &[usize]) -> u64 {
    crate::widget::resolve_dropdown_item_id(trigger, path)
}

pub(crate) fn menu_popup_id(trigger: u64, path: &[usize]) -> u64 {
    crate::widget::resolve_dropdown_popup_id(trigger, path)
}
