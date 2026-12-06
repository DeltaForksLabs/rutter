use skia_safe::{Color, surfaces};

use super::*;
use crate::DropdownMenuEntry;
use crate::render::select_overlay::collector::OverlayOwner;

struct NonClone;

fn viewport() -> (f32, f32) {
    (500.0, 400.0)
}

fn overlay<'a>(
    entries: &'a [DropdownMenuEntry<'a, NonClone>],
    state: DropdownMenuState,
) -> DropdownOverlay<'a> {
    DropdownOverlay {
        id: 42,
        direction: LayoutDirection::Ltr,
        entries: crate::widgets::dropdown_menu::display_entries(entries),
        anchor: SkiaRect::from_xywh(20.0, 20.0, 100.0, 32.0),
        visible_anchor: SkiaRect::from_xywh(20.0, 20.0, 100.0, 32.0),
        state,
        owner: OverlayOwner::default(),
    }
}

#[test]
fn submenu_label_clip_reserves_inline_icon_spacing_in_both_directions() {
    let row = SkiaRect::from_xywh(0.0, 0.0, 100.0, 32.0);

    assert_eq!(
        dropdown_entry_label_clip(row, LayoutDirection::Ltr, true),
        SkiaRect::from_ltrb(30.0, 0.0, 76.0, 32.0)
    );
    assert_eq!(
        dropdown_entry_label_clip(row, LayoutDirection::Rtl, true),
        SkiaRect::from_ltrb(24.0, 0.0, 70.0, 32.0)
    );
}

#[test]
fn root_and_submenu_are_independent_top_level_surfaces() {
    let entries = vec![DropdownMenuEntry::submenu(
        "More",
        vec![DropdownMenuEntry::item("Child", NonClone)],
    )];
    let mut state = DropdownMenuState::default();
    assert!(state.open_submenu(&entries, vec![0]));
    let overlay = overlay(&entries, state);

    let surfaces = overlay_surfaces(&overlay, viewport());

    assert_eq!(surfaces.len(), 2);
    assert_eq!(surfaces[0].level_path, Vec::<usize>::new());
    assert_eq!(surfaces[1].level_path, vec![0]);
    assert!(surfaces[1].rect.left >= surfaces[0].rect.right - 4.0);
}

#[test]
fn open_trigger_is_exempt_from_outside_dismissal() {
    let entries = vec![DropdownMenuEntry::item("Run", NonClone)];
    let mut state = DropdownMenuState::default();
    state.open_at_first(&entries);
    let overlay = overlay(&entries, state);

    let hit = hit_test_dropdown_menu_overlay(&[overlay], Point::new(40.0, 36.0), viewport());

    assert_eq!(hit, Some(DropdownMenuOverlayHit::Trigger { id: 42 }));
}

#[test]
fn clipped_trigger_exempts_only_its_visible_region() {
    let entries = vec![DropdownMenuEntry::item("Run", NonClone)];
    let mut state = DropdownMenuState::default();
    state.open_at_first(&entries);
    let mut overlay = overlay(&entries, state);
    overlay.visible_anchor = SkiaRect::from_xywh(20.0, 20.0, 40.0, 32.0);

    let hit = hit_test_dropdown_menu_overlay(&[overlay], Point::new(90.0, 36.0), viewport());

    assert_eq!(hit, Some(DropdownMenuOverlayHit::Dismiss { id: 42 }));
}

#[test]
fn disabled_entry_hit_preserves_path_and_kind() {
    let entries = vec![DropdownMenuEntry::<NonClone>::disabled_checkbox(
        "Locked", true,
    )];
    let mut state = DropdownMenuState::default();
    state.open_at_first(&entries);
    let overlay = overlay(&entries, state);
    let surfaces = overlay_surfaces(&overlay, viewport());
    let row = row_rect(&surfaces[0], &entries, 0).unwrap();

    let hit = hit_test_dropdown_menu_overlay(&[overlay], row.center(), viewport());

    assert_eq!(
        hit,
        Some(DropdownMenuOverlayHit::Entry {
            id: 42,
            path: vec![0],
            kind: DropdownMenuEntryKind::Checkbox,
            disabled: true,
        })
    );
}

