// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use rutter::combo_box::ComboBoxWith;
use rutter::search::{SearchLabels, SearchMatcher};
use rutter::{
    ButtonVariant, CalendarLabels, ClockFormat, ClockTime, HeadingLevel, RichText, RichTextSize,
    RichTextSpan, TimeZone, Widget, spacing,
};
use taffy::prelude::*;

use super::{
    Message,
    city_catalog::{City, cities, default_city, search},
};

pub(super) const CITY_PICKER_ID: u64 = 22;
const TRASH_ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M3 6h18M9 6V4h6v2M5.5 6l1 14h11l1-14M10 10v6m4-6v6" fill="none" stroke="#808080" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WorldClockAction {
    Search(String),
    Choose(usize),
    Add(usize),
    Remove(usize),
    IgnoreStaleChoice,
}

#[derive(Clone)]
struct ClockSlot {
    city: usize,
    // Tombstones are only kept for previously pinned cities, preserving the
    // surviving buttons' focus paths without allocating a node per catalog entry.
    display: Option<String>,
}

#[derive(Clone)]
pub(super) struct WorldClocks {
    slots: Vec<ClockSlot>,
    query: String,
    matches: CityMatches,
    candidate: Option<usize>,
    sampled_at: i64,
    pub(super) refresh_at: Instant,
}

#[derive(Clone)]
struct CityMatches {
    indices: Arc<[usize]>,
    labels: Vec<&'static str>,
}

impl CityMatches {
    fn new(query: &str) -> Self {
        Self::from_indices(search(query))
    }

    fn from_indices(indices: Vec<usize>) -> Self {
        let labels = indices
            .iter()
            .map(|&index| cities()[index].name.as_str())
            .collect();
        Self {
            indices: indices.into(),
            labels,
        }
    }
}

impl Default for WorldClocks {
    fn default() -> Self {
        let now = Utc::now();
        let mut world = Self {
            slots: Vec::new(),
            query: String::new(),
            matches: CityMatches::new(""),
            candidate: None,
            sampled_at: now.timestamp(),
            refresh_at: next_minute(now, Instant::now()),
        };
        world.pin(default_city());
        world
    }
}

