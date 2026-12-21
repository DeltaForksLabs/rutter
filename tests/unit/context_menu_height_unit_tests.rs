use super::*;
use crate::Theme;
use crate::engine::widget_state::ContextMenuState;
use crate::render::hit_test::{
    ContextMenuOverlayHit, hit_test_context_menu_overlay_with_direction,
};
use crate::widgets::dropdown_menu::{resolve_native_menu_surfaces, row_rect};
use taffy::prelude::Style;

const ID: u64 = 42;
const ROWS: usize = 14;
const CONTENT_HEIGHT: f32 = 460.0;
const TALL_OPTIONS: ContextMenuOptions = ContextMenuOptions { max_height: 480.0 };

fn commands() -> Vec<ContextMenuEntry<'static, usize>> {
    (0..ROWS)
        .map(|index| {
            let label = if index == ROWS - 1 {
                "Último comando da pasta selecionada"
            } else {
                "Command"
            };
            ContextMenuEntry::item(label, index)
        })
        .collect()
}

fn font(size: f32) -> Font {
    crate::render::get_cached_font(&mut HashMap::new(), "sans-serif", size)
}

fn owner<'a>(
    entries: &'a [ContextMenuEntry<'a, usize>],
    options: Option<ContextMenuOptions>,
) -> Widget<'a, usize> {
    let child = Widget::Spacer {
        style: Style::default(),
    };
    match options {
        Some(options) => Widget::context_menu_with(child, entries, options, Style::default()),
        None => Widget::context_menu(child, entries, Style::default()),
    }
    .with_id(ID)
}

fn open_at(x: f32, y: f32) -> ContextMenuState {
    let mut state = ContextMenuState::default();
    state.open_at(x, y);
    state
}

#[test]
fn context_menu_height_keeps_the_default_and_normalizes_custom_limits() {
    let entries = commands();
    let state = open_at(40.0, 30.0);
    let states = HashMap::from([(ID, WidgetState::ContextMenu(state))]);
    let font = font(16.0);
    for (limit, expected) in [
        (None, 320.0),
        (Some(480.0), CONTENT_HEIGHT),
        (Some(200.0), 200.0),
        (Some(1.0), 44.0),
        (Some(0.0), 320.0),
        (Some(-20.0), 320.0),
        (Some(f32::INFINITY), 320.0),
        (Some(f32::NAN), 320.0),
    ] {
        let widget = owner(
            &entries,
            limit.map(|max_height| ContextMenuOptions { max_height }),
        );
        let menus = collect_open_context_menus(&widget, &states, LayoutDirection::Ltr);
        let overlay = context_surfaces(&menus[0], (800.0, 600.0), &font);
        let native = native_context_surfaces(&menus[0], &font);
        for panel in [&overlay[0], &native[0]] {
            assert_eq!(panel.rect.height(), expected);
            assert_eq!(panel.content_height, CONTENT_HEIGHT);
            assert_eq!(panel.max_scroll, CONTENT_HEIGHT - expected);
        }
    }
}

#[test]
fn context_menu_height_repositions_and_keeps_the_last_row_reachable() {
    let entries = commands();
    let widget = owner(&entries, Some(TALL_OPTIONS));
    let font = font(16.0);
    for (viewport, expected_height) in [((800.0, 600.0), CONTENT_HEIGHT), ((320.0, 220.0), 204.0)] {
        let state = open_at(viewport.0 - 10.0, viewport.1 - 10.0);
        let states = HashMap::from([(ID, WidgetState::ContextMenu(state.clone()))]);
        let menus = collect_open_context_menus(&widget, &states, LayoutDirection::Rtl);
        let panels = context_surfaces(&menus[0], viewport, &font);
        let root = &panels[0];
        assert_eq!(root.rect.height(), expected_height);
        assert_eq!(root.rect.bottom, viewport.1 - 8.0);
        assert!(root.rect.left >= 8.0);
        let (_, wheel) = context_cursor_targets(&menus, root.rect.center(), viewport, &font);
        let wheel = wheel.unwrap();
        assert_eq!(wheel.max_scroll, CONTENT_HEIGHT - expected_height);
        for keyboard in [false, true] {
            let mut state = state.clone();
            if keyboard {
                state.navigation.activate_path(vec![ROWS - 1]);
            } else {
                state
                    .navigation
                    .scroll_level(wheel.level, CONTENT_HEIGHT, wheel.max_scroll);
            }
            let states = HashMap::from([(ID, WidgetState::ContextMenu(state.clone()))]);
            let menus = collect_open_context_menus(&widget, &states, LayoutDirection::Rtl);
            let panels = context_surfaces(&menus[0], viewport, &font);
            let last = row_rect(&panels[0], &entries, ROWS - 1).unwrap();
            assert_eq!(panels[0].scroll_y, wheel.max_scroll);
            assert!(panels[0].rect.contains(last));
            assert!(matches!(
                hit_test_context_menu_overlay_with_direction(
                    &widget, last.center(), viewport, &states, &font, LayoutDirection::Rtl,
                ),
                Some(ContextMenuOverlayHit::Item { id: ID, msg }) if msg == ROWS - 1
            ));
        }
    }
}