#[test]
fn point_outside_surfaces_and_trigger_dismisses_menu() {
    let entries = vec![DropdownMenuEntry::item("Run", NonClone)];
    let mut state = DropdownMenuState::default();
    state.open_at_first(&entries);

    let hit = hit_test_dropdown_menu_overlay(
        &[overlay(&entries, state)],
        Point::new(480.0, 380.0),
        viewport(),
    );

    assert_eq!(hit, Some(DropdownMenuOverlayHit::Dismiss { id: 42 }));
}

#[test]
fn long_list_surface_is_a_scroll_target() {
    let entries = (0..20)
        .map(|_| DropdownMenuEntry::item("Entry", NonClone))
        .collect::<Vec<_>>();
    let mut state = DropdownMenuState::default();
    state.open_at_first(&entries);
    let overlay = overlay(&entries, state);
    let surface = &overlay_surfaces(&overlay, viewport())[0];

    let target = dropdown_menu_scroll_target_at(&[overlay], surface.rect.center(), viewport());

    let target = target.unwrap();
    assert_eq!(target.id, 42);
    assert_eq!(target.level, 0);
    assert_eq!(target.current_scroll, 0.0);
    assert!(target.max_scroll > 0.0);
}

#[test]
fn raster_draw_changes_pixels_inside_menu_surface() {
    let entries = vec![DropdownMenuEntry::item("Run", NonClone)];
    let mut state = DropdownMenuState::default();
    state.open_at_first(&entries);
    let overlay = overlay(&entries, state);
    let menu_rect = overlay_surfaces(&overlay, viewport())[0].rect;
    let mut surface = surfaces::raster_n32_premul((500, 400)).unwrap();
    surface.canvas().clear(Color::RED);
    let mut fonts = HashMap::new();

    draw_collected_overlays(
        surface.canvas(),
        &[overlay],
        viewport(),
        Point::new(0.0, 0.0),
        true,
        &mut fonts,
        &Theme::light(),
        &mut ImageRenderCache::default(),
        1.0,
    );

    let point = (menu_rect.left as i32 + 2, menu_rect.top as i32 + 2);
    assert_ne!(surface.peek_pixels().unwrap().get_color(point), Color::RED);
}