impl WorldClocks {
    pub(super) fn visible_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.display.is_some())
            .count()
    }

    pub(super) fn refresh(&mut self, wall: DateTime<Utc>, now: Instant) {
        self.sampled_at = wall.timestamp();
        self.refresh_at = next_minute(wall, now);
        for slot in &mut self.slots {
            if slot.display.is_some() {
                slot.display = Some(clock_text(&cities()[slot.city], self.sampled_at));
            }
        }
    }

    pub(super) fn update(&mut self, action: WorldClockAction) {
        match action {
            WorldClockAction::Search(query) => {
                self.matches = CityMatches::new(&query);
                self.query = query;
                self.candidate = None;
            }
            WorldClockAction::Choose(index) => {
                if let Some(city) = cities().get(index) {
                    self.query.clone_from(&city.name);
                    self.matches = CityMatches::from_indices(vec![index]);
                    self.candidate = Some(index);
                }
            }
            WorldClockAction::Add(index)
                if self.candidate == Some(index) && !self.is_pinned(index) =>
            {
                self.pin(index);
                self.query.clear();
                self.matches = CityMatches::new("");
                self.candidate = None;
            }
            WorldClockAction::Remove(index) => {
                if let Some(slot) = self.slot_mut(index) {
                    slot.display = None;
                }
            }
            _ => {}
        }
    }

    fn slot_mut(&mut self, index: usize) -> Option<&mut ClockSlot> {
        self.slots.iter_mut().find(|slot| slot.city == index)
    }

    fn is_pinned(&self, index: usize) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.city == index && slot.display.is_some())
    }

    fn pin(&mut self, index: usize) {
        let display = Some(clock_text(&cities()[index], self.sampled_at));
        if let Some(slot) = self.slot_mut(index) {
            slot.display = display;
        } else {
            self.slots.push(ClockSlot {
                city: index,
                display,
            });
        }
    }

    pub(super) fn view(&self) -> Widget<'_, Message> {
        let rows = self.slots.iter().map(|slot| match &slot.display {
            Some(display) => city_row(slot.city, display),
            None => Widget::Column {
                children: vec![],
                style: Style {
                    display: Display::None,
                    ..Style::default()
                },
            },
        });
        let empty = self
            .slots
            .iter()
            .all(|slot| slot.display.is_none())
            .then(|| {
                Widget::rich_text(
                    RichText::plain("Nenhuma cidade adicionada."),
                    Style::default(),
                )
            });
        Widget::Column {
            children: vec![
                Widget::heading(HeadingLevel::H3, "Relógios mundiais", Style::default()),
                self.city_picker(),
                Widget::Column {
                    children: rows.chain(empty).collect(),
                    style: column_style(spacing::MD),
                },
            ],
            style: column_style(spacing::SM),
        }
    }

    fn city_picker(&self) -> Widget<'_, Message> {
        let indices = Arc::clone(&self.matches.indices);
        let options = ComboBoxWith::new(&self.matches.labels, move |row| {
            Message::WorldClock(match indices.get(row) {
                Some(&index) => WorldClockAction::Choose(index),
                None => WorldClockAction::IgnoreStaleChoice,
            })
        })
        .with_label("Cidade e país")
        .with_placeholder("Pesquisar…")
        .with_matcher(SearchMatcher::Custom(|_, _| Some(0)))
        .with_selected_index(self.candidate.map(|_| 0))
        .with_labels(SearchLabels::PORTUGUESE);
        let add = self.candidate.filter(|&index| !self.is_pinned(index));
        Widget::Row {
            children: vec![
                Widget::combo_box_with(
                    CITY_PICKER_ID,
                    &self.query,
                    |query| Message::WorldClock(WorldClockAction::Search(query)),
                    options,
                    Style {
                        size: Size {
                            height: Dimension::length(40.0),
                            width: Dimension::auto(),
                        },
                        flex_grow: 1.0,
                        flex_basis: Dimension::length(0.0),
                        min_size: Size::length(0.0_f32),
                        ..Style::default()
                    },
                ),
                Widget::button_content(
                    "Adicionar cidade",
                    centered(Widget::Text {
                        content: "Adicionar".into(),
                        style: Style::default(),
                        color: None,
                        size: 14.0,
                    }),
                    Message::WorldClock(WorldClockAction::Add(add.unwrap_or(usize::MAX))),
                    Style {
                        size: Size::from_lengths(104.0, 40.0),
                        flex_shrink: 0.0,
                        ..Style::default()
                    },
                    None,
                    ButtonVariant::Primary,
                )
                .enabled(add.is_some()),
            ],
            style: Style {
                align_items: Some(AlignItems::FlexEnd),
                gap: Size::length(spacing::SM),
                ..Style::default()
            },
        }
    }
}

fn next_minute(wall: DateTime<Utc>, now: Instant) -> Instant {
    now + Duration::from_secs((60 - wall.timestamp().rem_euclid(60)) as u64)
        - Duration::from_nanos(u64::from(wall.timestamp_subsec_nanos()))
}

fn clock_text(city: &City, timestamp: i64) -> String {
    let format = ClockFormat::twenty_four_hour()
        .with_time_zone(false)
        .with_seconds(false)
        .with_local_date(&CalendarLabels::PORTUGUESE.weekdays_sunday_first)
        .with_utc_offset(true);
    ClockTime::from_unix_timestamp(timestamp, 0, TimeZone::from(city.zone))
        .expect("current UTC instant must be representable")
        .format(format)
}

fn city_row(index: usize, display: &str) -> Widget<'_, Message> {
    let city = &cities()[index];
    Widget::Column {
        children: vec![
            Widget::Row {
                children: vec![
                    Widget::rich_text(
                        RichText::from_span(RichTextSpan::borrowed(&city.name).bold()),
                        Style {
                            flex_grow: 1.0,
                            min_size: Size::length(0.0_f32),
                            ..Style::default()
                        },
                    ),
                    trash_button(index, &city.remove_label),
                ],
                style: Style {
                    align_items: Some(AlignItems::Center),
                    gap: Size::length(spacing::SM),
                    ..Style::default()
                },
            },
            Widget::rich_text(
                RichText::from_span(
                    RichTextSpan::borrowed(display)
                        .with_size(RichTextSize::new(13.0).expect("valid text size")),
                ),
                Style::default(),
            ),
        ],
        style: column_style(spacing::XS),
    }
}

