//! Nested keyed list/grid/carousel cells retain live portal coordinates and actions.
use super::*;
use crate::render::select_overlay::collector::collect_open_dropdown_overlays_with_resources;
use crate::render::{RichTextRenderer, RichTextResources};
use crate::{KeyedVirtualItems, VirtualItemKey};
use std::sync::LazyLock;

const LIVE: usize = 417;
const OUTER: u64 = 900;
static KEYS: LazyLock<[VirtualItemKey; 3]> =
    LazyLock::new(|| [11, 22, 33].map(|key| VirtualItemKey::new(key).unwrap()));
static MOVED: LazyLock<[VirtualItemKey; 3]> =
    LazyLock::new(|| [22, 11, 33].map(|key| VirtualItemKey::new(key).unwrap()));

fn bar<'a, const FRESH: bool>(index: usize) -> Option<Widget<'a, u64>> {
    let reordered_rtl_index = if FRESH { 1 } else { 0 }; // key 11
    Some(
        Widget::menubar(
            MenubarModel::new(vec![
                MenubarMenu::new(
                    1,
                    "File",
                    vec![Entry::checkbox(
                        "Open cell",
                        true,
                        1000 + index as u64 * 100 + u64::from(FRESH),
                    )],
                ),
                MenubarMenu::new(2, "View", vec![Entry::item("Inspect", 2000)]),
            ])
            .unwrap(),
            Default::default(),
            style(260.0, 32.0),
        )
        .with_direction(if index == reordered_rtl_index {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        }),
    )
}
fn outer<'a, const FAMILY: u8, const FRESH: bool>(index: usize) -> Option<Widget<'a, u64>> {
    assert!(
        index < 3 || (LIVE..=LIVE + 2).contains(&index),
        "materialized offscreen index {index}"
    );
    if index != LIVE {
        return Some(Widget::Spacer {
            style: style(780.0, 200.0),
        });
    }
    let items =
        KeyedVirtualItems::try_new(if FRESH { &*MOVED } else { &*KEYS }, &bar::<FRESH>).unwrap();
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
struct VirtualMenubarApp;
struct VirtualModel {
    family: u8,
    fresh: bool,
    keys: Vec<VirtualItemKey>,
    messages: Vec<u64>,
}
impl AppLogic for VirtualMenubarApp {
    type State = VirtualModel;
    type Message = u64;
    fn new(_: &mut FontSystem) -> VirtualModel {
        VirtualModel {
            family: 0,
            fresh: false,
            keys: (1..=10_000)
                .map(|key| VirtualItemKey::new(key).unwrap())
                .collect(),
            messages: vec![],
        }
    }
    fn view<'a>(state: &'a mut VirtualModel) -> Widget<'a, u64> {
        let builder: &'a dyn Fn(usize) -> Option<Widget<'a, u64>> =
            match (state.family, state.fresh) {
                (0, false) => &outer::<0, false>,
                (0, true) => &outer::<0, true>,
                (1, false) => &outer::<1, false>,
                (1, true) => &outer::<1, true>,
                (2, false) => &outer::<2, false>,
                (2, true) => &outer::<2, true>,
                _ => unreachable!(),
            };
        Widget::interactive_virtual_list_content(
            200.0,
            KeyedVirtualItems::try_new(&state.keys, builder).unwrap(),
            |_| 9,
            style(800.0, 220.0),
        )
        .with_id(OUTER)
    }
    fn update(state: &mut VirtualModel, message: u64, _: &mut arboard::Clipboard) {
        state.messages.push(message);
    }
}
fn virtual_runner(family: u8) -> RutterRunner<VirtualMenubarApp> {
    let mut engine = RutterEngine::<VirtualMenubarApp>::new().unwrap();
    engine.app_state.family = family;
    engine.window = Some(Rc::new(MemoryWindow {
        size: PhysicalSize::new(800, 360),
        scale: 1.0,
        popup: false,
        popup_state: None,
        input_state: None,
    }));
    let mut r = RutterRunner::with_engine(engine);
    r.active_window_id = Some(WindowId::from_raw(1));
    publish(&mut r);
    r.engine
        .widget_states
        .get_mut(&OUTER)
        .unwrap()
        .as_vlist_mut()
        .unwrap()
        .scroll_y = LIVE as f32 * 200.0;
    r.engine.layout_dirty = true;
    publish(&mut r);
    r
}