#[test]
fn mixed_direction_dropdown_owners_share_popup_paint_hit_and_accessibility_bounds() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update_with_native};
    use crate::layout::{build_taffy_tree_with_direction, compute_layout};
    use crate::render::RichTextResources;
    use std::{cell::RefCell, rc::Rc};
    use taffy::prelude::{AlignItems, Size, Style};
    use winit::dpi::PhysicalSize;

    let dropdown = |id, direction| {
        Widget::dropdown_menu(
            "Actions",
            vec![DropdownMenuEntry::submenu(
                "More",
                vec![DropdownMenuEntry::item("Leaf", ())],
            )],
            Style {
                size: Size::from_lengths(100.0, 36.0),
                ..Style::default()
            },
        )
        .with_id(id)
        .with_direction(direction)
    };
    let widget = Widget::Column {
        children: vec![
            dropdown(1, LayoutDirection::Rtl),
            Widget::Spacer {
                style: Style {
                    size: Size::from_lengths(1.0, 96.0),
                    ..Style::default()
                },
            },
            dropdown(2, LayoutDirection::Ltr).with_direction(LayoutDirection::Rtl),
        ],
        style: Style {
            size: Size::from_lengths(800.0, 280.0),
            align_items: Some(AlignItems::Center),
            ..Style::default()
        },
    };
    let mut menu_state = DropdownMenuState::default();
    menu_state.expand_submenu(vec![0], Some(0));
    let states = HashMap::from([
        (1, WidgetState::DropdownMenu(menu_state.clone())),
        (2, WidgetState::DropdownMenu(menu_state)),
    ]);
    let mut taffy = TaffyTree::new();
    let fonts = Rc::new(RefCell::new(cosmic_text::FontSystem::new()));
    let root = build_taffy_tree_with_direction(
        &mut taffy,
        &widget,
        fonts.clone(),
        &states,
        LayoutDirection::Ltr,
    );
    let viewport = (800.0, 280.0);
    let mut cache = ImageRenderCache::default();
    compute_layout(
        &mut taffy,
        root,
        PhysicalSize::new(800, 280),
        fonts,
        cache.rich_text_renderer(),
    );
    let resources = RichTextResources::new(Some(cache.rich_text_renderer()));
    let overlays = collect_open_dropdown_overlays_with_resources(
        &widget, &taffy, root, &states, viewport, &resources,
    );
    let update = build_accessibility_update_with_native(
        &taffy,
        &widget,
        root,
        AccessibilityInputs {
            input_states: &HashMap::new(),
            widget_states: &states,
            focused_widget_id: None,
            viewport,
            direction: LayoutDirection::Ltr,
        },
        None,
        Some(resources.renderer()),
    );
    let mut raster = surfaces::raster_n32_premul((800, 280)).unwrap();
    raster.canvas().clear(Color::MAGENTA);
    draw_collected_overlays(
        raster.canvas(),
        &overlays,
        viewport,
        Point::new(-1.0, -1.0),
        false,
        &mut HashMap::new(),
        &Theme::light(),
        &mut cache,
        1.0,
    );
    let pixels = raster.peek_pixels().unwrap();
    for (id, direction) in [(1, LayoutDirection::Rtl), (2, LayoutDirection::Ltr)] {
        let menu = overlays.iter().find(|menu| menu.id == id).unwrap();
        let panels = overlay_surfaces(menu, viewport);
        assert_eq!(panels.len(), 2);
        let (root, child) = (panels[0].rect, panels[1].rect);
        if direction == LayoutDirection::Rtl {
            assert_eq!(root.right, menu.anchor.right);
            assert!(child.center_x() < root.center_x());
        } else {
            assert_eq!(root.left, menu.anchor.left);
            assert!(child.center_x() > root.center_x());
        }
        let leaf = row_rect(
            &panels[1],
            entries_at_level(&menu.entries, &[0]).unwrap(),
            0,
        )
        .unwrap();
        let point = leaf.center();
        assert_ne!(
            pixels.get_color((point.x as i32, point.y as i32)),
            Color::MAGENTA
        );
        assert!(matches!(
            hit_test_dropdown_menu_overlay(&overlays, point, viewport),
            Some(DropdownMenuOverlayHit::Entry { id: hit_id, path, .. })
                if hit_id == id && path == [0, 0]
        ));
        let leaf_id = crate::widget::resolve_dropdown_item_id(id, &[0, 0]);
        let (_, leaf_node) = update.nodes.iter().find(|(id, _)| id.0 == leaf_id).unwrap();
        let bounds = leaf_node.bounds().unwrap();
        assert_eq!(bounds.x0, f64::from(leaf.left));
        assert_eq!(bounds.x1, f64::from(leaf.right));
        assert_eq!(
            leaf_node.text_direction(),
            Some(match direction {
                LayoutDirection::Ltr => accesskit::TextDirection::LeftToRight,
                LayoutDirection::Rtl => accesskit::TextDirection::RightToLeft,
            })
        );
    }
}

