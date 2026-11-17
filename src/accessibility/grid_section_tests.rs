//! Section heading bounds follow painting clips without changing legacy nodes.
use super::*;
use crate::engine::widget_state::{ScrollState, VirtualGridState, VirtualListState};
use crate::layout::{build_layout_tree, compute_layout_with_renderer};
use crate::{GridSection, GridSections, VirtualItemKey};
use taffy::prelude::{FlexDirection, Size, Style};

const GRID: u64 = 42;
const OUTER: u64 = 90;
const LABEL: &str = "Shared folders — 東京 القاهرة — full localized section label";

fn style(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Style::default()
    }
}

fn item<'a>(_: usize) -> Option<Widget<'a, ()>> {
    Some(Widget::Text {
        content: "File".into(),
        style: Style::default(),
        size: 14.0,
        color: None,
    })
}

fn declarations() -> [GridSection<'static>; 1] {
    [GridSection {
        key: VirtualItemKey::new(1).unwrap(),
        first_index: 0,
        label: LABEL,
    }]
}

fn grid<'a>(keys: &'a [VirtualItemKey], sections: &'a [GridSection<'a>]) -> Widget<'a, ()> {
    let items = KeyedVirtualItems::try_new(keys, &item)
        .unwrap()
        .with_grid_sections(
            GridSections::try_new(sections, keys.len(), Default::default()).unwrap(),
        )
        .unwrap();
    Widget::interactive_virtual_grid_content(1, 40.0, items, |_| (), style(320.0, 96.0))
        .with_id(GRID)
}

fn states(scroll_y: f32) -> HashMap<u64, WidgetState> {
    HashMap::from([(
        GRID,
        WidgetState::VGrid(VirtualGridState {
            scroll_y,
            viewport_w: 320.0,
            viewport_h: 96.0,
            ..Default::default()
        }),
    )])
}

fn update(
    widget: &Widget<'_, ()>,
    states: &HashMap<u64, WidgetState>,
    viewport: (f32, f32),
) -> TreeUpdate {
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, widget, LayoutDirection::Ltr);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(viewport.0 as u32, viewport.1 as u32),
        &RichTextRenderer::new(),
    );
    build_accessibility_update(
        &tree,
        widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: states,
            focused_widget_id: None,
            viewport,
            direction: LayoutDirection::Ltr,
        },
    )
}

fn assert_heading(update: &TreeUpdate, expected: Option<Rect>) {
    assert_grid_heading(update, GRID, expected);
}

fn assert_grid_heading(update: &TreeUpdate, grid_id: u64, expected: Option<Rect>) {
    let ids: HashSet<_> = update.nodes.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids.len(), update.nodes.len());
    for (_, node) in &update.nodes {
        for child in node.children() {
            assert!(ids.contains(child), "dangling child {child:?}");
        }
    }
    let id = access_node_id(crate::widget::grid_section_id(
        grid_id,
        VirtualItemKey::new(1).unwrap(),
    ));
    let heading = update
        .nodes
        .iter()
        .find(|(node_id, _)| *node_id == id)
        .map(|(_, node)| node);
    if let Some(bounds) = expected {
        let heading = heading.expect("partially visible heading must remain accessible");
        assert_eq!(heading.bounds(), Some(bounds));
        assert_eq!(heading.label(), Some(LABEL));
        assert_eq!(heading.role(), Role::Heading);
        assert!(!heading.supports_action(Action::Click));
    } else {
        assert!(heading.is_none(), "fully clipped heading must be omitted");
    }
}

#[test]
fn grid_sections_accessibility_intersects_grid_and_window_bounds() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let sections = declarations();
    let widget = grid(&keys, &sections);
    for (scroll, viewport, bounds) in [
        (16.0, (320.0, 96.0), Some(Rect::new(8.0, 0.0, 300.0, 16.0))),
        (0.0, (128.0, 12.0), Some(Rect::new(8.0, 0.0, 128.0, 12.0))),
        (0.0, (4.0, 96.0), None),
        (32.0, (320.0, 96.0), None),
    ] {
        assert_heading(&update(&widget, &states(scroll), viewport), bounds);
    }
}

