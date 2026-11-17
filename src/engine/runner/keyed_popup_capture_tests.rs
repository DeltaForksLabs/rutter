//! Floating fields remain above an already captured collection gesture.
use super::*;

#[test]
fn keyed_capture_does_not_extend_beneath_select_combo_or_no_results_popups() {
    for popup in [1, 2, 3] {
        let mut runner = runner();
        runner.engine.app_state.popup = popup;
        runner.engine.app_state.metadata = false;
        runner.engine.app_state.height = 320.0;
        publish(&mut runner);
        pointer(&mut runner, 30.0, 100.0, ElementState::Pressed);
        assert_eq!(runner.virtual_multi_pointer_capture, Some(GRID));
        assert_eq!(runner.engine.app_state.selected, [3]);
        runner.focus_widget(Some(100));
        key(
            &mut runner,
            if popup == 1 {
                Key::Character(" ".into())
            } else {
                Key::Named(NamedKey::ArrowDown)
            },
        );
        let point = Point::new(30.0, 60.0);
        // Assert that the selected coordinate really belongs to the live popup,
        // including ComboBox's informational no-results surface.
        {
            let widget = GridApp::view(&mut runner.engine.app_state);
            if popup == 1 {
                assert!(
                    crate::render::select_overlay::hit_test_select_overlay(
                        &widget,
                        &runner.engine.taffy,
                        runner.engine.last_root_node,
                        &runner.engine.widget_states,
                        point,
                        (320.0, 400.0)
                    )
                    .is_some()
                );
            } else {
                let hit = crate::render::search_overlay::hit_test_search_overlay(
                    crate::render::search_overlay::SearchOverlayHitInput {
                        renderer: Some(runner.engine.image_cache.rich_text_renderer()),
                        widget: &widget,
                        taffy: &runner.engine.taffy,
                        root: runner.engine.last_root_node,
                        widget_states: &runner.engine.widget_states,
                        input_states: &runner.engine.input_states,
                        focused_id: Some(100),
                        mouse: point,
                        viewport: (320.0, 400.0),
                    },
                );
                assert!(
                    hit.is_some(),
                    "popup {popup} covers the underlying first cell"
                );
                if popup == 3 {
                    assert!(matches!(
                        hit,
                        Some(crate::render::search_overlay::SearchOverlayHit::Consume { .. })
                    ));
                }
            }
        }
        let calls = runner.engine.app_state.multi_calls;
        event(
            &mut runner,
            WindowEvent::PointerMoved {
                device_id: None,
                primary: true,
                source: PointerSource::Mouse,
                position: PhysicalPosition::new(30.0, 60.0),
            },
        );
        assert_eq!(runner.engine.app_state.selected, [3], "popup {popup}");
        assert_eq!(runner.engine.app_state.multi_calls, calls);
        runner.focus_widget(Some(GRID));
        publish(&mut runner);
        event(
            &mut runner,
            WindowEvent::PointerMoved {
                device_id: None,
                primary: true,
                source: PointerSource::Mouse,
                position: PhysicalPosition::new(30.0, 60.0),
            },
        );
        assert_eq!(
            runner.engine.app_state.selected,
            [0, 3],
            "same point selects after popup closes"
        );
        pointer(&mut runner, 30.0, 60.0, ElementState::Released);
    }
}