#[test]
fn menu_popup_text_matches_shaped_reference_instead_of_missing_glyph_boxes() {
    use skia_safe::{FontMgr, FontStyle};
    let manager = FontMgr::new();
    let latin_only = manager
        .family_names()
        .filter_map(|family| manager.match_family_style(&family, FontStyle::normal()))
        .find(|face| {
            face.unichar_to_glyph('A' as i32) != 0 && face.unichar_to_glyph('إ' as i32) == 0
        })
        .expect("menu fallback regression requires a Latin font without Arabic coverage");
    assert_eq!(latin_only.unichar_to_glyph('إ' as i32), 0);
    const LABEL: &str = "Show grid / إظهار الشبكة";
    let entries =
        vec![DropdownMenuEntry::checkbox(LABEL, true, NonClone).with_shortcut("Ctrl+G / شبكة")];
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for width in [320.0, 800.0] {
            for scale in [1.0, 1.5, 2.0] {
                for theme in [Theme::light(), Theme::dark()] {
                    for native in [false, true] {
                        let viewport = (width, 120.0);
                        let mut state = DropdownMenuState::default();
                        state.open_at_index(None);
                        let mut menu = overlay(&entries, state);
                        menu.direction = direction;
                        let panels = overlay_surfaces(&menu, viewport);
                        let row = row_rect(&panels[0], &entries, 0).unwrap();
                        let mut fonts = HashMap::from([(
                            ("sans-serif".to_owned(), theme.font_body.to_bits()),
                            Font::new(latin_only.clone(), theme.font_body),
                        )]);
                        let mut cache = ImageRenderCache::default();
                        let renderer_constructions =
                            crate::render::RichTextRenderer::construction_count();
                        let mut actual = surfaces::raster_n32_premul((
                            (width * scale) as i32,
                            (120.0 * scale) as i32,
                        ))
                        .unwrap();
                        actual.canvas().clear(theme.surface);
                        actual.canvas().scale((scale, scale));
                        if native {
                            draw_native_dropdown(
                                actual.canvas(),
                                &[menu],
                                42,
                                viewport,
                                Point::new(-1.0, -1.0),
                                &mut fonts,
                                &theme,
                                Some(&panels),
                                &mut cache,
                                scale,
                            );
                        } else {
                            draw_collected_overlays(
                                actual.canvas(),
                                &[menu],
                                viewport,
                                Point::new(-1.0, -1.0),
                                false,
                                &mut fonts,
                                &theme,
                                &mut cache,
                                scale,
                            );
                        }
                        assert_eq!(
                            crate::render::RichTextRenderer::construction_count(),
                            renderer_constructions,
                            "menu rows must reuse the retained renderer, not rediscover fonts per row"
                        );
                        let columns = MenuColumns::measure_shaped(
                            &entries,
                            cache.rich_text_renderer(),
                            theme.font_body,
                            direction,
                        );
                        let (command, shortcut) = columns.clips(row, direction, false);
                        let mut expected = surfaces::raster_n32_premul((
                            (width * scale) as i32,
                            (120.0 * scale) as i32,
                        ))
                        .unwrap();
                        expected.canvas().clear(theme.surface);
                        expected.canvas().scale((scale, scale));
                        for (text, bounds, color, align) in [
                            (
                                LABEL,
                                command,
                                theme.on_surface,
                                skia_safe::textlayout::TextAlign::Start,
                            ),
                            (
                                "Ctrl+G / شبكة",
                                shortcut.unwrap(),
                                Theme::alpha(theme.on_surface, 160),
                                skia_safe::textlayout::TextAlign::End,
                            ),
                        ] {
                            paint_shaped_menu_reference(
                                expected.canvas(),
                                text,
                                bounds,
                                theme.font_body,
                                color,
                                direction,
                                align,
                            );
                            let actual_pixels = actual.peek_pixels().unwrap();
                            let expected_pixels = expected.peek_pixels().unwrap();
                            let mut ink = 0;
                            for y in (bounds.top * scale).ceil() as i32
                                ..(bounds.bottom * scale).floor() as i32
                            {
                                for x in (bounds.left * scale).ceil() as i32
                                    ..(bounds.right * scale).floor() as i32
                                {
                                    let pixel = expected_pixels.get_color((x, y));
                                    ink += usize::from(pixel != theme.surface);
                                    assert_eq!(
                                        actual_pixels.get_color((x, y)),
                                        pixel,
                                        "menu text must match shaped fallback (native={native}, direction={direction:?}, width={width}, scale={scale}, text={text}, x={x}, y={y})"
                                    );
                                }
                            }
                            assert!(
                                ink > 0,
                                "reference text must paint, not pass on an empty crop"
                            );
                        }
                    }
                }
            }
        }
    }
}