#[test]
fn keyed_multi_accessibility_exposes_controlled_cells_not_selected_headings() {
    let keys: Vec<_> = (1..=5)
        .map(|key| VirtualItemKey::new(key).unwrap())
        .collect();
    let sections = declarations();
    for selected in [&[0, 0, 4, 99][..], &[1][..]] {
        let items = KeyedVirtualItems::try_new(&keys, &item)
            .unwrap()
            .with_grid_sections(
                GridSections::try_new(&sections, keys.len(), Default::default()).unwrap(),
            )
            .unwrap()
            .with_selection(crate::VirtualSelection::multiple(selected, |_| ()));
        let widget =
            Widget::interactive_virtual_grid_content(1, 40.0, items, |_| (), style(320.0, 96.0))
                .with_id(GRID);
        let mut states = states(0.0);
        states
            .get_mut(&GRID)
            .unwrap()
            .as_vgrid_mut()
            .unwrap()
            .selected_item = Some(1);
        let tree = update(&widget, &states, (320.0, 96.0));
        let collection = &tree
            .nodes
            .iter()
            .find(|(id, _)| *id == access_node_id(GRID))
            .unwrap()
            .1;
        assert!(collection.is_multiselectable());
        assert_eq!(
            collection.active_descendant(),
            Some(virtual_grid_cell_id(GRID, keys[1]))
        );
        let cells: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::GridCell)
            .collect();
        assert_eq!(cells.len(), 2);
        for (index, key) in keys.iter().copied().take(2).enumerate() {
            let cell = &cells
                .iter()
                .find(|(id, _)| *id == virtual_grid_cell_id(GRID, key))
                .unwrap()
                .1;
            assert_eq!(cell.is_selected(), Some(selected.contains(&index)));
            assert_eq!(cell.row_index(), Some(index));
            assert_eq!(cell.column_index(), Some(0));
        }
        let heading = &tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::Heading)
            .unwrap()
            .1;
        assert_eq!(heading.is_selected(), None);
        assert!(!heading.supports_action(Action::Click));
        states
            .get_mut(&GRID)
            .unwrap()
            .as_vgrid_mut()
            .unwrap()
            .selected_item = Some(4);
        let tree = update(&widget, &states, (320.0, 96.0));
        let collection = &tree
            .nodes
            .iter()
            .find(|(id, _)| *id == access_node_id(GRID))
            .unwrap()
            .1;
        assert_eq!(
            collection.active_descendant(),
            None,
            "offscreen cells have no dangling reference"
        );
    }
}

#[test]
fn keyed_multi_disabled_cell_matches_its_descendant_and_is_not_active() {
    let keys = [
        VirtualItemKey::new(1).unwrap(),
        VirtualItemKey::new(2).unwrap(),
    ];
    let build = |index| item(index).map(|item| item.enabled(index != 0));
    let items = KeyedVirtualItems::try_new(&keys, &build)
        .unwrap()
        .with_selection(crate::VirtualSelection::multiple(&[0], |_| ()));
    let widget =
        Widget::interactive_virtual_grid_content(1, 40.0, items, |_| (), style(320.0, 96.0))
            .with_id(GRID);
    let mut states = states(0.0);
    states
        .get_mut(&GRID)
        .unwrap()
        .as_vgrid_mut()
        .unwrap()
        .selected_item = Some(0);
    let tree = update(&widget, &states, (320.0, 96.0));
    let cell = &tree
        .nodes
        .iter()
        .find(|(id, _)| *id == virtual_grid_cell_id(GRID, keys[0]))
        .unwrap()
        .1;
    assert!(cell.is_disabled());
    assert_eq!(
        cell.is_selected(),
        Some(true),
        "controlled selection is still exposed"
    );
    for child in cell.children() {
        let descendant = &tree.nodes.iter().find(|(id, _)| id == child).unwrap().1;
        assert!(descendant.is_disabled());
        assert!(!descendant.supports_action(Action::Click));
    }
    let collection = &tree
        .nodes
        .iter()
        .find(|(id, _)| *id == access_node_id(GRID))
        .unwrap()
        .1;
    assert_eq!(collection.active_descendant(), None);
}

