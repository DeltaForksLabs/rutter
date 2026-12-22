use super::*;
use crate::accessibility::{AccessibilityInputs, build_accessibility_update};
use crate::engine::widget_state::ScrollState;
use crate::layout::overlay_card::frame;
use crate::render::hit_test::{HitResult, find_scroll_focus, find_scrollbar_drag_hit, hit_test};
use skia_safe::{Contains, Surface, surfaces};
use taffy::prelude::*;

const OWNER: u64 = 94;
const LOCALIZED: &str =
    "Você pode manter esta configuração. Überprüfen Sie die Einstellungen, bevor Sie fortfahren. ";
const CONFIRMATION: &str = "Deseja persistir as alterações realizadas neste formulário?";

fn dialog(message: &str) -> Widget<'_, u8> {
    Widget::dialog(
        "Confirme as alterações",
        message,
        "Confirmar esta operação",
        "Voltar à configuração",
        true,
        1,
        2,
        Some(3),
        Style::default(),
        Widget::Spacer {
            style: Style::default(),
        },
    )
    .with_id(OWNER)
}

fn build<Msg>(
    widget: &Widget<Msg>,
    size: (u32, u32),
    direction: LayoutDirection,
) -> (TaffyTree<RutterContext>, NodeId) {
    let mut taffy = TaffyTree::new();
    let root = build_layout_tree(&mut taffy, widget, direction);
    compute_layout_with_renderer(
        &mut taffy,
        root,
        PhysicalSize::new(size.0, size.1),
        &RichTextRenderer::default(),
    );
    (taffy, root)
}

#[test]
fn overlay_card_modal_form_sizes_to_child_and_reveals_a_scrolled_action() {
    let content = LOCALIZED.repeat(8);
    for (width, height, text) in [(800, 600, "Nome da pasta"), (320, 150, content.as_str())] {
        let short = width == 800;
        let widget = Widget::modal(
            true,
            Widget::Column {
                children: vec![
                    Widget::Text {
                        content: text.into(),
                        style: Style::default(),
                        color: None,
                        size: 14.0,
                    },
                    Widget::Button {
                        text: "Salvar",
                        on_press: 1_u8,
                        style: Style {
                            size: Size {
                                width: Dimension::percent(1.0),
                                height: Dimension::length(36.0),
                            },
                            ..Style::default()
                        },
                        color: None,
                        variant: ButtonVariant::Primary,
                    }
                    .with_id(95),
                ],
                style: Style {
                    size: Size {
                        width: Dimension::percent(1.0),
                        height: Dimension::auto(),
                    },
                    max_size: Size {
                        width: Dimension::length(340.0),
                        height: Dimension::auto(),
                    },
                    padding: taffy::Rect::length(crate::spacing::LG),
                    gap: Size::length(crate::spacing::MD),
                    flex_direction: FlexDirection::Column,
                    ..Style::default()
                },
            },
            Some(3),
            Style::default(),
        )
        .with_id(OWNER);
        let (taffy, root) = build(&widget, (width, height), LayoutDirection::Ltr);
        let card = modal_viewport(&taffy, root, Point::default()).unwrap();
        let id = modal_scroll_id(OWNER);
        let mut state = card.scroll(&HashMap::new(), id);
        if short {
            assert!(card.rect.height() < 160.0);
            assert_eq!(card.rect.height(), card.document_height);
            assert_eq!(state.max_offset(), 0.0);
        } else {
            assert!(
                state.max_offset() > 0.0,
                "card has no overflow: {:?}",
                card.rect
            );
            assert!(card.rect.height() <= height as f32 * 0.9 + 1.0);
            assert_eq!(
                find_scroll_focus(
                    &widget,
                    &taffy,
                    root,
                    card.rect.center(),
                    Point::default(),
                    &HashMap::new()
                ),
                Some(id),
            );
            state.set_offset(state.max_offset());
        }
        let document = frame(&taffy, card.document, card.document_origin(state.offset_y)).unwrap();
        let action = taffy.child_at_index(card.document, 1).unwrap();
        let action = frame(&taffy, action, Point::new(document.left, document.top)).unwrap();
        let states = HashMap::from([(id, WidgetState::Scroll(state))]);
        assert!(card.rect.contains(action));
        for (point, expected) in [(action.center(), 1), (Point::new(2.0, 2.0), 3)] {
            assert!(matches!(
                hit_test(&widget, &taffy, root, point, Point::default(), &states),
                Some(HitResult::Message { msg, .. }) if msg == expected
            ));
        }
    }
}