fn paint_shaped_menu_reference(
    canvas: &Canvas,
    text: &str,
    bounds: SkiaRect,
    font_size: f32,
    color: Color,
    direction: LayoutDirection,
    align: skia_safe::textlayout::TextAlign,
) {
    use skia_safe::textlayout::{
        FontCollection, ParagraphBuilder, ParagraphStyle, TextDirection, TextStyle,
    };
    let mut collection = FontCollection::new();
    collection.set_default_font_manager(skia_safe::FontMgr::new(), Some("sans-serif"));
    let mut text_style = TextStyle::new();
    text_style
        .set_font_families(&["sans-serif"])
        .set_font_size(font_size)
        .set_color(color);
    let mut style = ParagraphStyle::new();
    style
        .set_text_style(&text_style)
        .set_max_lines(1)
        .set_ellipsis("…")
        .set_text_align(align)
        .set_text_direction(if direction == LayoutDirection::Ltr {
            TextDirection::LTR
        } else {
            TextDirection::RTL
        });
    let mut paragraph = ParagraphBuilder::new(&style, collection)
        .add_text(text)
        .build();
    paragraph.layout(bounds.width());
    assert_eq!(
        paragraph.unresolved_glyphs(),
        Some(0),
        "install an Arabic fallback font to exercise this regression without .notdef glyphs"
    );
    assert_eq!(paragraph.line_number(), 1);
    canvas.save();
    canvas.clip_rect(bounds, None, false);
    paragraph.paint(
        canvas,
        (
            bounds.left,
            bounds.top + ((bounds.height() - paragraph.height()) / 2.0).max(0.0),
        ),
    );
    canvas.restore();
}

