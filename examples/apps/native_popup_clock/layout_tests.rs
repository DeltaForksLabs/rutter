use std::{cell::RefCell, collections::HashMap, rc::Rc};

use super::*;
use rutter::engine::widget_state::{ScrollState, WidgetState};
use rutter::layout::{build_taffy_tree, compute_layout};
use rutter::render::{
    RichTextRenderer, draw_widgets,
    hit_test::{HitResult, hit_test},
    text::{TextBufferCache, get_cached_font},
};
use skia_safe::{Point, Rect as SkRect, surfaces};
use winit::dpi::PhysicalSize;

#[test]
fn native_clock_surfaces_keep_real_controls_and_scroll_to_close_on_short_popups() {
    let fonts = Rc::new(RefCell::new(FontSystem::new()));
    let mut state = ClockCalendar::new(&mut fonts.borrow_mut());
    let panel = ClockCalendar::view(&mut state, SurfaceId::PRIMARY);
    assert!(matches!(
        panel,
        Widget::ButtonContent {
            on_press: Message::Toggle,
            ..
        }
    ));
    let mut tree = TaffyTree::new();
    let root = build_taffy_tree(&mut tree, &panel, fonts.clone(), &HashMap::new());
    // The 32px panel anchor is a platform surface constraint, not page spacing.
    compute_layout(
        &mut tree,
        root,
        PhysicalSize::new(32, 32),
        fonts.clone(),
        &RichTextRenderer::default(),
    );
    assert_eq!(
        tree.layout(root).unwrap().size,
        Size {
            width: 32.0,
            height: 32.0,
        }
    );
    assert!(matches!(
        hit_test(
            &panel,
            &tree,
            root,
            Point::new(16.0, 16.0),
            Point::default(),
            &HashMap::new()
        ),
        Some(HitResult::Message {
            msg: Message::Toggle,
            ..
        })
    ));
    drop(panel);

    for (width, height) in [
        (384, POPUP_HEIGHT),
        (800, POPUP_HEIGHT),
        (320, POPUP_HEIGHT),
        (320, 220),
        (800, 220),
    ] {
        let popup = ClockCalendar::view(&mut state, CLOCK_POPUP);
        let Widget::ScrollView { id, .. } = &popup else {
            panic!("popup document must scroll")
        };
        let mut tree = TaffyTree::new();
        let root = build_taffy_tree(&mut tree, &popup, fonts.clone(), &HashMap::new());
        compute_layout(
            &mut tree,
            root,
            PhysicalSize::new(width, height),
            fonts.clone(),
            &RichTextRenderer::default(),
        );
        let viewport = tree.layout(root).unwrap();
        let document_node = tree.children(root).unwrap()[0];
        let document = tree.layout(document_node).unwrap();
        let children = tree.children(document_node).unwrap();
        let clock = tree.layout(children[0]).unwrap();
        let calendar = tree.layout(children[1]).unwrap();
        let world = tree.layout(children[2]).unwrap();
        let close = tree.layout(children[3]).unwrap();
        assert_eq!(clock.size.height, 38.0);
        assert_eq!(calendar.size.height, 330.0);
        assert_eq!(close.size.height, 36.0);
        assert!(calendar.location.y - clock.location.y - clock.size.height >= spacing::SM - 1.0);
        assert!(world.location.y - calendar.location.y - calendar.size.height >= spacing::SM - 1.0);
        assert!(close.location.y - world.location.y - world.size.height >= spacing::SM - 1.0);
        if height >= POPUP_HEIGHT {
            let rows = tree.children(children[2]).unwrap()[2];
            let first_city = tree.children(rows).unwrap()[0];
            let first_clock = tree.children(first_city).unwrap()[1];
            assert!(
                absolute_rect(&tree, first_clock).bottom <= height as f32,
                "default city must be fully visible before scrolling"
            );
        }
        assert!(document.size.width <= viewport.size.width + 1.0);
        let mut scroll = ScrollState {
            offset_y: 0.0,
            content_height: document.size.height,
            viewport_h: viewport.size.height,
        };
        scroll.scroll_by(f32::MAX);
        if height < POPUP_HEIGHT {
            assert!(scroll.offset_y > 0.0);
        }
        let point = Point::new(
            document.location.x + close.location.x + close.size.width * 0.5,
            document.location.y + close.location.y + close.size.height * 0.5 - scroll.offset_y,
        );
        assert!(point.y > 0.0 && point.y < height as f32);
        assert!((point.y - (height as f32 - 30.0)).abs() <= 1.0);
        let states = HashMap::from([(*id, WidgetState::Scroll(scroll))]);
        assert!(matches!(
            hit_test(&popup, &tree, root, point, Point::default(), &states),
            Some(HitResult::Message {
                msg: Message::Close,
                ..
            })
        ));
    }
}