#[test]
fn menubar_nested_keyed_list_grid_carousel_preserve_scoped_owner_roving_and_latest_actions() {
    for family in 0..3 {
        let mut r = virtual_runner(family);
        let trigger = *r
            .engine
            .runtime_caches
            .dropdown_menus
            .iter()
            .find(|(_, runtime)| runtime.entries[0].action_message() == Some(&1000))
            .unwrap()
            .0;
        let owner = r.engine.runtime_caches.menubar_triggers[&trigger];
        action(&mut r, trigger, A11yAction::Expand);
        assert!(r.dropdown_is_open(trigger));
        r.engine.app_state.fresh = true;
        r.engine.layout_dirty = true;
        publish(&mut r);
        assert_eq!(r.engine.runtime_caches.menubar_triggers[&trigger], owner);
        assert!(r.dropdown_is_open(trigger));
        key(&mut r, NamedKey::Enter);
        assert_eq!(r.engine.app_state.messages, [1101]);
        assert_eq!(r.engine.focused_widget_id, Some(trigger));
        key(&mut r, NamedKey::ArrowLeft);
        assert_eq!(r.engine.focused_widget_id, Some(menu_id(owner, 2)));
        assert!(
            r.engine
                .runtime_caches
                .focus_order
                .contains(&menu_id(owner, 2))
        );
        assert!(!r.engine.runtime_caches.focus_order.contains(&trigger));
    }
}

#[test]
fn menubar_virtual_portals_track_live_scroll_a11y_hit_bounds_without_font_materialization() {
    use crate::accessibility::{AccessibilityInputs, build_accessibility_update_with_native};
    use crate::render::dropdown_menu_overlay::{
        DropdownMenuOverlayHit, hit_test_dropdown_menu_overlay,
    };
    use crate::widgets::dropdown_menu::{build_open_menu_surfaces, row_rect};
    for family in 0..3 {
        let mut r = virtual_runner(family);
        let trigger = *r
            .engine
            .runtime_caches
            .dropdown_menus
            .iter()
            .find(|(_, runtime)| runtime.entries[0].action_message() == Some(&1000))
            .unwrap()
            .0;
        let owner = r.engine.runtime_caches.menubar_triggers[&trigger];
        action(&mut r, trigger, A11yAction::Expand);
        let before = RichTextRenderer::construction_count();
        let view = VirtualMenubarApp::view(&mut r.engine.app_state);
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
            skia_safe::Rect::from_xywh(0.0, 0.0, 800.0, 360.0),
            LayoutDirection::Rtl,
        );
        let row = row_rect(&surfaces[0], &menu.entries, 0).unwrap();
        assert_eq!(surfaces[0].rect.right, menu.anchor.right);
        assert!(
            matches!(hit_test_dropdown_menu_overlay(&initial, row.center(), (800.0, 360.0)), Some(DropdownMenuOverlayHit::Entry { id, .. }) if id == trigger)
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
                .any(|(id, node)| id.0 == owner && node.role() == accesskit::Role::MenuBar)
        );
        assert!(update.nodes.iter().any(|(id, node)| id.0 == trigger
            && node.role() == accesskit::Role::MenuItem
            && node.is_expanded() == Some(true)));
        let item = update
            .nodes
            .iter()
            .find(|(id, _)| id.0 == crate::widget::resolve_dropdown_item_id(trigger, &[0]))
            .unwrap();
        assert_eq!(item.1.role(), accesskit::Role::MenuItemCheckBox);
        let bounds = item.1.bounds().unwrap();
        assert!(bounds.y0 >= 0.0);
        assert_eq!(bounds.x0, f64::from(row.left));
        assert_eq!(bounds.x1, f64::from(row.right));
        drop(fonts);
        r.engine
            .widget_states
            .get_mut(&OUTER)
            .unwrap()
            .as_vlist_mut()
            .unwrap()
            .scroll_y += 180.0;
        assert!(
            !collect(&r.engine.widget_states)
                .iter()
                .any(|menu| menu.id == trigger)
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
                .any(|menu| menu.id == trigger)
        );
        assert_eq!(RichTextRenderer::construction_count(), before);
    }
}