#[test]
fn menubar_popup_icons_and_selection_marks_use_separate_mirrored_columns_in_overlay_and_native_paint()
 {
    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path fill="#ff0000" d="M0 0h16v16H0z"/></svg>"##;
    let entries = vec![
        DropdownMenuEntry::checkbox("Localized grid / إظهار الشبكة", true, NonClone)
            .with_svg_icon(SVG)
            .with_shortcut("Ctrl+G"),
        DropdownMenuEntry::disabled_radio("Disabled density", true).with_svg_icon(SVG),
        DropdownMenuEntry::submenu("Nested", vec![DropdownMenuEntry::item("Child", NonClone)])
            .with_svg_icon(SVG),
    ];
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for width in [320.0, 800.0] {
            for scale in [1.0, 1.5, 2.0] {
                for theme in [Theme::light(), Theme::dark()] {
                    for native in [false, true] {
                        let viewport = (width, 120.0);
                        let mut state = DropdownMenuState::default();
                        state.open_at_index(None);
                        let mut menu = overlay(&entries, state);
                        menu.direction = direction;
                        let surfaces = overlay_surfaces(&menu, viewport);
                        let row = row_rect(&surfaces[0], &entries, 0).unwrap();
                        let panel = surfaces[0].rect;
                        let mut output = surfaces::raster_n32_premul((
                            (width * scale) as i32,
                            (120.0 * scale) as i32,
                        ))
                        .unwrap();
                        let canvas = output.canvas();
                        canvas.clear(Color::MAGENTA);
                        canvas.scale((scale, scale));
                        let mut fonts = HashMap::new();
                        let mut cache = ImageRenderCache::default();
                        if native {
                            draw_native_dropdown(
                                canvas,
                                &[menu],
                                42,
                                viewport,
                                Point::new(-1.0, -1.0),
                                &mut fonts,
                                &theme,
                                Some(&surfaces),
                                &mut cache,
                                scale,
                            );
                        } else {
                            draw_collected_overlays(
                                canvas,
                                &[menu],
                                viewport,
                                Point::new(-1.0, -1.0),
                                false,
                                &mut fonts,
                                &theme,
                                &mut cache,
                                scale,
                            );
                        }
                        let pixels = output.peek_pixels().unwrap();
                        let icon_x = if direction == LayoutDirection::Ltr {
                            row.left + 39.0
                        } else {
                            row.right - 39.0
                        };
                        assert_eq!(
                            pixels.get_color((
                                (icon_x * scale) as i32,
                                (row.center_y() * scale) as i32
                            )),
                            Color::RED
                        );
                        let mark_x = if direction == LayoutDirection::Ltr {
                            row.left + 15.0
                        } else {
                            row.right - 15.0
                        };
                        let mark_ink = (((mark_x - 6.0) * scale) as i32
                            ..((mark_x + 6.0) * scale) as i32)
                            .any(|x| {
                                (((row.center_y() - 6.0) * scale) as i32
                                    ..((row.center_y() + 6.0) * scale) as i32)
                                    .any(|y| pixels.get_color((x, y)) != theme.surface)
                            });
                        assert!(mark_ink, "SVG must not replace the checkbox mark");
                        let columns = MenuColumns::measure_shaped(
                            &entries,
                            cache.rich_text_renderer(),
                            theme.font_body,
                            direction,
                        );
                        let (command, _) = columns.clips(row, direction, false);
                        let text_ink = ((command.left * scale) as i32
                            ..(command.right * scale) as i32)
                            .any(|x| {
                                ((row.top * scale) as i32
                                    ..(row.bottom.min(panel.bottom) * scale) as i32)
                                    .any(|y| pixels.get_color((x, y)) != theme.surface)
                            });
                        assert!(
                            text_ink,
                            "localized command must paint beside icon and mark"
                        );
                        assert_eq!(pixels.get_color((0, 0)), Color::MAGENTA);
                        assert_eq!(
                            pixels.get_color((
                                (width * scale) as i32 - 1,
                                (120.0 * scale) as i32 - 1
                            )),
                            Color::MAGENTA
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn checkbox_and_radio_marks_survive_shared_menu_row_rendering() {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for theme in [Theme::light(), Theme::dark()] {
            let entries = [
                DropdownMenuEntry::checkbox("Checked", true, NonClone),
                DropdownMenuEntry::checkbox("Unchecked", false, NonClone),
                DropdownMenuEntry::radio("Selected", true, NonClone),
                DropdownMenuEntry::radio("Unselected", false, NonClone),
            ];
            let mut state = DropdownMenuState::default();
            state.open_at_index(None);
            let mut menu = overlay(&entries, state);
            menu.direction = direction;
            let panel = &overlay_surfaces(&menu, viewport())[0];
            let mut output = surfaces::raster_n32_premul((500, 400)).unwrap();
            draw_collected_overlays(
                output.canvas(),
                &[menu],
                viewport(),
                Point::new(-1.0, -1.0),
                true,
                &mut HashMap::new(),
                &theme,
                &mut ImageRenderCache::default(),
                1.0,
            );
            let pixels = output.peek_pixels().unwrap();
            let mut ink_counts = Vec::new();
            for index in 0..entries.len() {
                let row = row_rect(panel, &entries, index).unwrap();
                let x = match direction {
                    LayoutDirection::Ltr => row.left + 15.0,
                    LayoutDirection::Rtl => row.right - 15.0,
                };
                let mut count = 0;
                for y in (row.center_y() - 7.0) as i32..(row.center_y() + 7.0) as i32 {
                    for x in (x - 7.0) as i32..(x + 7.0) as i32 {
                        count += usize::from(pixels.get_color((x, y)) != theme.surface);
                    }
                }
                ink_counts.push(count);
            }
            assert!(ink_counts[0] > 0, "checked item must paint its tick");
            assert_eq!(
                ink_counts[1], 0,
                "unchecked item must leave its mark gutter empty"
            );
            assert!(ink_counts[3] > 0, "unselected radio must paint its outline");
            assert!(
                ink_counts[2] > ink_counts[3],
                "selected radio must also paint its center"
            );
        }
    }
}

#[test]
fn covered_menu_hides_retained_active_entry() {
    let idle = dropdown_entry_pixel(false, true);
    let highlighted = dropdown_entry_pixel(true, true);
    let masked = dropdown_entry_pixel(true, false);

    assert_ne!(highlighted, idle);
    assert_eq!(masked, idle);
}

fn dropdown_entry_pixel(active: bool, shows_interaction_effects: bool) -> Color {
    let entries = vec![DropdownMenuEntry::item("Run", NonClone)];
    let mut state = DropdownMenuState::default();
    state.open_at_index(active.then_some(0));
    let overlay = overlay(&entries, state);
    let row = row_rect(&overlay_surfaces(&overlay, viewport())[0], &entries, 0).unwrap();
    let mut surface = surfaces::raster_n32_premul((500, 400)).unwrap();
    draw_collected_overlays(
        surface.canvas(),
        &[overlay],
        viewport(),
        Point::new(-10.0, -10.0),
        shows_interaction_effects,
        &mut HashMap::new(),
        &Theme::light(),
        &mut ImageRenderCache::default(),
        1.0,
    );
    surface
        .peek_pixels()
        .unwrap()
        .get_color((row.left as i32 + 5, row.center_y() as i32))
}
