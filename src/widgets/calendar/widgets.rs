// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use skia_safe::Color;
use taffy::prelude::{Rect, Style};

use super::styles::{
    CALENDAR_DAY_HEIGHT, CALENDAR_WEEKDAY_HEIGHT, calendar_cell_style, calendar_content_style,
    calendar_day_content_style, calendar_header_style, calendar_heading_content_style,
    calendar_heading_style, calendar_label_text_style, calendar_row_style,
    calendar_weekday_cell_style, date_picker_value_style, fill_parent_style,
    navigation_button_style, navigation_icon_style,
};
use super::{
    CalendarConfig, CalendarDate, CalendarGridCell, CalendarMonth, calendar_grid, day_number_label,
    weekday_label,
};
use crate::widget::{ButtonVariant, Widget};
use crate::widgets::rich_text::{RichText, RichTextSpan};

impl<'a, Msg> Widget<'a, Msg> {
    /// Creates a standalone single-date calendar with English labels.
    ///
    /// The visible month and selected date remain controlled by application state.
    /// The system's local date receives the only persistent day outline.
    ///
    /// ```rust
    /// use rutter::{CalendarDate, CalendarMonth, Widget};
    /// use taffy::prelude::Style;
    ///
    /// #[derive(Clone)]
    /// enum Msg { Select(CalendarDate), Navigate(CalendarMonth) }
    /// let calendar = Widget::calendar(
    ///     CalendarMonth::new(2026, 7).unwrap(),
    ///     None,
    ///     Msg::Select,
    ///     Msg::Navigate,
    ///     Style::default(),
    /// );
    /// assert!(matches!(calendar, Widget::Container { .. }));
    /// ```
    pub fn calendar(
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_select: fn(CalendarDate) -> Msg,
        on_month_change: fn(CalendarMonth) -> Msg,
        style: Style,
    ) -> Self {
        Self::calendar_with_config(
            visible_month,
            selected,
            on_select,
            on_month_change,
            CalendarConfig::default(),
            style,
        )
    }

    /// Creates a standalone calendar with explicit localization and week start.
    ///
    /// ```rust
    /// use rutter::{CalendarConfig, CalendarDate, CalendarLabels, CalendarMonth, WeekStart, Widget};
    /// use taffy::prelude::Style;
    ///
    /// #[derive(Clone)]
    /// enum Msg { Select(CalendarDate), Navigate(CalendarMonth) }
    /// let config = CalendarConfig::new(CalendarLabels::PORTUGUESE, WeekStart::Monday);
    /// let calendar = Widget::calendar_with_config(
    ///     CalendarMonth::new(2026, 7).unwrap(), None,
    ///     Msg::Select, Msg::Navigate, config, Style::default(),
    /// );
    /// assert!(matches!(calendar, Widget::Container { .. }));
    /// ```
    pub fn calendar_with_config(
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_select: fn(CalendarDate) -> Msg,
        on_month_change: fn(CalendarMonth) -> Msg,
        config: CalendarConfig<'a>,
        style: Style,
    ) -> Self {
        Self::calendar_composed(
            visible_month,
            selected,
            &on_select,
            &on_month_change,
            config,
            style,
        )
    }

    /// Creates a calendar with owned `Send + Sync + 'static` captures.
    ///
    /// Callbacks run eagerly while composing every navigation/day button, not on
    /// activation. Messages retain that snapshot; rebuild to refresh context and
    /// validate identity/generation in application update.
    ///
    /// ```
    /// use rutter::{CalendarMonth, Widget};
    /// let owner = String::from("booking");
    /// let calendar = Widget::calendar_with(
    ///     CalendarMonth::new(2026, 7).unwrap(), None,
    ///     move |date| (owner.clone(), date.to_string()),
    ///     |month| (String::from("navigate"), format!("{month:?}")),
    ///     taffy::Style::default(),
    /// );
    /// ```
    pub fn calendar_with(
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_select: impl Fn(CalendarDate) -> Msg + Send + Sync + 'static,
        on_month_change: impl Fn(CalendarMonth) -> Msg + Send + Sync + 'static,
        style: Style,
    ) -> Self {
        Self::calendar_with_config_with(
            visible_month,
            selected,
            on_select,
            on_month_change,
            CalendarConfig::default(),
            style,
        )
    }

