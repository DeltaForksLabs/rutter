//! Opt-in software CPU stage profile. No latency assertions or native acceptance.
use super::*;
use crate::render::{draw_widgets_with_cache, hit_test::hit_test};
use crate::{GridSection, GridSections, LayoutDirection, VirtualItemKey};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use taffy::prelude::{Size, Style};

fn card<'a>(index: usize) -> Option<Widget<'a, ()>> {
    Some(Widget::Text {
        content: format!("Documento {index:03}.txt"),
        size: 13.0,
        color: None,
        style: Style {
            padding: taffy::Rect::length(crate::spacing::SM),
            ..Default::default()
        },
    })
}

#[test]
#[ignore = "manual warmed software CPU profile; no timing assertions"]
fn virtual_grid_stage_profile() {
    profile(false);
}

#[test]
#[ignore = "manual warmed retained-surface CPU profile; no timing assertions"]
fn virtual_grid_retained_stage_profile() {
    profile(true);
}

fn profile(retained: bool) {
    let keys: Vec<_> = (1..=120).map(|k| VirtualItemKey::new(k).unwrap()).collect();
    let declarations = [
        GridSection {
            key: keys[0],
            first_index: 0,
            label: "Pastas",
        },
        GridSection {
            key: keys[1],
            first_index: 5,
            label: "Arquivos — documentos e imagens compartilhados",
        },
    ];
    let metadata = GridSections::try_new(&declarations, keys.len(), Default::default()).unwrap();
    let style = Style {
        size: Size::from_lengths(720.0, 240.0),
        flex_shrink: 0.0,
        ..Default::default()
    };
    let strings = |i| Some(format!("Documento {i:03}.txt"));
    let cases = [
        (
            "legacy_strings",
            Widget::virtual_grid(3, 72.0, 120, &strings, |_| (), style.clone()).with_id(71),
        ),
        (
            "keyed_flat",
            Widget::interactive_virtual_grid_content(
                3,
                72.0,
                KeyedVirtualItems::try_new(&keys, &card).unwrap(),
                |_| (),
                style.clone(),
            )
            .with_id(71),
        ),
        (
            "keyed_sections",
            Widget::interactive_virtual_grid_content(
                3,
                72.0,
                KeyedVirtualItems::try_new(&keys, &card)
                    .unwrap()
                    .with_grid_sections(metadata)
                    .unwrap(),
                |_| (),
                style,
            )
            .with_id(71),
        ),
    ];
    let mut fonts = FontSystem::new();
    let mut swash = SwashCache::new();
    let mut font_cache = HashMap::new();
    let mut text_cache = TextBufferCache::default();
    let inputs = HashMap::new();
    let theme = Theme::dark();
    for (name, widget) in cases {
        let mut cache = ImageRenderCache::default();
        let mut tree = TaffyTree::new();
        let root = crate::layout::build_layout_tree(&mut tree, &widget, LayoutDirection::Ltr);
        crate::layout::compute_layout_with_renderer(
            &mut tree,
            root,
            PhysicalSize::new(720, 240),
            cache.rich_text_renderer(),
        );
        let mut states = HashMap::from([(
            71,
            WidgetState::VGrid(widget_state::VirtualGridState {
                viewport_w: 720.0,
                viewport_h: 240.0,
                ..Default::default()
            }),
        )]);
        let mut geometry = scroll_runtime::ViewportGeometry::default();
        let mut surface = skia_safe::surfaces::raster_n32_premul((720, 240)).unwrap();
        for run in 0..4 {
            let mut totals = [Duration::ZERO; 4];
            for frame in 0..8 {
                // Identical bounded scrolling and pointer positions in every run.
                states
                    .get_mut(&71)
                    .unwrap()
                    .as_vgrid_mut()
                    .unwrap()
                    .scroll_y = (frame % 4) as f32 * 24.0;
                let started = Instant::now();
                surface.canvas().clear(skia_safe::Color::TRANSPARENT);
                draw_widgets_with_cache(
                    surface.canvas(),
                    &tree,
                    root,
                    &widget,
                    &mut fonts,
                    &mut swash,
                    Point::new(120.0, 120.0),
                    None,
                    &inputs,
                    &states,
                    &mut font_cache,
                    &mut text_cache,
                    &mut cache,
                    false,
                    &theme,
                    1.0,
                );
                totals[0] += started.elapsed();
                let started = Instant::now();
                black_box(
                    crate::accessibility::build_accessibility_update_with_native(
                        &tree,
                        &widget,
                        root,
                        AccessibilityInputs {
                            input_states: &inputs,
                            widget_states: &states,
                            focused_widget_id: None,
                            viewport: (720.0, 240.0),
                            direction: LayoutDirection::Ltr,
                        },
                        None,
                        retained.then(|| cache.rich_text_renderer()),
                    ),
                );
                totals[1] += started.elapsed();
                let started = Instant::now();
                if retained {
                    black_box(crate::render::hit_test::hit_test_with_resources(
                        &widget,
                        &tree,
                        root,
                        Point::new(120.0, 120.0),
                        Point::default(),
                        &states,
                        &crate::render::RichTextResources::new(Some(cache.rich_text_renderer())),
                    ));
                } else {
                    black_box(hit_test(
                        &widget,
                        &tree,
                        root,
                        Point::new(120.0, 120.0),
                        Point::default(),
                        &states,
                    ));
                }
                black_box(collect_open_search_overlays(
                    &widget,
                    &tree,
                    root,
                    &states,
                    &inputs,
                    None,
                    (720.0, 240.0),
                ));
                totals[2] += started.elapsed();
                let started = Instant::now();
                black_box(scroll_runtime::reconcile(
                    &widget,
                    (&tree, root, cache.rich_text_renderer()),
                    &mut states,
                    &mut geometry,
                    (720.0, 240.0),
                    None,
                    false,
                ));
                totals[3] += started.elapsed();
            }
            if run > 0 {
                println!(
                    "{name} run={run} frames=8 total_ms: paint={:.3} active_a11y={:.3} hit_portal={:.3} geometry={:.3}",
                    totals[0].as_secs_f64() * 1000.0,
                    totals[1].as_secs_f64() * 1000.0,
                    totals[2].as_secs_f64() * 1000.0,
                    totals[3].as_secs_f64() * 1000.0
                );
            }
        }
    }
}
