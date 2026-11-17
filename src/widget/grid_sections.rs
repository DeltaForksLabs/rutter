//! Optional section metadata for keyed interactive grids.
use super::VirtualItemKey;
use std::{collections::HashSet, fmt};

/// A labeled, nonempty range in source order. The next section ends this range.
/// Keys identify headers independently of item keys and stay stable when regrouping.
#[derive(Debug, Clone, Copy)]
pub struct GridSection<'a> {
    pub key: VirtualItemKey,
    pub first_index: usize,
    pub label: &'a str,
}

/// Logical-pixel header and section spacing. Headers are single-line and ellipsized.
#[derive(Debug, Clone, Copy)]
pub struct GridSectionMetrics {
    pub header_height: f32,
    pub header_gap: f32,
    pub section_gap: f32,
}
impl Default for GridSectionMetrics {
    fn default() -> Self {
        Self {
            header_height: 32.0,
            header_gap: crate::spacing::SM,
            section_gap: crate::spacing::XL,
        }
    }
}

/// Validated borrowed metadata; an empty slice preserves the exact flat grid layout.
/// Only keyed interactive grids consume it; lists and carousels ignore it.
/// Nonempty sections clamp the grid's `item_height` to a minimum 20 logical
/// pixels of row pitch (12px usable body plus an 8px gutter), including for
/// painting, scrolling and hit testing. Empty metadata retains the flat pitch.
#[derive(Debug, Clone, Copy)]
pub struct GridSections<'a> {
    sections: &'a [GridSection<'a>],
    item_count: usize,
    metrics: GridSectionMetrics,
}

