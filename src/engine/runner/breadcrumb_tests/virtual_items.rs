//! Breadcrumbs must work inside lazy, nested item-local allocations.
use super::*;
use crate::render::select_overlay::collector::{
    collect_dropdown_triggers_with_resources, collect_open_dropdown_overlays_with_resources,
};
use crate::render::{RichTextRenderer, RichTextResources};
use crate::{KeyedVirtualItems, VirtualItemKey};
use skia_safe::Rect;
use std::sync::LazyLock;

const OUTER: u64 = 90;
const LIVE: usize = 417;
static KEYS: LazyLock<[VirtualItemKey; 3]> =
    LazyLock::new(|| [1, 2, 3].map(|key| VirtualItemKey::new(key).unwrap()));
static MOVED: LazyLock<[VirtualItemKey; 3]> =
    LazyLock::new(|| [2, 1, 3].map(|key| VirtualItemKey::new(key).unwrap()));

fn style(width: f32, height: f32) -> Style {
    Style {
        size: Size::from_lengths(width, height),
        flex_shrink: 0.0,
        ..Default::default()
    }
}

fn breadcrumb_item<'a, const NARROW: bool, const EPOCH: u64>(
    index: usize,
) -> Option<Widget<'a, u64>> {
    let model = BreadcrumbModel::new(vec![
        Item::link(1, "Home", 1000 + index as u64 * 10 + EPOCH),
        Item::group(
            2,
            "Projects",
            vec![DropdownMenuEntry::checkbox(
                "Open project",
                true,
                2000 + index as u64 * 10 + EPOCH,
            )],
        ),
        Item::link(3, "Area", 3000 + index as u64 * 10 + EPOCH),
        Item::current(4, "Page"),
    ])
    .unwrap();
    Some(Widget::breadcrumb(
        model,
        Default::default(),
        Style {
            size: Size {
                width: if NARROW {
                    Dimension::length(160.0)
                } else {
                    Dimension::percent(1.0)
                },
                height: Dimension::auto(),
            },
            flex_shrink: 0.0,
            ..Default::default()
        },
    ))
}

fn outer_item<'a, const FAMILY: u8, const NARROW: bool, const EPOCH: u64>(
    index: usize,
) -> Option<Widget<'a, u64>> {
    // A 220px viewport spans two 200px rows plus the existing one-row buffer.
    assert!(
        index < 3 || (LIVE..=LIVE + 2).contains(&index),
        "materialized non-visible outer source index {index}"
    );
    if index != LIVE {
        return Some(Widget::Spacer {
            style: style(780.0, 200.0),
        });
    }
    let keys = if EPOCH == 0 { &*KEYS } else { &*MOVED };
    let items = KeyedVirtualItems::try_new(keys, &breadcrumb_item::<NARROW, EPOCH>).unwrap();
    let collection = match FAMILY {
        0 => Widget::interactive_virtual_list_content(64.0, items, |_| 9, style(760.0, 160.0)),
        1 => Widget::interactive_virtual_grid_content(2, 64.0, items, |_| 9, style(760.0, 160.0)),
        2 => Widget::interactive_carousel_view(
            items,
            |_| 9,
            crate::CarouselConfig::uncontained(360.0).unwrap(),
            style(760.0, 160.0),
        ),
        _ => unreachable!(),
    }
    .with_id(71);
    Some(Widget::Container {
        child: Box::new(collection),
        style: style(780.0, 200.0),
        color: None,
        radius: 0.0,
    })
}

struct VirtualBreadcrumbApp;
struct VirtualModel {
    keys: Vec<VirtualItemKey>,
    family: u8,
    narrow: bool,
    fresh: bool,
    messages: Vec<u64>,
}

fn builder<'a>(state: &VirtualModel) -> &'a dyn Fn(usize) -> Option<Widget<'a, u64>> {
    macro_rules! family {
        ($family:literal) => {
            match (state.narrow, state.fresh) {
                (false, false) => &outer_item::<$family, false, 0>,
                (false, true) => &outer_item::<$family, false, 7>,
                (true, false) => &outer_item::<$family, true, 0>,
                (true, true) => &outer_item::<$family, true, 7>,
            }
        };
    }
    match state.family {
        0 => family!(0),
        1 => family!(1),
        2 => family!(2),
        _ => unreachable!(),
    }
}

impl AppLogic for VirtualBreadcrumbApp {
    type State = VirtualModel;
    type Message = u64;
    fn new(_: &mut FontSystem) -> VirtualModel {
        VirtualModel {
            keys: (1..=10_000)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            family: 0,
            narrow: false,
            fresh: false,
            messages: Vec::new(),
        }
    }
    fn view(state: &mut VirtualModel) -> Widget<'_, u64> {
        Widget::interactive_virtual_list_content(
            200.0,
            KeyedVirtualItems::try_new(&state.keys, builder(state)).unwrap(),
            |_| 9,
            style(800.0, 220.0),
        )
        .with_id(OUTER)
    }
    fn update(state: &mut VirtualModel, message: u64, _: &mut arboard::Clipboard) {
        state.messages.push(message);
    }
}