#[test]
fn keyed_multi_cells_and_descendants_follow_live_scroll_offsets_without_relayout() {
    let keys: Vec<_> = (1..=3)
        .map(|key| VirtualItemKey::new(key).unwrap())
        .collect();
    let sections = declarations();
    let items = KeyedVirtualItems::try_new(&keys, &item)
        .unwrap()
        .with_grid_sections(
            GridSections::try_new(&sections, keys.len(), Default::default()).unwrap(),
        )
        .unwrap()
        .with_selection(crate::VirtualSelection::multiple(&[0, 1], |_| ()));
    let widget = Widget::ScrollView {
        id: OUTER,
        child: Box::new(
            Widget::interactive_virtual_grid_content(1, 40.0, items, |_| (), style(320.0, 160.0))
                .with_id(GRID),
        ),
        style: style(128.0, 64.0),
    };
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(320, 160),
        &RichTextRenderer::new(),
    );
    let retained_layout = *tree.layout(root).unwrap();
    let mut states = states(0.0);
    states
        .get_mut(&GRID)
        .unwrap()
        .as_vgrid_mut()
        .unwrap()
        .viewport_h = 160.0;
    states.insert(
        OUTER,
        WidgetState::Scroll(ScrollState {
            offset_y: 0.0,
            content_height: 160.0,
            viewport_h: 64.0,
        }),
    );
    let mut first_child_positions = Vec::new();
    for offset in [0.0, 40.0, 80.0] {
        states
            .get_mut(&OUTER)
            .unwrap()
            .as_scroll_mut()
            .unwrap()
            .offset_y = offset;
        let update = build_accessibility_update(
            &tree,
            &widget,
            root,
            AccessibilityInputs {
                input_states: &HashMap::new(),
                widget_states: &states,
                focused_widget_id: None,
                viewport: (320.0, 160.0),
                direction: LayoutDirection::Ltr,
            },
        );
        assert_eq!(tree.layout(root).unwrap(), &retained_layout);
        let collection = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == access_node_id(GRID))
            .unwrap()
            .1;
        assert_eq!(
            collection.bounds(),
            Some(Rect::new(0.0, 0.0, 320.0, 160.0)),
            "legacy collection bounds stay unchanged"
        );
        for (index, key) in keys.iter().copied().enumerate() {
            let top = 44.0 + index as f64 * 40.0 - offset as f64;
            let bottom = top + 32.0;
            let cell = update
                .nodes
                .iter()
                .find(|(id, _)| *id == virtual_grid_cell_id(GRID, key));
            if bottom <= 0.0 || top >= 64.0 {
                assert!(
                    cell.is_none(),
                    "fully clipped cell and its descendants are omitted"
                );
                continue;
            }
            let bounds = Rect::new(8.0, top.max(0.0), 128.0, bottom.min(64.0));
            let cell = &cell.unwrap().1;
            assert_eq!(cell.bounds(), Some(bounds));
            for child in cell.children() {
                let descendant = &update.nodes.iter().find(|(id, _)| id == child).unwrap().1;
                let child_bounds = descendant.bounds().unwrap();
                assert_eq!(
                    intersect_grid_header_rects(bounds, child_bounds),
                    child_bounds
                );
                if index == 0 {
                    first_child_positions.push(child_bounds.y0);
                }
            }
        }
    }
    assert_eq!(first_child_positions, [44.0, 4.0]);
}