#[test]
fn overlay_card_tall_windows_show_wrapped_actions_without_scrolling() {
    let button = |text, message| Widget::Button {
        text,
        on_press: message,
        style: Style {
            size: Size {
                width: Dimension::length(140.0),
                height: Dimension::length(38.0),
            },
            flex_shrink: 0.0,
            ..Style::default()
        },
        color: None,
        variant: ButtonVariant::Primary,
    };
    let widget = Widget::modal(
        true,
        Widget::Column {
            children: vec![Widget::Row {
                children: vec![button("Cancelar", 2_u8), button("Confirmar", 1)],
                style: Style {
                    flex_wrap: FlexWrap::Wrap,
                    gap: Size::length(crate::spacing::MD),
                    ..Style::default()
                },
            }],
            style: Style {
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::auto(),
                },
                max_size: Size {
                    width: Dimension::length(320.0),
                    height: Dimension::auto(),
                },
                padding: taffy::Rect::length(crate::spacing::XL),
                flex_direction: FlexDirection::Column,
                ..Style::default()
            },
        },
        Some(3),
        Style::default(),
    )
    .with_id(OWNER);
    for width in [320, 800] {
        let (taffy, root) = build(&widget, (width, 600), LayoutDirection::Ltr);
        let modal = modal_viewport(&taffy, root, Point::default()).unwrap();
        assert_eq!(
            modal
                .scroll(&HashMap::new(), modal_scroll_id(OWNER))
                .max_offset(),
            0.0
        );
        let doc = frame(&taffy, modal.document, modal.document_origin(0.0)).unwrap();
        let actions = taffy.child_at_index(modal.document, 0).unwrap();
        let row = frame(&taffy, actions, Point::new(doc.left, doc.top)).unwrap();
        assert!(row.height() >= 88.0 && modal.rect.contains(row));
        let confirm = frame(
            &taffy,
            taffy.child_at_index(actions, 1).unwrap(),
            Point::new(row.left, row.top),
        )
        .unwrap();
        assert!(matches!(
            hit_test(
                &widget,
                &taffy,
                root,
                confirm.center(),
                Point::default(),
                &HashMap::new()
            ),
            Some(HitResult::Message { msg: 1, .. })
        ));
    }
}

