//! Warm surface entry points must retain resources even for active portals.
use super::*;
use crate::render::select_overlay::collector::collect_open_search_overlays_with_resources;
use crate::render::{RichTextRenderer, RichTextResources, draw_widgets_with_cache};

#[test]
fn warmed_virtual_search_portals_reuse_surface_fonts_and_preserve_empty_combo_browsing() {
    for family in FAMILIES {
        for combo in [false, true] {
            for captured in [false, true] {
                let mut r = runner(family, combo, captured);
                let id = field_id(&r);
                if combo {
                    r.engine
                        .input_states
                        .get_mut(&id)
                        .unwrap()
                        .set_text(&mut r.engine.font_system.borrow_mut(), "");
                }
                r.engine.layout_dirty = true;
                let before = RichTextRenderer::construction_count();
                publish(&mut r);
                assert_eq!(
                    RichTextRenderer::construction_count(),
                    before,
                    "warm runtime publication"
                );
                let view = VirtualSearchApp::view(&mut r.engine.app_state);
                let resources =
                    RichTextResources::new(Some(r.engine.image_cache.rich_text_renderer()));
                // Keep the engine's cosmic fonts borrowed while item-local layout
                // and accessibility run, as during nested rendering.
                let fonts = r.engine.font_system.borrow_mut();
                let before = RichTextRenderer::construction_count();
                for _ in 0..2 {
                    let overlays = collect_open_search_overlays_with_resources(
                        &view,
                        &r.engine.taffy,
                        r.engine.last_root_node,
                        &r.engine.widget_states,
                        &r.engine.input_states,
                        Some(id),
                        (320.0, 360.0),
                        &resources,
                    );
                    assert_eq!(
                        overlays.len(),
                        1,
                        "empty ComboBox query must remain browsable"
                    );
                    assert!(!overlays[0].matches.is_empty());
                    let popup = search_popup_layout(&overlays[0], (320.0, 360.0));
                    assert!(matches!(hit_test_search_overlay(SearchOverlayHitInput {
                        widget: &view, taffy: &r.engine.taffy, root: r.engine.last_root_node,
                        widget_states: &r.engine.widget_states, input_states: &r.engine.input_states,
                        focused_id: Some(id), mouse: search_option_rect(popup, 0).center(),
                        viewport: (320.0, 360.0), renderer: Some(resources.renderer()),
                    }), Some(SearchOverlayHit::Suggestion { id: hit, .. }) if hit == id));
                    let update = crate::accessibility::build_accessibility_update_with_native(
                        &r.engine.taffy,
                        &view,
                        r.engine.last_root_node,
                        AccessibilityInputs {
                            input_states: &r.engine.input_states,
                            widget_states: &r.engine.widget_states,
                            focused_widget_id: Some(id),
                            viewport: (320.0, 360.0),
                            direction: LayoutDirection::Ltr,
                        },
                        None,
                        Some(resources.renderer()),
                    );
                    assert!(update.nodes.iter().any(|(node_id, n)| node_id.0
                        == crate::widget::resolve_search_popup_id(id)
                        && n.role() == Role::ListBox));
                }
                assert_eq!(RichTextRenderer::construction_count(), before);
                drop(fonts);
                let mut surface = skia_safe::surfaces::raster_n32_premul((320, 360)).unwrap();
                let before = RichTextRenderer::construction_count();
                for _ in 0..2 {
                    draw_widgets_with_cache(
                        surface.canvas(),
                        &r.engine.taffy,
                        r.engine.last_root_node,
                        &view,
                        &mut r.engine.font_system.borrow_mut(),
                        &mut r.engine.swash_cache,
                        Point::new(-1.0, -1.0),
                        Some(id),
                        &r.engine.input_states,
                        &r.engine.widget_states,
                        &mut r.engine.font_cache,
                        &mut r.engine.text_cache,
                        &mut r.engine.image_cache,
                        true,
                        &crate::Theme::dark(),
                        1.0,
                    );
                }
                assert_eq!(
                    RichTextRenderer::construction_count(),
                    before,
                    "all three paint discovery passes share the surface renderer"
                );
            }
        }
    }
}