#[test]
fn keyed_multi_live_cell_clip_preserves_floating_search_popup_bounds() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let build = |_| {
        Some(
            Widget::search_bar_with_suggestions(
                |_| (),
                None,
                None,
                None,
                "Search files",
                crate::SearchSuggestions::new(
                    &["Alpha", "Beta", "Gamma"],
                    crate::SearchMatcher::Fuzzy,
                    3,
                    Some(|_| ()),
                )
                .unwrap(),
                style(240.0, 40.0),
            )
            .with_id(91),
        )
    };
    let items = KeyedVirtualItems::try_new(&keys, &build)
        .unwrap()
        .with_selection(crate::VirtualSelection::multiple(&[0], |_| ()));
    let widget = Widget::ScrollView {
        id: OUTER,
        child: Box::new(
            Widget::interactive_virtual_grid_content(1, 56.0, items, |_| (), style(320.0, 160.0))
                .with_id(GRID),
        ),
        style: style(320.0, 64.0),
    };
    let mut path = vec![0];
    push_interactive_virtual_item_path(&mut path, keys[0]);
    let search_id = build(0).unwrap().resolved_id(&path).unwrap();
    let mut fonts = cosmic_text::FontSystem::new();
    let mut input = InputWidgetState::new(&mut fonts);
    input.set_text(&mut fonts, "a");
    let inputs = HashMap::from([(search_id, input)]);
    let mut states = states(0.0);
    states.insert(
        search_id,
        WidgetState::Search(crate::engine::widget_state::SearchState {
            hovered_option: None,
            dismissed: false,
        }),
    );
    states
        .get_mut(&GRID)
        .unwrap()
        .as_vgrid_mut()
        .unwrap()
        .viewport_h = 160.0;
    states.insert(
        OUTER,
        WidgetState::Scroll(ScrollState {
            offset_y: 0.0,
            content_height: 160.0,
            viewport_h: 64.0,
        }),
    );
    let mut tree = TaffyTree::new();
    let root = build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
    compute_layout_with_renderer(
        &mut tree,
        root,
        PhysicalSize::new(320, 160),
        &RichTextRenderer::new(),
    );
    let mut popup_tops = Vec::new();
    for offset in [0.0, 16.0, 80.0] {
        states
            .get_mut(&OUTER)
            .unwrap()
            .as_scroll_mut()
            .unwrap()
            .offset_y = offset;
        let update = build_accessibility_update(
            &tree,
            &widget,
            root,
            AccessibilityInputs {
                input_states: &inputs,
                widget_states: &states,
                focused_widget_id: Some(search_id),
                viewport: (320.0, 160.0),
                direction: LayoutDirection::Ltr,
            },
        );
        let popup = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::ListBox);
        if offset == 80.0 {
            assert!(popup.is_none(), "a fully clipped trigger has no popup");
            assert!(
                !update
                    .nodes
                    .iter()
                    .any(|(id, _)| *id == access_node_id(search_id))
            );
            continue;
        }
        let cell = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == virtual_grid_cell_id(GRID, keys[0]))
            .unwrap()
            .1;
        let cell_bounds = cell.bounds().unwrap();
        let combo = &update
            .nodes
            .iter()
            .find(|(id, _)| *id == access_node_id(search_id))
            .unwrap()
            .1;
        assert_eq!(
            intersect_grid_header_rects(cell_bounds, combo.bounds().unwrap()),
            combo.bounds().unwrap()
        );
        let popup = &popup.expect("focused search retains its floating popup").1;
        let bounds = popup.bounds().unwrap();
        assert!(
            bounds.y1 > 64.0,
            "popup extends beyond the containing scroll viewport"
        );
        assert!(bounds.y1 > cell_bounds.y1);
        popup_tops.push(bounds.y0);
        let options: Vec<_> = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::ListBoxOption)
            .collect();
        assert_eq!(options.len(), 3);
        for (_, option) in options {
            let option_bounds = option.bounds().unwrap();
            assert!(option_bounds.y1 > option_bounds.y0);
            assert_eq!(
                intersect_grid_header_rects(bounds, option_bounds),
                option_bounds
            );
            assert!(option.supports_action(Action::Click));
        }
        assert_eq!(update.focus, access_node_id(search_id));
    }
    assert_eq!(popup_tops[0] - popup_tops[1], 16.0);
}

#[test]
fn keyed_multi_cells_and_descendants_respect_an_outer_virtual_grid_cell_clip() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let sections = declarations();
    let selected = [0];
    let build = |_| {
        let items = KeyedVirtualItems::try_new(&keys, &item)
            .unwrap()
            .with_grid_sections(
                GridSections::try_new(&sections, keys.len(), Default::default()).unwrap(),
            )
            .unwrap()
            .with_selection(crate::VirtualSelection::multiple(&selected, |_| ()));
        Some(
            Widget::interactive_virtual_grid_content(1, 40.0, items, |_| (), style(320.0, 96.0))
                .with_id(GRID),
        )
    };
    let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
    let widget =
        Widget::interactive_virtual_grid_content(1, 80.0, items, |_| (), style(320.0, 96.0))
            .with_id(OUTER);
    let mut path = Vec::new();
    push_interactive_virtual_item_path(&mut path, keys[0]);
    let nested_id = build(0).unwrap().resolved_id(&path).unwrap();
    let mut states = states(0.0);
    let state = states.remove(&GRID).unwrap();
    states.insert(nested_id, state);
    states.insert(
        OUTER,
        WidgetState::VGrid(VirtualGridState {
            viewport_w: 320.0,
            viewport_h: 96.0,
            ..Default::default()
        }),
    );
    let update = update(&widget, &states, (320.0, 96.0));
    let cell = &update
        .nodes
        .iter()
        .find(|(id, _)| *id == virtual_grid_cell_id(nested_id, keys[0]))
        .unwrap()
        .1;
    let bounds = Rect::new(16.0, 48.0, 300.0, 76.0);
    assert_eq!(cell.bounds(), Some(bounds));
    for child in cell.children() {
        let descendant = &update.nodes.iter().find(|(id, _)| id == child).unwrap().1;
        let child_bounds = descendant.bounds().unwrap();
        assert_eq!(
            intersect_grid_header_rects(bounds, child_bounds),
            child_bounds
        );
    }
}