    /// Localized captured calendar; callbacks have [`Self::calendar_with`] snapshot semantics.
    pub fn calendar_with_config_with(
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_select: impl Fn(CalendarDate) -> Msg + Send + Sync + 'static,
        on_month_change: impl Fn(CalendarMonth) -> Msg + Send + Sync + 'static,
        config: CalendarConfig<'a>,
        style: Style,
    ) -> Self {
        Self::calendar_composed(
            visible_month,
            selected,
            &on_select,
            &on_month_change,
            config,
            style,
        )
    }

    fn calendar_composed(
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_select: &dyn Fn(CalendarDate) -> Msg,
        on_month_change: &dyn Fn(CalendarMonth) -> Msg,
        config: CalendarConfig<'a>,
        style: Style,
    ) -> Self {
        let children = calendar_sections(
            visible_month,
            selected,
            CalendarDate::today().ok(),
            on_select,
            on_month_change,
            config,
        );
        Self::Container {
            child: Box::new(Self::Column {
                children,
                style: calendar_content_style(),
            }),
            style,
            color: None,
            radius: 8.0,
        }
    }

    /// Creates a controlled date picker backed by the same calendar widget.
    ///
    /// The caller toggles `open`, updates `visible_month`, and closes the picker
    /// after receiving a selected date. `accessibility_label` should include the
    /// current value when assistive technology must announce it.
    ///
    /// ```rust
    /// use rutter::{CalendarDate, CalendarMonth, Widget};
    /// use taffy::prelude::Style;
    /// #[derive(Clone)]
    /// enum Msg { Toggle, Close, Select(CalendarDate), Navigate(CalendarMonth) }
    /// let picker = Widget::date_picker(
    ///     false, CalendarMonth::new(2026, 7).unwrap(), None,
    ///     Msg::Toggle, Msg::Close, Msg::Select, Msg::Navigate,
    ///     "Date", "YYYY-MM-DD", Style::default(), Style::default(),
    /// );
    /// assert!(matches!(picker, Widget::Popover { .. }));
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub fn date_picker(
        open: bool,
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_toggle: Msg,
        on_dismiss: Msg,
        on_select: fn(CalendarDate) -> Msg,
        on_month_change: fn(CalendarMonth) -> Msg,
        accessibility_label: &'a str,
        placeholder: &'a str,
        style: Style,
        popup_style: Style,
    ) -> Self {
        Self::date_picker_with_config(
            open,
            visible_month,
            selected,
            on_toggle,
            on_dismiss,
            on_select,
            on_month_change,
            accessibility_label,
            placeholder,
            CalendarConfig::default(),
            style,
            popup_style,
        )
    }

    /// Creates a localized controlled date picker in an anchored popover.
    ///
    /// ```rust
    /// use rutter::{CalendarConfig, CalendarDate, CalendarLabels, CalendarMonth, WeekStart, Widget};
    /// use taffy::prelude::Style;
    ///
    /// #[derive(Clone)]
    /// enum Msg { Toggle, Close, Select(CalendarDate), Navigate(CalendarMonth) }
    /// let picker = Widget::date_picker_with_config(
    ///     false, CalendarMonth::new(2026, 7).unwrap(), None,
    ///     Msg::Toggle, Msg::Close, Msg::Select, Msg::Navigate,
    ///     "Date", "YYYY-MM-DD",
    ///     CalendarConfig::new(CalendarLabels::ENGLISH, WeekStart::Monday),
    ///     Style::default(), Style::default(),
    /// );
    /// assert!(matches!(picker, Widget::Popover { .. }));
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub fn date_picker_with_config(
        open: bool,
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_toggle: Msg,
        on_dismiss: Msg,
        on_select: fn(CalendarDate) -> Msg,
        on_month_change: fn(CalendarMonth) -> Msg,
        accessibility_label: &'a str,
        placeholder: &'a str,
        config: CalendarConfig<'a>,
        style: Style,
        popup_style: Style,
    ) -> Self {
        Self::date_picker_composed(
            open,
            visible_month,
            selected,
            on_toggle,
            on_dismiss,
            &on_select,
            &on_month_change,
            accessibility_label,
            placeholder,
            config,
            style,
            popup_style,
        )
    }