fn publish(runner: &mut RutterRunner<VirtualBreadcrumbApp>) {
    runner.refresh_layout_before_keyboard_input().unwrap();
    assert!(runner.fatal_error.is_none());
}

fn action(runner: &mut RutterRunner<VirtualBreadcrumbApp>, id: u64, action: A11yAction) {
    runner
        .engine
        .accessibility_actions
        .handler()
        .do_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(id),
            data: None,
        });
    runner.process_accessibility_actions();
    publish(runner);
}

fn key(runner: &mut RutterRunner<VirtualBreadcrumbApp>, key: NamedKey) {
    runner.window_event(
        &MemoryEventLoop::default(),
        WindowId::from_raw(1),
        WindowEvent::KeyboardInput {
            device_id: None,
            is_synthetic: false,
            event: KeyEvent {
                physical_key: PhysicalKey::Code(KeyCode::Tab),
                logical_key: Key::Named(key),
                text: None,
                location: KeyLocation::Standard,
                state: ElementState::Pressed,
                repeat: false,
                text_with_all_modifiers: None,
                key_without_modifiers: Key::Named(key),
            },
        },
    );
    publish(runner);
}

fn runner(family: u8, narrow: bool) -> RutterRunner<VirtualBreadcrumbApp> {
    let mut engine = RutterEngine::<VirtualBreadcrumbApp>::new().unwrap();
    engine.app_state.family = family;
    engine.app_state.narrow = narrow;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new(800, 360),
        scale: 1.0,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    let mut runner = RutterRunner::with_engine(engine);
    runner.active_window_id = Some(WindowId::from_raw(1));
    publish(&mut runner);
    runner
        .engine
        .widget_states
        .get_mut(&OUTER)
        .unwrap()
        .as_vlist_mut()
        .unwrap()
        .scroll_y = LIVE as f32 * 200.0;
    runner.engine.layout_dirty = true;
    publish(&mut runner);
    runner
}

fn owner(runner: &RutterRunner<VirtualBreadcrumbApp>) -> u64 {
    let root_link = *runner
        .engine
        .runtime_caches
        .buttons
        .iter()
        .find(|(_, message)| **message == 1000)
        .unwrap()
        .0;
    *runner
        .engine
        .runtime_caches
        .breadcrumb_owners
        .iter()
        .find(|(_, runtime)| runtime.levels[0] == root_link)
        .unwrap()
        .0
}

#[test]
fn breadcrumb_nested_keyed_collections_support_tab_links_grouped_overflow_and_fresh_messages_after_move()
 {
    for family in 0..3 {
        for narrow in [false, true] {
            let mut r = runner(family, narrow);
            let owner = owner(&r);
            assert!(
                r.engine
                    .runtime_caches
                    .focus_order
                    .contains(&item_id(owner, 1))
            );
            action(&mut r, item_id(owner, 1), A11yAction::Focus);
            key(&mut r, NamedKey::Enter);
            assert_eq!(r.engine.app_state.messages, [1000]);
            key(&mut r, NamedKey::Tab);
            let trigger = if narrow {
                overflow_id(owner)
            } else {
                item_id(owner, 2)
            };
            assert_eq!(r.engine.focused_widget_id, Some(trigger));
            key(&mut r, NamedKey::Enter);
            assert!(r.dropdown_is_open(trigger));
            if narrow {
                key(&mut r, NamedKey::ArrowRight);
            }
            key(&mut r, NamedKey::Enter);
            assert_eq!(r.engine.app_state.messages, [1000, 2000]);
            r.engine.app_state.fresh = true;
            r.engine.layout_dirty = true;
            let before = RichTextRenderer::construction_count();
            publish(&mut r);
            assert_eq!(
                RichTextRenderer::construction_count(),
                before,
                "runtime shares surface fonts"
            );
            assert!(
                r.engine
                    .runtime_caches
                    .breadcrumb_focus
                    .contains_key(&owner),
                "keyed owner survives source move"
            );
            action(&mut r, item_id(owner, 1), A11yAction::Focus);
            key(&mut r, NamedKey::Enter);
            assert_eq!(r.engine.app_state.messages.last(), Some(&1017));
            action(&mut r, trigger, A11yAction::Expand);
            if narrow {
                key(&mut r, NamedKey::ArrowRight);
            }
            key(&mut r, NamedKey::Enter);
            assert_eq!(r.engine.app_state.messages.last(), Some(&2017));
        }
    }
}