#[test]
fn context_menu_height_survives_a_smaller_native_configure_for_each_level() {
    let mut entries = commands();
    entries[0] = ContextMenuEntry::submenu("More", commands());
    let widget = owner(&entries, Some(TALL_OPTIONS));
    let font = font(16.0);
    let mut state = open_at(30.0, 30.0);
    state.navigation.expand_submenu(vec![0], Some(ROWS - 1));
    let states = HashMap::from([(ID, WidgetState::ContextMenu(state))]);
    let menus = collect_open_context_menus(&widget, &states, LayoutDirection::Ltr);
    let menu = &menus[0];
    let overlay = context_surfaces(menu, (800.0, 600.0), &font);
    let requested = native_context_surfaces(menu, &font);
    for panels in [&overlay, &requested] {
        assert_eq!(panels.len(), 2);
        assert!(
            panels
                .iter()
                .all(|panel| panel.rect.height() == CONTENT_HEIGHT && panel.max_scroll == 0.0)
        );
    }
    let bounds = Rect::from_xywh(-10.0, -20.0, 640.0, 210.0);
    let resolved =
        resolve_native_menu_surfaces(&requested, menu.entries, &menu.state, menu.anchor, bounds)
            .unwrap();
    for panel in &resolved {
        assert!(bounds.contains(panel.rect));
        assert_eq!(panel.rect.height(), 210.0);
        assert_eq!(panel.max_scroll, 250.0);
    }
    let child_entries = entries_at_level(&entries, &[0]).unwrap();
    let last = row_rect(&resolved[1], child_entries, ROWS - 1).unwrap();
    assert_eq!(resolved[1].scroll_y, 250.0);
    assert!(resolved[1].rect.contains(last));
    assert_eq!(
        point_to_entry(&resolved[1], child_entries, last.center()),
        Some(ROWS - 1)
    );
}

#[test]
fn context_menu_height_paints_last_label_inside_the_expanded_panel() {
    let entries = commands();
    let widget = owner(&entries, Some(TALL_OPTIONS));
    let states = HashMap::from([(ID, WidgetState::ContextMenu(open_at(20.0, 20.0)))]);
    let menus = collect_open_context_menus(&widget, &states, LayoutDirection::Ltr);
    let menu = &menus[0];
    for (theme, width) in [(Theme::light(), 320.0), (Theme::dark(), 800.0)] {
        let font = font(theme.font_body);
        let viewport = (width, 600.0);
        let panel = &context_surfaces(menu, viewport, &font)[0];
        let row = row_rect(panel, &entries, ROWS - 1).unwrap();
        for scale in [1.0, 1.5, 2.0] {
            let pixel = |logical: f32| (logical * scale).round() as i32;
            let mut surface =
                skia_safe::surfaces::raster_n32_premul((pixel(width), pixel(600.0))).unwrap();
            surface.canvas().clear(skia_safe::Color::TRANSPARENT);
            surface.canvas().scale((scale, scale));
            crate::render::dropdown_menu_overlay::draw_context_menu(
                surface.canvas(),
                menu,
                viewport,
                Point::new(-1.0, -1.0),
                &font,
                &mut crate::render::ImageRenderCache::default(),
                &theme,
                scale,
            );
            let pixels = surface.peek_pixels().unwrap();
            let background = pixels.get_color((pixel(row.left + 8.0), pixel(row.center_y())));
            assert_ne!(background, skia_safe::Color::TRANSPARENT);
            assert!((pixel(row.top + 5.0)..pixel(row.bottom - 5.0)).any(|y| {
                (pixel(row.left + 32.0)..pixel(row.right - 16.0))
                    .any(|x| pixels.get_color((x, y)) != background)
            }));
            let outside = (pixel(row.center_x()), pixel(panel.rect.bottom + 2.0));
            assert_eq!(pixels.get_color(outside), skia_safe::Color::TRANSPARENT);
        }
    }
}