    /// Captured date picker with default labels and eager snapshot messages.
    /// See [`Self::calendar_with`]; even a closed picker composes its calendar.
    #[allow(clippy::too_many_arguments)]
    pub fn date_picker_with(
        open: bool,
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_toggle: Msg,
        on_dismiss: Msg,
        on_select: impl Fn(CalendarDate) -> Msg + Send + Sync + 'static,
        on_month_change: impl Fn(CalendarMonth) -> Msg + Send + Sync + 'static,
        accessibility_label: &'a str,
        placeholder: &'a str,
        style: Style,
        popup_style: Style,
    ) -> Self {
        Self::date_picker_with_config_with(
            open,
            visible_month,
            selected,
            on_toggle,
            on_dismiss,
            on_select,
            on_month_change,
            accessibility_label,
            placeholder,
            CalendarConfig::default(),
            style,
            popup_style,
        )
    }

    /// Localized captured date picker with [`Self::calendar_with`] snapshot semantics.
    #[allow(clippy::too_many_arguments)]
    pub fn date_picker_with_config_with(
        open: bool,
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_toggle: Msg,
        on_dismiss: Msg,
        on_select: impl Fn(CalendarDate) -> Msg + Send + Sync + 'static,
        on_month_change: impl Fn(CalendarMonth) -> Msg + Send + Sync + 'static,
        accessibility_label: &'a str,
        placeholder: &'a str,
        config: CalendarConfig<'a>,
        style: Style,
        popup_style: Style,
    ) -> Self {
        Self::date_picker_composed(
            open,
            visible_month,
            selected,
            on_toggle,
            on_dismiss,
            &on_select,
            &on_month_change,
            accessibility_label,
            placeholder,
            config,
            style,
            popup_style,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn date_picker_composed(
        open: bool,
        visible_month: CalendarMonth,
        selected: Option<CalendarDate>,
        on_toggle: Msg,
        on_dismiss: Msg,
        on_select: &dyn Fn(CalendarDate) -> Msg,
        on_month_change: &dyn Fn(CalendarMonth) -> Msg,
        accessibility_label: &'a str,
        placeholder: &'a str,
        config: CalendarConfig<'a>,
        style: Style,
        popup_style: Style,
    ) -> Self {
        let anchor = date_picker_anchor(
            selected,
            on_toggle,
            accessibility_label,
            placeholder,
            style.clone(),
        );
        let content = Self::calendar_composed(
            visible_month,
            selected,
            on_select,
            on_month_change,
            config,
            fill_parent_style(),
        );
        Self::popover(open, anchor, content, Some(on_dismiss), style, popup_style)
    }
}

fn calendar_sections<'a, Msg>(
    visible_month: CalendarMonth,
    selected: Option<CalendarDate>,
    today: Option<CalendarDate>,
    on_select: &dyn Fn(CalendarDate) -> Msg,
    on_month_change: &dyn Fn(CalendarMonth) -> Msg,
    config: CalendarConfig<'a>,
) -> Vec<Widget<'a, Msg>> {
    let mut sections = Vec::with_capacity(8);
    sections.push(calendar_header(visible_month, on_month_change, config));
    sections.push(calendar_weekdays(config));
    sections.extend(calendar_weeks(
        visible_month,
        selected,
        today,
        on_select,
        on_month_change,
        config,
    ));
    sections
}