#[test]
fn breadcrumb_nested_portals_follow_live_offsets_clips_and_accessibility_without_new_fonts() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update_with_native};
    use crate::render::dropdown_menu_overlay::{
        DropdownMenuOverlayHit, hit_test_dropdown_menu_overlay,
    };
    use crate::widgets::dropdown_menu::{build_open_menu_surfaces, row_rect};
    for family in 0..3 {
        let mut r = runner(family, true);
        let owner = owner(&r);
        let trigger = overflow_id(owner);
        action(&mut r, trigger, A11yAction::Expand);
        let before = RichTextRenderer::construction_count();
        let view = VirtualBreadcrumbApp::view(&mut r.engine.app_state);
        let resources = RichTextResources::new(Some(r.engine.image_cache.rich_text_renderer()));
        let collect = |states: &HashMap<u64, WidgetState>| {
            collect_open_dropdown_overlays_with_resources(
                &view,
                &r.engine.taffy,
                r.engine.last_root_node,
                states,
                (800.0, 360.0),
                &resources,
            )
        };
        let initial = collect(&r.engine.widget_states);
        let menu = initial.iter().find(|menu| menu.id == trigger).unwrap();
        let y = menu.anchor.top;
        let surfaces = build_open_menu_surfaces(
            menu.anchor,
            &menu.entries,
            &menu.state,
            Rect::from_xywh(0.0, 0.0, 800.0, 360.0),
            LayoutDirection::Ltr,
        );
        let row = row_rect(&surfaces[0], &menu.entries, 0).unwrap();
        assert!(
            matches!(hit_test_dropdown_menu_overlay(&initial, row.center(), (800.0, 360.0), LayoutDirection::Ltr), Some(DropdownMenuOverlayHit::Entry { id, .. }) if id == trigger)
        );
        drop(initial);
        r.engine
            .widget_states
            .get_mut(&OUTER)
            .unwrap()
            .as_vlist_mut()
            .unwrap()
            .scroll_y += 12.0;
        assert_eq!(
            collect(&r.engine.widget_states)
                .iter()
                .find(|menu| menu.id == trigger)
                .unwrap()
                .anchor
                .top,
            y - 12.0
        );
        let fonts = r.engine.font_system.borrow_mut();
        let update = build_accessibility_update_with_native(
            &r.engine.taffy,
            &view,
            r.engine.last_root_node,
            AccessibilityInputs {
                input_states: &r.engine.input_states,
                widget_states: &r.engine.widget_states,
                focused_widget_id: Some(trigger),
                viewport: (800.0, 360.0),
                direction: LayoutDirection::Ltr,
            },
            None,
            Some(resources.renderer()),
        );
        assert!(
            update
                .nodes
                .iter()
                .any(|(id, node)| id.0 == owner && node.role() == accesskit::Role::Navigation)
        );
        assert!(update.nodes.iter().any(|(id, node)| id.0 == trigger
            && node.is_expanded() == Some(true)
            && node.supports_action(A11yAction::Click)));
        assert!(
            update
                .nodes
                .iter()
                .any(|(id, node)| id.0 == item_id(owner, 4)
                    && node.aria_current() == Some(accesskit::AriaCurrent::Page))
        );
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| node.role() == accesskit::Role::MenuItem)
        );
        drop(fonts);
        r.engine
            .widget_states
            .get_mut(&OUTER)
            .unwrap()
            .as_vlist_mut()
            .unwrap()
            .scroll_y += 180.0;
        assert!(
            !collect_dropdown_triggers_with_resources(
                &view,
                &r.engine.taffy,
                r.engine.last_root_node,
                &r.engine.widget_states,
                (800.0, 360.0),
                &resources
            )
            .iter()
            .any(|entry| entry.id == trigger)
        );
        assert!(
            !collect(&r.engine.widget_states)
                .iter()
                .any(|entry| entry.id == trigger)
        );
        r.engine
            .widget_states
            .get_mut(&OUTER)
            .unwrap()
            .as_vlist_mut()
            .unwrap()
            .scroll_y = LIVE as f32 * 200.0;
        assert!(
            collect(&r.engine.widget_states)
                .iter()
                .any(|entry| entry.id == trigger)
        );
        assert_eq!(RichTextRenderer::construction_count(), before);
        drop(resources);
        let mut surface = skia_safe::surfaces::raster_n32_premul((800, 360)).unwrap();
        crate::render::draw_widgets_with_cache(
            surface.canvas(),
            &r.engine.taffy,
            r.engine.last_root_node,
            &view,
            &mut r.engine.font_system.borrow_mut(),
            &mut r.engine.swash_cache,
            Point::new(-1.0, -1.0),
            Some(trigger),
            &r.engine.input_states,
            &r.engine.widget_states,
            &mut r.engine.font_cache,
            &mut r.engine.text_cache,
            &mut r.engine.image_cache,
            true,
            &crate::Theme::dark(),
            1.0,
        );
        assert_eq!(
            RichTextRenderer::construction_count(),
            before,
            "portal painting reuses the surface renderer"
        );
    }
}