#[test]
fn grid_sections_accessibility_tracks_scrollview_clips_offsets_and_sibling_scope() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let sections = declarations();
    for offset in [0.0, 16.0, 32.0] {
        let widget = Widget::ScrollView {
            id: OUTER,
            child: Box::new(grid(&keys, &sections)),
            style: style(128.0, 16.0),
        };
        let mut states = states(0.0);
        states.insert(
            OUTER,
            WidgetState::Scroll(ScrollState {
                offset_y: offset,
                content_height: 96.0,
                viewport_h: 16.0,
            }),
        );
        let tree = update(&widget, &states, (320.0, 96.0));
        assert_heading(
            &tree,
            (offset < 32.0).then(|| Rect::new(8.0, 0.0, 128.0, 16.0)),
        );
        // This change is scoped to new headings, not existing collection nodes.
        let collection = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == access_node_id(GRID))
            .unwrap();
        assert_eq!(
            collection.1.bounds(),
            Some(Rect::new(0.0, 0.0, 320.0, 96.0))
        );
        let siblings = Widget::Column {
            children: vec![widget, grid(&keys, &sections).with_id(43)],
            style: Style {
                flex_direction: FlexDirection::Column,
                ..style(320.0, 112.0)
            },
        };
        let tree = update(&siblings, &states, (320.0, 112.0));
        assert_heading(
            &tree,
            (offset < 32.0).then(|| Rect::new(8.0, 0.0, 128.0, 16.0)),
        );
        let sibling = access_node_id(crate::widget::grid_section_id(43, keys[0]));
        assert_eq!(
            tree.nodes
                .iter()
                .find(|(id, _)| *id == sibling)
                .unwrap()
                .1
                .bounds(),
            Some(Rect::new(8.0, 16.0, 300.0, 48.0))
        );
    }
}

#[test]
fn grid_sections_accessibility_tracks_table_of_contents_document_clip() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let sections = declarations();
    let widget = Widget::table_of_contents("Contents", grid(&keys, &sections), style(320.0, 140.0))
        .with_id(OUTER);
    for offset in [16.0, 32.0] {
        let mut states = states(0.0);
        states.insert(
            OUTER,
            WidgetState::Scroll(ScrollState {
                offset_y: offset,
                content_height: 96.0,
                viewport_h: 64.0,
            }),
        );
        let tree = update(&widget, &states, (320.0, 140.0));
        let viewport_id = access_node_id(resolve_table_of_contents_viewport_id(OUTER));
        let viewport = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == viewport_id)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        assert!(viewport.y1 - viewport.y0 >= 16.0);
        assert_heading(
            &tree,
            (offset < 32.0).then(|| Rect::new(8.0, viewport.y0, 300.0, viewport.y0 + 16.0)),
        );
    }
}

#[test]
fn grid_sections_accessibility_clips_nested_headers_to_outer_virtual_cells() {
    let keys = [VirtualItemKey::new(1).unwrap()];
    let sections = declarations();
    let build = |_| Some(grid(&keys, &sections));
    let items = KeyedVirtualItems::try_new(&keys, &build).unwrap();
    let mut path = Vec::new();
    push_interactive_virtual_item_path(&mut path, keys[0]);
    let nested_id = grid(&keys, &sections).resolved_id(&path).unwrap();
    let mut list_states = states(0.0);
    let nested_state = list_states.remove(&GRID).unwrap();
    list_states.insert(nested_id, nested_state);
    list_states.insert(
        OUTER,
        WidgetState::VList(VirtualListState {
            viewport_h: 96.0,
            ..Default::default()
        }),
    );
    let list = Widget::interactive_virtual_list_content(16.0, items, |_| (), style(320.0, 96.0))
        .with_id(OUTER);
    assert_grid_heading(
        &update(&list, &list_states, (320.0, 96.0)),
        nested_id,
        Some(Rect::new(8.0, 0.0, 300.0, 16.0)),
    );
    let mut grid_states = states(0.0);
    let nested_state = grid_states.remove(&GRID).unwrap();
    grid_states.insert(nested_id, nested_state);
    grid_states.insert(
        OUTER,
        WidgetState::VGrid(VirtualGridState {
            viewport_w: 320.0,
            viewport_h: 96.0,
            ..Default::default()
        }),
    );
    let outer_grid =
        Widget::interactive_virtual_grid_content(1, 20.0, items, |_| (), style(320.0, 96.0))
            .with_id(OUTER);
    assert_grid_heading(
        &update(&outer_grid, &grid_states, (320.0, 96.0)),
        nested_id,
        Some(Rect::new(16.0, 4.0, 300.0, 16.0)),
    );
}