#[test]
fn overlay_card_dialog_actions_stay_fixed_across_scroll_and_match_accesskit() {
    let long = LOCALIZED.repeat(10);
    for (size, message, direction) in [
        ((800, 600), CONFIRMATION, LayoutDirection::Ltr),
        ((320, 600), CONFIRMATION, LayoutDirection::Ltr),
        ((320, 125), long.as_str(), LayoutDirection::Rtl),
    ] {
        let widget = dialog(message);
        let (taffy, root) = build(&widget, size, direction);
        let card = DialogCard::get(&taffy, root, Point::default()).unwrap();
        let confirm = card.action(DialogAction::Confirm);
        let cancel = card.action(DialogAction::Cancel);
        assert!(card.rect.height() < 200.0);
        assert!(card.rect.contains(confirm) && card.rect.contains(cancel));
        assert_eq!(confirm.height(), 36.0);
        assert_eq!(confirm.top, cancel.top);
        assert!(!confirm.intersects(cancel));
        assert!(card.body.rect.bottom <= confirm.top);
        assert!(card.body.rect.height() > 1.0);
        assert_eq!(
            confirm.left > cancel.left,
            direction == LayoutDirection::Ltr
        );
        let state = card.body.scroll(&HashMap::new(), OWNER);
        if size.1 == 125 {
            assert!(state.max_offset() > card.body.rect.height());
            let scrollbar = Point::new(card.body.rect.right - 5.0, card.body.rect.bottom - 1.0);
            assert_eq!(
                find_scroll_focus(
                    &widget,
                    &taffy,
                    root,
                    card.body.rect.center(),
                    Point::default(),
                    &HashMap::new()
                ),
                Some(OWNER),
            );
            let drag = find_scrollbar_drag_hit(
                &widget,
                &taffy,
                root,
                scrollbar,
                Point::default(),
                &HashMap::new(),
            )
            .unwrap();
            assert_eq!(drag.id, OWNER);
            assert!(drag.start_offset > 0.0);
        } else {
            assert_eq!(state.max_offset(), 0.0);
        }
        for offset in [0.0, state.max_offset()] {
            let mut state = state.clone();
            state.set_offset(offset);
            let states = HashMap::from([(OWNER, WidgetState::Scroll(state))]);
            let focus = widget
                .dialog_action_focus_id(&[], DialogAction::Confirm)
                .unwrap();
            for (point, expected) in [
                (confirm.center(), 1),
                (cancel.center(), 2),
                (Point::new(2.0, 2.0), 3),
            ] {
                assert!(matches!(
                    hit_test(&widget, &taffy, root, point, Point::default(), &states),
                    Some(HitResult::Message { msg, .. }) if msg == expected
                ));
            }
            let update = build_accessibility_update(
                &taffy,
                &widget,
                root,
                AccessibilityInputs {
                    input_states: &HashMap::new(),
                    widget_states: &states,
                    focused_widget_id: Some(focus),
                    viewport: (size.0 as f32, size.1 as f32),
                    direction,
                },
            );
            let node = |id| {
                update
                    .nodes
                    .iter()
                    .find(|(key, _)| key.0 == id)
                    .map(|(_, node)| node)
                    .unwrap()
            };
            let role = node(OWNER);
            assert_eq!(role.role(), accesskit::Role::AlertDialog);
            assert_eq!(role.description(), Some(message));
            assert_eq!(node(focus).label(), Some("Confirmar esta operação"));
            assert_eq!(
                node(focus).bounds().unwrap(),
                accesskit::Rect::new(
                    confirm.left.into(),
                    confirm.top.into(),
                    confirm.right.into(),
                    confirm.bottom.into()
                ),
            );
        }
    }
}

#[test]
fn overlay_card_dialog_scroll_raster_keeps_fixed_footer_intact() {
    let message = format!("{}\nÚltimo parágrafo.", LOCALIZED.repeat(16));
    let widget = dialog(&message);
    let size = (320, 150);
    let (taffy, node) = build(&widget, size, LayoutDirection::Ltr);
    let geometry = || DialogCard::get(&taffy, node, Point::default()).unwrap();
    let card = geometry();
    let renderer = RichTextRenderer::default();
    for theme in [Theme::dark(), Theme::light()] {
        let paint = |bottom| -> Surface {
            let mut surface = surfaces::raster_n32_premul((size.0 as i32, size.1 as i32)).unwrap();
            surface.canvas().clear(SkiaColor::TRANSPARENT);
            let mut scroll: ScrollState = card.body.scroll(&HashMap::new(), OWNER);
            assert!(scroll.max_offset() > 0.0);
            if bottom {
                scroll.set_offset(scroll.max_offset());
            }
            draw_dialog(DialogRenderInput {
                canvas: surface.canvas(),
                taffy: &taffy,
                node,
                card: geometry(),
                scroll,
                title: "Confirme as alterações",
                message: &message,
                cancel_label: "Voltar à configuração",
                confirm_label: "Confirmar esta operação",
                size: (size.0 as f32, size.1 as f32),
                focused_id: Some(4),
                confirm_focus_id: Some(4),
                cancel_focus_id: Some(5),
                theme: &theme,
                renderer: &renderer,
            });
            surface
        };
        let (mut start, mut end) = (paint(false), paint(true));
        let (start, end) = (start.peek_pixels().unwrap(), end.peek_pixels().unwrap());
        let changed = |x, y| start.get_color((x, y)) != end.get_color((x, y));
        assert!(
            (card.body.rect.top as i32..card.body.rect.bottom as i32).any(|y| {
                (card.body.rect.left as i32..card.body.rect.right as i32 - 12)
                    .any(|x| changed(x, y))
            })
        );
        for y in card.body.rect.bottom as i32..size.1 as i32 {
            assert!(
                (0..size.0 as i32).all(|x| !changed(x, y)),
                "scroll painted past the body at y={y}"
            );
        }
    }
}
