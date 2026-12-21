// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::ops::Range;

use skia_safe::{Surface, surfaces};

use super::*;
use crate::input_limits::{InputKind, InputLimits};

fn raster(size: (f32, f32), scale: f32) -> Surface {
    let mut surface =
        surfaces::raster_n32_premul(((size.0 * scale) as i32, (size.1 * scale) as i32)).unwrap();
    surface.canvas().clear(SkiaColor::TRANSPARENT);
    surface.canvas().scale((scale, scale));
    surface
}

fn changed_ink(
    painted: &mut Surface,
    reference: &mut Surface,
    scale: f32,
    rows: Option<Range<f32>>,
) -> SkiaRect {
    let pixels = painted.peek_pixels().unwrap();
    let base = reference.peek_pixels().unwrap();
    let mut bounds = SkiaRect::default();
    let (start, end) = rows.map_or((0, pixels.height()), |rows| {
        ((rows.start * scale) as i32, (rows.end * scale) as i32)
    });
    for y in start..end {
        for x in 0..pixels.width() {
            if pixels.get_color((x, y)) != base.get_color((x, y)) {
                bounds.join(SkiaRect::from_xywh(
                    x as f32 / scale,
                    y as f32 / scale,
                    1.0 / scale,
                    1.0 / scale,
                ));
            }
        }
    }
    assert!(
        !bounds.is_empty(),
        "no ink at {scale}x in rows {start}..{end}"
    );
    bounds
}

fn assert_same_logical_ink(reference: SkiaRect, actual: SkiaRect, scale: f32) {
    // Hinting and device-pixel rounding can change ink by a small amount.
    let near = |a: f32, b: f32| (a - b).abs() <= 2.0;
    assert!(
        near(reference.left, actual.left)
            && near(reference.top, actual.top)
            && near(reference.right, actual.right)
            && near(reference.bottom, actual.bottom),
        "logical ink moved/resized at {scale}x: {reference:?} -> {actual:?}"
    );
}

#[test]
fn hidpi_input_ink_stays_with_the_caret_and_selection() {
    let mut fonts = FontSystem::new();
    let mut input =
        InputWidgetState::new_with_limits(&mut fonts, InputLimits::for_kind(InputKind::TextInput));
    input.try_insert_text(&mut fonts, "jkqypgj").unwrap();
    let mut swash = SwashCache::new();
    let mut text_cache = TextBufferCache::default();
    let paragraph_renderer = RichTextRenderer::default();
    let mut selected_state =
        InputWidgetState::new_with_limits(&mut fonts, InputLimits::for_kind(InputKind::TextInput));
    selected_state.set_text(&mut fonts, "jkqypgj");
    selected_state.select_all(&mut fonts);

    for theme in [Theme::light(), Theme::dark()] {
        let mut reference = None;
        for scale in [1.0, 1.5, 2.0] {
            let mut paint_input = |input_state, cursor_visible| {
                let mut surface = raster((320.0, 146.0), scale);
                let canvas = surface.canvas();
                canvas.translate((30.0, 46.0));
                draw_text_input(TextInputRenderInput {
                    canvas,
                    paragraph_renderer: &paragraph_renderer,
                    fs: &mut fonts,
                    swash: &mut swash,
                    font_cache: &mut HashMap::new(),
                    text_cache: &mut text_cache,
                    theme: &theme,
                    scale,
                    size: (220.0, 68.0),
                    is_focused: true,
                    label: "",
                    placeholder: "",
                    state: InputState::Focused,
                    error_msg: None,
                    is_password: false,
                    input_state,
                    cursor_visible,
                    shows_interaction_effects: true,
                    is_multiline: false,
                    leading_text_inset: 0.0,
                    direction: LayoutDirection::Ltr,
                });
                surface
            };

            let mut empty = paint_input(None, false);
            let mut text = paint_input(Some(&input), false);
            let mut focused = paint_input(Some(&input), true);
            let mut selected = paint_input(Some(&selected_state), false);
            let ink = changed_ink(&mut text, &mut empty, scale, None);
            let caret = changed_ink(&mut focused, &mut text, scale, None);
            let selection = changed_ink(&mut selected, &mut text, scale, None);
            assert!(
                ink.top >= caret.top - 2.0 && ink.bottom <= caret.bottom + 2.0,
                "ink {ink:?} leaves the caret's line {caret:?} at {scale}x"
            );
            assert!(
                ink.right <= caret.left + 2.0,
                "{ink:?} crosses the caret {caret:?}"
            );
            assert!(
                ink.left >= selection.left - 2.0 && ink.right <= selection.right + 2.0,
                "{ink:?} and selection {selection:?} diverged"
            );
            assert_same_logical_ink(*reference.get_or_insert(ink), ink, scale);
        }
    }
}

#[test]
fn hidpi_wrapped_dialog_warning_stays_inside_its_card() {
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    let mut text_cache = TextBufferCache::default();
    let mut font_cache = HashMap::new();
    for theme in [Theme::light(), Theme::dark()] {
        for size in [(320.0, 260.0), (800.0, 600.0)] {
            let card = dialog_card_rect(DialogPosition::Center, size);
            let top = card.top + 60.0;
            let mut reference = None;
            for scale in [1.0, 1.5, 2.0] {
                let mut paint_dialog = |message| {
                    let mut surface = raster(size, scale);
                    draw_dialog(DialogRenderInput {
                        canvas: surface.canvas(),
                        title: "Delete files?",
                        message,
                        confirm_label: "Delete",
                        cancel_label: "Cancel",
                        position: DialogPosition::Center,
                        size,
                        focused_id: None,
                        confirm_focus_id: None,
                        cancel_focus_id: None,
                        font_cache: &mut font_cache,
                        text_cache: &mut text_cache,
                        theme: &theme,
                        fs: &mut fonts,
                        swash: &mut swash,
                        scale,
                    });
                    surface
                };
                let mut empty = paint_dialog("");
                let mut dialog = paint_dialog(
                    "Selected files will be permanently removed. This action cannot be undone.",
                );
                let ink = changed_ink(&mut dialog, &mut empty, scale, None);
                assert!(
                    ink.left >= card.left + 22.0
                        && ink.right <= card.right - 22.0
                        && ink.top >= top
                        && ink.bottom <= card.bottom - 60.0,
                    "warning escaped its content band at {scale}x: {ink:?} within {card:?}"
                );
                for row in [top..top + 20.0, top + 20.0..top + 40.0] {
                    changed_ink(&mut dialog, &mut empty, scale, Some(row));
                }
                assert_same_logical_ink(*reference.get_or_insert(ink), ink, scale);
            }
        }
    }
}