fn calendar_header<'a, Msg>(
    visible_month: CalendarMonth,
    on_month_change: &dyn Fn(CalendarMonth) -> Msg,
    config: CalendarConfig<'a>,
) -> Widget<'a, Msg> {
    let [previous_year, previous_month] =
        previous_navigation(visible_month, on_month_change, config);
    let [next_month, next_year] = next_navigation(visible_month, on_month_change, config);
    Widget::Row {
        children: vec![
            previous_year,
            previous_month,
            calendar_month_heading(visible_month, config),
            next_month,
            next_year,
        ],
        style: calendar_header_style(),
    }
}

fn previous_navigation<'a, Msg>(
    visible_month: CalendarMonth,
    on_month_change: &dyn Fn(CalendarMonth) -> Msg,
    config: CalendarConfig<'a>,
) -> [Widget<'a, Msg>; 2] {
    let previous_year = visible_month.previous_year().unwrap_or(visible_month);
    let previous_month = visible_month.previous().unwrap_or(visible_month);
    [
        calendar_navigation_button(
            "«",
            config.labels.previous_year,
            on_month_change(previous_year),
        ),
        calendar_navigation_button(
            "‹",
            config.labels.previous_month,
            on_month_change(previous_month),
        ),
    ]
}

fn next_navigation<'a, Msg>(
    visible_month: CalendarMonth,
    on_month_change: &dyn Fn(CalendarMonth) -> Msg,
    config: CalendarConfig<'a>,
) -> [Widget<'a, Msg>; 2] {
    let next_month = visible_month.next().unwrap_or(visible_month);
    let next_year = visible_month.next_year().unwrap_or(visible_month);
    [
        calendar_navigation_button("›", config.labels.next_month, on_month_change(next_month)),
        calendar_navigation_button("»", config.labels.next_year, on_month_change(next_year)),
    ]
}

fn calendar_navigation_button<'a, Msg>(
    icon: &'static str,
    accessibility_label: &'a str,
    message: Msg,
) -> Widget<'a, Msg> {
    Widget::ButtonContent {
        label: accessibility_label,
        child: Box::new(Widget::Container {
            child: Box::new(Widget::Text {
                content: icon.into(),
                style: Style::default(),
                color: None,
                size: 16.0,
            }),
            style: navigation_icon_style(),
            color: None,
            radius: 0.0,
        }),
        on_press: message,
        style: navigation_button_style(),
        color: None,
        variant: ButtonVariant::Text,
    }
}

fn calendar_month_heading<'a, Msg>(
    visible_month: CalendarMonth,
    config: CalendarConfig<'a>,
) -> Widget<'a, Msg> {
    let month_name = config.labels.months[visible_month.month() as usize - 1];
    Widget::Container {
        child: Box::new(Widget::Row {
            children: calendar_heading_text(month_name, visible_month.year()),
            style: calendar_heading_content_style(),
        }),
        style: calendar_heading_style(),
        color: None,
        radius: 0.0,
    }
}

fn calendar_heading_text<'a, Msg>(month_name: &str, year: i32) -> Vec<Widget<'a, Msg>> {
    let month_name = month_name.to_owned();
    let year = year.to_string();
    vec![
        Widget::rich_text(RichText::plain(month_name), calendar_label_text_style()),
        Widget::rich_text(
            RichText::from_span(RichTextSpan::owned(year).bold()),
            calendar_label_text_style(),
        ),
    ]
}

fn calendar_weekdays<'a, Msg>(config: CalendarConfig<'a>) -> Widget<'a, Msg> {
    let children = (0..7)
        .map(|column| weekday_label(config.labels, config.week_start, column))
        .map(calendar_weekday_heading)
        .collect();
    Widget::Row {
        children,
        style: calendar_row_style(CALENDAR_WEEKDAY_HEIGHT),
    }
}

fn calendar_weekday_heading<'a, Msg>(label: &str) -> Widget<'a, Msg> {
    Widget::Container {
        child: Box::new(Widget::Text {
            content: label.into(),
            style: calendar_label_text_style(),
            color: None,
            size: 11.0,
        }),
        style: calendar_weekday_cell_style(),
        color: None,
        radius: 0.0,
    }
}