/// Invalid section boundaries, identities, metrics, or source length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridSectionsError {
    InvalidMetrics,
    InvalidBoundary {
        section: usize,
        first_index: usize,
        item_count: usize,
    },
    DuplicateKey {
        key: VirtualItemKey,
    },
    ItemCountMismatch {
        expected: usize,
        actual: usize,
    },
}
impl fmt::Display for GridSectionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMetrics => write!(
                f,
                "grid section metrics must fit finite logical coordinates, with header height >= 24 and gaps >= 0"
            ),
            Self::InvalidBoundary {
                section,
                first_index,
                item_count,
            } => write!(
                f,
                "invalid grid section {section} boundary {first_index} for {item_count} items; expected first boundary 0 and strictly increasing boundaries below item count"
            ),
            Self::DuplicateKey { key } => write!(
                f,
                "duplicate grid section key {}; expected unique header keys",
                key.get()
            ),
            Self::ItemCountMismatch { expected, actual } => write!(
                f,
                "grid sections validated for {expected} items, but source contains {actual}"
            ),
        }
    }
}
impl std::error::Error for GridSectionsError {}
impl<'a> GridSections<'a> {
    /// Validates complete, ordered, nonempty sections without building any items.
    /// Use an empty slice to disable headers, including for an empty source.
    pub fn try_new(
        sections: &'a [GridSection<'a>],
        item_count: usize,
        metrics: GridSectionMetrics,
    ) -> Result<Self, GridSectionsError> {
        let header_extent = (metrics.header_height as f64 + metrics.header_gap as f64)
            * sections.len() as f64
            + metrics.section_gap as f64 * sections.len().saturating_sub(1) as f64;
        if !metrics.header_height.is_finite()
            || metrics.header_height < 24.0
            || !metrics.header_gap.is_finite()
            || metrics.header_gap < 0.0
            || !metrics.section_gap.is_finite()
            || metrics.section_gap < 0.0
            || header_extent > f32::MAX as f64
        {
            return Err(GridSectionsError::InvalidMetrics);
        }
        let mut keys = HashSet::with_capacity(sections.len());
        for (index, section) in sections.iter().enumerate() {
            if section.first_index >= item_count
                || (index == 0 && section.first_index != 0)
                || (index > 0 && section.first_index <= sections[index - 1].first_index)
            {
                return Err(GridSectionsError::InvalidBoundary {
                    section: index,
                    first_index: section.first_index,
                    item_count,
                });
            }
            if !keys.insert(section.key) {
                return Err(GridSectionsError::DuplicateKey { key: section.key });
            }
        }
        Ok(Self {
            sections,
            item_count,
            metrics,
        })
    }
    /// Returns the original section labels, keys and source boundaries.
    pub fn sections(&self) -> &'a [GridSection<'a>] {
        self.sections
    }
    pub(crate) fn item_count(&self) -> usize {
        self.item_count
    }
    pub(crate) fn metrics(&self) -> GridSectionMetrics {
        self.metrics
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyedVirtualItems, Widget, WidgetIdSnapshot};
    use taffy::prelude::Style;
    fn section(key: u64, first_index: usize) -> GridSection<'static> {
        GridSection {
            key: VirtualItemKey::new(key).unwrap(),
            first_index,
            label: "Files",
        }
    }
    #[test]
    fn grid_sections_header_identity_uses_keys_and_a_distinct_namespace_without_building_files() {
        let keys: Vec<_> = (1..=4).map(|n| VirtualItemKey::new(n).unwrap()).collect();
        let build =
            |_| -> Option<Widget<'_, ()>> { panic!("identity validation must remain lazy") };
        let first = [section(1, 0), section(2, 3)];
        let regrouped = [section(2, 0), section(1, 2)];
        let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
        let first_grid = Widget::interactive_virtual_grid_content(
            3,
            40.0,
            items
                .with_grid_sections(GridSections::try_new(&first, 4, Default::default()).unwrap())
                .unwrap(),
            |_| (),
            Style::default(),
        )
        .with_id(70);
        let next_grid = Widget::interactive_virtual_grid_content(
            2,
            40.0,
            items
                .with_grid_sections(
                    GridSections::try_new(&regrouped, 4, Default::default()).unwrap(),
                )
                .unwrap(),
            |_| (),
            Style::default(),
        )
        .with_id(70);
        assert_eq!(
            WidgetIdSnapshot::capture(&first_grid).unwrap(),
            WidgetIdSnapshot::capture(&next_grid).unwrap()
        );
        let mut path = Vec::new();
        super::super::push_interactive_virtual_item_path(&mut path, keys[0]);
        let child: Widget<'_, ()> = Widget::checkbox_with(false, |_| (), "File", Style::default());
        assert_ne!(
            super::super::grid_section_id(70, keys[0]),
            child.keyboard_focus_id(&path).unwrap()
        );
        assert_ne!(
            super::super::grid_section_id(70, keys[0]),
            super::super::grid_section_id(70, keys[1])
        );
    }
    #[test]
    fn grid_sections_validate_boundaries_keys_metrics_and_empty_sources() {
        let metrics = GridSectionMetrics::default();
        assert!(GridSections::try_new(&[], 0, metrics).is_ok());
        assert!(GridSections::try_new(&[], 100, metrics).is_ok());
        for boundaries in [
            vec![section(1, 1)],
            vec![section(1, 0), section(2, 0)],
            vec![section(1, 0), section(2, 4), section(3, 2)],
            vec![section(1, 0), section(2, 5)],
        ] {
            assert!(matches!(
                GridSections::try_new(&boundaries, 5, metrics),
                Err(GridSectionsError::InvalidBoundary { .. })
            ));
        }
        assert!(GridSections::try_new(&[section(1, 0)], 0, metrics).is_err());
        assert!(
            GridSections::try_new(
                &[section(1, 0)],
                1,
                GridSectionMetrics {
                    header_height: f32::MAX,
                    header_gap: f32::MAX,
                    section_gap: 0.0,
                }
            )
            .is_err()
        );
        assert!(matches!(
            GridSections::try_new(&[section(1, 0), section(1, 2)], 5, metrics),
            Err(GridSectionsError::DuplicateKey { .. })
        ));
        for invalid in [f32::NAN, f32::INFINITY, -1.0] {
            assert!(
                GridSections::try_new(
                    &[],
                    0,
                    GridSectionMetrics {
                        header_height: invalid,
                        ..metrics
                    }
                )
                .is_err()
            );
            assert!(
                GridSections::try_new(
                    &[],
                    0,
                    GridSectionMetrics {
                        header_gap: invalid,
                        ..metrics
                    }
                )
                .is_err()
            );
            assert!(
                GridSections::try_new(
                    &[],
                    0,
                    GridSectionMetrics {
                        section_gap: invalid,
                        ..metrics
                    }
                )
                .is_err()
            );
        }
        assert!(
            GridSections::try_new(
                &[],
                0,
                GridSectionMetrics {
                    header_height: 23.0,
                    ..metrics
                }
            )
            .is_err()
        );
        let keys = [VirtualItemKey::new(1).unwrap()];
        let build = |_| None::<super::super::Widget<'_, ()>>;
        let items = super::super::KeyedVirtualItems::try_new(&keys, &build).unwrap();
        assert!(matches!(
            items.with_grid_sections(GridSections::try_new(&[], 0, metrics).unwrap()),
            Err(GridSectionsError::ItemCountMismatch {
                expected: 0,
                actual: 1
            })
        ));
    }
}