fn trash_button(index: usize, label: &str) -> Widget<'_, Message> {
    Widget::button_content(
        label,
        centered(Widget::Image {
            data: TRASH_ICON,
            style: Style {
                size: Size::length(18.0_f32),
                ..Style::default()
            },
            radius: 0.0,
        }),
        Message::WorldClock(WorldClockAction::Remove(index)),
        Style {
            size: Size::length(32.0_f32),
            flex_shrink: 0.0,
            ..Style::default()
        },
        None,
        ButtonVariant::Text,
    )
}

fn centered(child: Widget<'_, Message>) -> Widget<'_, Message> {
    Widget::Container {
        child: Box::new(child),
        style: Style {
            size: Size::percent(1.0_f32),
            align_items: Some(AlignItems::Center),
            justify_content: Some(JustifyContent::Center),
            ..Style::default()
        },
        color: None,
        radius: 0.0,
    }
}

fn column_style(gap: f32) -> Style {
    Style {
        flex_shrink: 0.0,
        gap: Size::length(gap),
        ..Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city_catalog::city_names;

    #[test]
    fn adding_requires_a_committed_choice_and_reuses_the_removed_city_slot() {
        let mut world = WorldClocks::default();
        let city = city_names()
            .iter()
            .position(|name| *name == "Katmandu, Nepal")
            .unwrap();
        world.update(WorldClockAction::Search("nepal".into()));
        world.update(WorldClockAction::Add(city));
        assert!(!world.is_pinned(city));
        world.update(WorldClockAction::Choose(city));
        world.update(WorldClockAction::Add(city));
        world.update(WorldClockAction::Choose(city));
        world.update(WorldClockAction::Add(city));
        assert_eq!(world.slots.len(), 2);
        assert!(world.is_pinned(city));
        world.update(WorldClockAction::Remove(default_city()));
        assert!(world.slots[0].display.is_none());
        assert_eq!(world.slots[1].city, city);
        world.update(WorldClockAction::Remove(city));
        world.update(WorldClockAction::Add(city));
        assert_eq!(world.slots.len(), 2);
        assert!(world.is_pinned(city));
    }

    #[test]
    fn refresh_targets_minute_boundaries_and_preserves_local_date_and_offset() {
        let mut world = WorldClocks::default();
        let city = city_names()
            .iter()
            .position(|name| *name == "Katmandu, Nepal")
            .unwrap();
        let now = Instant::now();
        let wall = DateTime::from_timestamp(1_704_146_400, 750_000_000).unwrap();
        world.refresh(wall, now);
        world.pin(city);
        assert_eq!(world.refresh_at - now, Duration::from_millis(59_250));
        assert_eq!(
            world.slots[1].display.as_deref(),
            Some("03:45 · Ter, 02/01/2024 · UTC+05:45")
        );
        world.refresh(
            DateTime::from_timestamp(wall.timestamp() + 60, 0).unwrap(),
            now,
        );
        assert_eq!(
            world.slots[1].display.as_deref(),
            Some("03:46 · Ter, 02/01/2024 · UTC+05:45")
        );
    }

    #[test]
    fn two_cities_with_the_same_zone_can_be_pinned_independently() {
        let mut world = WorldClocks::default();
        for query in ["Rio de Janeiro", "Brasília"] {
            world.update(WorldClockAction::Search(query.into()));
            let city = world.matches.indices[0];
            assert_eq!(cities()[city].name, format!("{query}, Brasil"));
            world.update(WorldClockAction::Choose(city));
            world.update(WorldClockAction::Add(city));
        }
        assert_eq!(world.slots.len(), 3);
        let removed = world.slots[1].city;
        world.update(WorldClockAction::Remove(removed));
        assert!(world.slots[0].display.is_some() && world.slots[2].display.is_some());
    }
}