fn calendar_weeks<'a, Msg>(
    visible_month: CalendarMonth,
    selected: Option<CalendarDate>,
    today: Option<CalendarDate>,
    on_select: &dyn Fn(CalendarDate) -> Msg,
    on_month_change: &dyn Fn(CalendarMonth) -> Msg,
    config: CalendarConfig<'a>,
) -> Vec<Widget<'a, Msg>> {
    calendar_grid(visible_month, config.week_start)
        .chunks(7)
        .map(|week| Widget::Row {
            children: week
                .iter()
                .map(|cell| {
                    calendar_day_button(
                        *cell,
                        visible_month,
                        selected,
                        today,
                        on_select,
                        on_month_change,
                    )
                })
                .collect(),
            style: calendar_row_style(CALENDAR_DAY_HEIGHT),
        })
        .collect()
}

fn calendar_day_button<'a, Msg>(
    cell: CalendarGridCell,
    visible_month: CalendarMonth,
    selected: Option<CalendarDate>,
    today: Option<CalendarDate>,
    on_select: &dyn Fn(CalendarDate) -> Msg,
    on_month_change: &dyn Fn(CalendarMonth) -> Msg,
) -> Widget<'a, Msg> {
    let is_today = cell.date.is_some_and(|date| today == Some(date));
    let is_selected = cell.date.is_some_and(|date| selected == Some(date));
    let variant = if is_today {
        ButtonVariant::Ghost
    } else if is_selected {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Text
    };
    let (text, on_press) = match cell.date {
        Some(date) => (day_number_label(date.day()), on_select(date)),
        None => ("", on_month_change(visible_month)),
    };
    // Generic Button text reserves 32px horizontally, which cannot fit two digits
    // in a seven-column calendar. Own the compact content layout locally instead.
    Widget::ButtonContent {
        label: text,
        child: Box::new(Widget::Container {
            child: Box::new(calendar_day_label(
                text,
                is_today && is_selected,
                cell.is_visible_month || is_today || is_selected,
            )),
            style: calendar_day_content_style(),
            color: is_today.then_some(Color::from_argb(42, 73, 129, 230)),
            radius: if is_today { 5.0 } else { 0.0 },
        }),
        on_press,
        style: Style {
            // Leave the Ghost frame exposed around the tinted interior.
            padding: Rect::length(if is_today { 1.0_f32 } else { 0.0_f32 }),
            ..calendar_cell_style(CALENDAR_DAY_HEIGHT)
        },
        color: None,
        variant,
    }
}

fn calendar_day_label<'a, Msg>(text: &'a str, bold: bool, full_size: bool) -> Widget<'a, Msg> {
    if bold {
        return Widget::rich_text(
            RichText::from_span(RichTextSpan::borrowed(text).bold()),
            calendar_label_text_style(),
        );
    }
    Widget::Text {
        content: text.into(),
        style: calendar_label_text_style(),
        color: None,
        size: if full_size { 16.0 } else { 14.0 },
    }
}

fn date_picker_anchor<'a, Msg>(
    selected: Option<CalendarDate>,
    on_toggle: Msg,
    accessibility_label: &'a str,
    placeholder: &'a str,
    style: Style,
) -> Widget<'a, Msg> {
    let display = selected
        .map(|date| date.to_string())
        .unwrap_or_else(|| placeholder.to_owned());
    Widget::ButtonContent {
        label: accessibility_label,
        child: Box::new(date_picker_value(display)),
        on_press: on_toggle,
        style,
        color: None,
        variant: ButtonVariant::Ghost,
    }
}

fn date_picker_value<'a, Msg>(display: String) -> Widget<'a, Msg> {
    Widget::Container {
        child: Box::new(Widget::Text {
            content: display,
            style: fill_parent_style(),
            color: None,
            size: 14.0,
        }),
        style: date_picker_value_style(),
        color: None,
        radius: 0.0,
    }
}