#[test]
fn three_city_rows_fit_before_the_popup_scrolls() {
    let fonts = Rc::new(RefCell::new(FontSystem::new()));
    let mut state = ClockModel::new(PopupDirection::Below);
    state
        .world_clocks
        .update(WorldClockAction::Remove(city_catalog::default_city()));
    for (count, next) in ["São Paulo", "Lisboa", "Rio de Janeiro", "Seattle", ""]
        .into_iter()
        .enumerate()
    {
        let height = state.preferred_popup_size().height();
        assert_eq!(height, [580, 620, 694, 768, 768][count]);
        for width in [320, 384, 800] {
            let popup = ClockCalendar::view(&mut state, CLOCK_POPUP);
            let mut tree = TaffyTree::new();
            let root = build_taffy_tree(&mut tree, &popup, fonts.clone(), &HashMap::new());
            compute_layout(
                &mut tree,
                root,
                PhysicalSize::new(width, height),
                fonts.clone(),
                &RichTextRenderer::default(),
            );
            let document = tree.children(root).unwrap()[0];
            let content_height = tree.layout(document).unwrap().size.height;
            let viewport_h = tree.layout(root).unwrap().size.height;
            assert_eq!(
                content_height > viewport_h,
                count == 4,
                "{} cities at width {width}: content {content_height}, viewport {viewport_h}",
                count,
            );
        }
        if let Some(&index) = city_catalog::search(next)
            .first()
            .filter(|_| !next.is_empty())
        {
            state.world_clocks.update(WorldClockAction::Choose(index));
            state.world_clocks.update(WorldClockAction::Add(index));
        }
    }
}

#[test]
fn city_controls_hit_their_laid_out_bodies_after_scrolling() {
    let fonts = Rc::new(RefCell::new(FontSystem::new()));
    let mut state = ClockModel::new(PopupDirection::Below);
    let candidate = city_catalog::city_names()
        .iter()
        .position(|name| *name == "Katmandu, Nepal")
        .unwrap();
    state
        .world_clocks
        .update(WorldClockAction::Choose(candidate));
    for width in [320, 800] {
        let popup = ClockCalendar::view(&mut state, CLOCK_POPUP);
        let mut tree = TaffyTree::new();
        let root = build_taffy_tree(&mut tree, &popup, fonts.clone(), &HashMap::new());
        compute_layout(
            &mut tree,
            root,
            PhysicalSize::new(width, 220),
            fonts.clone(),
            &RichTextRenderer::default(),
        );
        let doc = tree.children(root).unwrap()[0];
        let world = tree.children(doc).unwrap()[2];
        let world_children = tree.children(world).unwrap();
        let picker = tree.children(world_children[1]).unwrap();
        let row = tree.children(world_children[2]).unwrap()[0];
        let row_children = tree.children(row).unwrap();
        let remove = tree.children(row_children[0]).unwrap()[1];
        let combo = absolute_rect(&tree, picker[0]);
        let add = absolute_rect(&tree, picker[1]);
        let remove = absolute_rect(&tree, remove);
        let city_clock = absolute_rect(&tree, row_children[1]);
        assert!(combo.right + spacing::SM - 1.0 <= add.left);
        assert!((combo.bottom - add.bottom).abs() <= 1.0);
        assert_eq!(remove.width(), 32.0);
        assert_eq!(remove.height(), 32.0);
        assert!(remove.bottom <= city_clock.top);
        assert!(city_clock.width() >= 280.0);
        for (rect, expected) in [
            (combo, None),
            (add, Some(WorldClockAction::Add(candidate))),
            (
                remove,
                Some(WorldClockAction::Remove(city_catalog::default_city())),
            ),
        ] {
            let mut scroll = ScrollState {
                offset_y: 0.0,
                content_height: tree.layout(doc).unwrap().size.height,
                viewport_h: 220.0,
            };
            // The ComboBox label is above the body; click inside the editor.
            let target_y = rect.bottom - 16.0;
            scroll.scroll_by(target_y - 110.0);
            let point = Point::new(rect.center_x(), target_y - scroll.offset_y);
            let states = HashMap::from([(21, WidgetState::Scroll(scroll))]);
            let hit = hit_test(&popup, &tree, root, point, Point::default(), &states);
            match expected {
                None => assert!(matches!(hit, Some(HitResult::InputFocus { id: 22, .. }))),
                Some(action) => assert!(matches!(
                    hit, Some(HitResult::Message { msg: Message::WorldClock(actual), focus_id: Some(_) })
                        if actual == action
                )),
            }
        }
    }
}

