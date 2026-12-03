// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::{BreadcrumbModel, BreadcrumbOptions};
use crate::{AUTO_ID, Widget};
use taffy::prelude::Style;

impl<'a, Msg> Widget<'a, Msg> {
    /// Creates a responsive breadcrumb with keyed links and dropdown groups.
    ///
    /// Intermediate ancestors collapse into a menu using the actual content-box
    /// width. The root and current page remain visible; nearby ancestors are
    /// retained first. At extremely narrow widths the remaining targets stack.
    /// Labels ellipsize visually and retain their complete accessible names.
    /// Tab/Shift+Tab visits visible links and triggers in logical path order;
    /// Enter activates links; dropdown triggers also accept Space and use standard menu navigation.
    ///
    /// ```
    /// use rutter::{BreadcrumbItem, BreadcrumbModel, BreadcrumbOptions, Widget};
    /// use taffy::prelude::Style;
    /// let path = BreadcrumbModel::new(vec![
    ///     BreadcrumbItem::link(1, "Home", 1_u8),
    ///     BreadcrumbItem::current(2, "Settings"),
    /// ]).unwrap();
    /// let _ = Widget::breadcrumb(path, BreadcrumbOptions::default(), Style::default());
    /// ```
    pub fn breadcrumb(
        model: BreadcrumbModel<'a, Msg>,
        options: BreadcrumbOptions<'a>,
        style: Style,
    ) -> Self {
        Self::Breadcrumb {
            id: AUTO_ID,
            model,
            options,
            style,
        }
    }
}
