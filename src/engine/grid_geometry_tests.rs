use super::*;
use crate::{GridSection, GridSectionMetrics, VirtualItemKey};

fn sections() -> [GridSection<'static>; 2] {
    [
        GridSection {
            key: VirtualItemKey::new(1).unwrap(),
            first_index: 0,
            label: "Folders",
        },
        GridSection {
            key: VirtualItemKey::new(2).unwrap(),
            first_index: 5,
            label: "Files",
        },
    ]
}

#[test]
fn grid_sections_reset_columns_reserve_headers_and_skip_gaps() {
    let sections = sections();
    let g = GridGeometry::new(
        12,
        3,
        40.0,
        Some(GridSections::try_new(&sections, 12, GridSectionMetrics::default()).unwrap()),
    );
    assert_eq!(g.row_count, 5);
    assert_eq!(g.total_height, 304.0);
    assert_eq!(g.item_position(4), (1, 80.0));
    assert_eq!(g.item_position(5), (0, 184.0));
    assert_eq!(g.vertical(4, true), 6);
    assert_eq!(g.vertical(5, false), 3);
    assert_eq!(g.page(0, true, 120.0), 5);
    for width in [320.0, 800.0] {
        let header = g.header_rect(1, width, 0.0);
        assert!(header.right < width - SCROLLBAR_W);
        assert!(header.bottom < g.item_rect(5, width, 0.0).top);
        assert_eq!(g.index_at(20.0, header.center_y(), width, 0.0, 320.0), None);
        assert_eq!(g.index_at(20.0, 122.0, width, 0.0, 320.0), None);
        let rect = g.item_rect(5, width, 0.0);
        assert_eq!(
            g.index_at(rect.center_x(), rect.center_y(), width, 0.0, 320.0),
            Some(5)
        );
        assert_eq!(
            g.index_at(rect.left, rect.top - 1.0, width, 0.0, 320.0),
            None
        );
    }
    let mut state = VirtualGridState {
        viewport_h: 80.0,
        scroll_y: 999.0,
        selected_item: Some(99),
        ..Default::default()
    };
    g.clamp(&mut state);
    assert_eq!(state.scroll_y, 224.0);
    assert_eq!(state.selected_item, None);
    g.reveal(&mut state, 5);
    assert_eq!(state.scroll_y, 184.0);
    g.reveal(&mut state, 11);
    assert_eq!(state.scroll_y, 224.0);
    assert_eq!(g.visible_items(124.0, 32.0), Vec::<usize>::new());
    assert_eq!(g.visible_headers(124.0, 32.0).collect::<Vec<_>>(), vec![1]);
}

#[test]
fn grid_sections_empty_metadata_is_flat_and_large_sources_stay_lazy() {
    let flat = GridGeometry::new(1_000_000, 3, 40.0, None);
    let empty = GridGeometry::new(
        1_000_000,
        3,
        40.0,
        Some(GridSections::try_new(&[], 1_000_000, Default::default()).unwrap()),
    );
    assert_eq!(flat.total_height, empty.total_height);
    assert_eq!(
        flat.visible_items(1234.0, 80.0),
        empty.visible_items(1234.0, 80.0)
    );
    let sections = sections();
    let g = GridGeometry::new(
        1_000_000,
        3,
        40.0,
        Some(GridSections::try_new(&sections, 1_000_000, Default::default()).unwrap()),
    );
    assert!(g.visible_items(100_000.0, 80.0).len() <= 9);
    let resized = GridGeometry::new(
        12,
        1,
        40.0,
        Some(GridSections::try_new(&sections, 12, Default::default()).unwrap()),
    );
    assert_eq!(resized.item_position(5), (0, 304.0));
}

#[test]
fn grid_sections_rectangles_skip_missing_columns_and_flat_empty_metadata_agree() {
    let sections = sections();
    let metadata = GridSections::try_new(&sections, 12, Default::default()).unwrap();
    let grid = GridGeometry::new(12, 3, 40.0, Some(metadata));
    assert_eq!(grid.rectangle(1, 10), [1, 2, 4, 6, 7, 9, 10]);
    assert_eq!(grid.rectangle(10, 1), grid.rectangle(1, 10));
    assert_eq!(grid.rectangle(2, 7), [2, 7]); // Missing column 2 in the folder tail.
    assert!(grid.rectangle(12, 1).is_empty());
    let flat = GridGeometry::new(12, 3, 40.0, None);
    let empty = GridGeometry::new(
        12,
        3,
        40.0,
        Some(GridSections::try_new(&[], 12, Default::default()).unwrap()),
    );
    assert_eq!(flat.rectangle(1, 10), [1, 4, 7, 10]);
    assert_eq!(flat.rectangle(1, 10), empty.rectangle(1, 10));
    for key in [
        winit::keyboard::NamedKey::ArrowDown,
        winit::keyboard::NamedKey::ArrowUp,
        winit::keyboard::NamedKey::PageDown,
        winit::keyboard::NamedKey::PageUp,
        winit::keyboard::NamedKey::Home,
        winit::keyboard::NamedKey::End,
    ] {
        let key = winit::keyboard::Key::Named(key);
        assert_eq!(
            flat.navigation(&key, Some(4), 80.0),
            empty.navigation(&key, Some(4), 80.0)
        );
        assert_eq!(
            GridGeometry::new(0, 3, 40.0, None).navigation(&key, None, 80.0),
            None
        );
    }
}

#[test]
fn grid_sections_minimum_row_pitch_keeps_bodies_and_scrolling_nonoverlapping() {
    let sections = sections();
    let metadata = GridSections::try_new(&sections, 12, Default::default()).unwrap();
    for requested in [4.0, 12.0, 19.0] {
        let grid = GridGeometry::new(12, 3, requested, Some(metadata));
        assert_eq!(grid.total_height, 204.0);
        for width in [320.0, 800.0] {
            let first = grid.item_rect(0, width, 0.0);
            let next = grid.item_rect(3, width, 0.0);
            assert_eq!(first.height(), 12.0);
            assert_eq!(next.top - first.top, 20.0);
            assert_eq!(next.top - first.bottom, 8.0);
            let mut state = VirtualGridState {
                viewport_h: 80.0,
                ..Default::default()
            };
            grid.reveal(&mut state, 11);
            assert_eq!(state.scroll_y, 124.0);
            let last = grid.item_rect(11, width, state.scroll_y);
            assert_eq!(
                grid.index_at(
                    last.center_x(),
                    last.center_y(),
                    width,
                    state.scroll_y,
                    80.0
                ),
                Some(11)
            );
        }
        let empty = GridSections::try_new(&[], 12, Default::default()).unwrap();
        assert_eq!(
            GridGeometry::new(12, 3, requested, Some(empty)).total_height,
            4.0 * requested
        );
    }
}