#[test]
fn world_clock_date_and_offset_fit_and_paint_at_compact_width() {
    let mut clocks = WorldClocks::default();
    clocks.update(WorldClockAction::Remove(city_catalog::default_city()));
    let city = city_catalog::city_names()
        .iter()
        .position(|name| *name == "Katmandu, Nepal")
        .unwrap();
    clocks.refresh(
        chrono::DateTime::from_timestamp(1_704_146_400, 0).unwrap(),
        Instant::now(),
    );
    clocks.update(WorldClockAction::Choose(city));
    clocks.update(WorldClockAction::Add(city));
    let widget = clocks.view();
    let fonts = Rc::new(RefCell::new(FontSystem::new()));
    let mut tree = TaffyTree::new();
    let root = build_taffy_tree(&mut tree, &widget, fonts.clone(), &HashMap::new());
    compute_layout(
        &mut tree,
        root,
        PhysicalSize::new(296, 220),
        fonts.clone(),
        &RichTextRenderer::default(),
    );
    let rows = tree.children(root).unwrap()[2];
    let city = tree.children(rows).unwrap()[1];
    let city_children = tree.children(city).unwrap();
    let body = absolute_rect(&tree, city_children[1]);
    let trash = absolute_rect(&tree, tree.children(city_children[0]).unwrap()[1]);
    let mut cache = HashMap::new();
    let font = get_cached_font(&mut cache, "sans-serif", 13.0);
    let prefix_width = font.measure_str("03:45 · Ter, 02/01/2024 · ", None).0;
    let full_width = font
        .measure_str("03:45 · Ter, 02/01/2024 · UTC+05:45", None)
        .0;
    assert!(full_width <= body.width());

    for theme in [rutter::Theme::light(), rutter::Theme::dark()] {
        for scale in [1.0, 1.5, 2.0] {
            let size = ((296.0 * scale) as i32, (220.0 * scale) as i32);
            let mut surface = surfaces::raster_n32_premul(size).unwrap();
            surface.canvas().clear(theme.surface);
            surface.canvas().scale((scale, scale));
            draw_widgets(
                surface.canvas(),
                &tree,
                root,
                &widget,
                &mut fonts.borrow_mut(),
                &mut cosmic_text::SwashCache::new(),
                Point::new(-1.0, -1.0),
                None,
                &HashMap::new(),
                &HashMap::new(),
                &mut cache,
                &mut TextBufferCache::default(),
                true,
                &theme,
                scale,
            );
            let pixels = surface.peek_pixels().unwrap();
            // Probe the offset column beyond the date. Only the clock can paint here.
            let x = ((body.left + prefix_width + 8.0) * scale) as i32;
            let right = (body.right * scale) as i32;
            let ink = ((body.top * scale) as i32..(body.bottom * scale) as i32)
                .any(|y| (x..right).any(|x| pixels.get_color((x, y)) != theme.surface));
            assert!(ink, "UTC offset must paint at {scale}x");
            let icon_ink = ((trash.top * scale) as i32..(trash.bottom * scale) as i32).any(|y| {
                (((trash.left + 5.0) * scale) as i32..((trash.right - 5.0) * scale) as i32)
                    .any(|x| pixels.get_color((x, y)) != theme.surface)
            });
            assert!(icon_ink, "trash icon must paint at {scale}x");
        }
    }
}

fn absolute_rect(tree: &TaffyTree<rutter::layout::RutterContext>, node: NodeId) -> SkRect {
    let layout = tree.layout(node).unwrap();
    let mut rect = SkRect::from_xywh(
        layout.location.x,
        layout.location.y,
        layout.size.width,
        layout.size.height,
    );
    let mut parent = tree.parent(node);
    while let Some(node) = parent {
        let layout = tree.layout(node).unwrap();
        rect.offset((layout.location.x, layout.location.y));
        parent = tree.parent(node);
    }
    rect
}
