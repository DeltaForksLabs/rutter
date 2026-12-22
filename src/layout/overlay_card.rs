//! Content-sized blocking cards. Synthetic nodes do not add widget path
//! segments. Read their resolved frames for painting, input and AccessKit.

use skia_safe::{Point, Rect};
use taffy::prelude::*;
use taffy::{Point as Axes, style::Overflow};

use super::{LayoutBlueprint, RutterContext, TextContext};
use crate::engine::widget_state::{ScrollState, WidgetState};
use crate::spacing;
use crate::widget::{DialogAction, DialogPosition, WidgetIdTag, resolve_subwidget_id};
use std::collections::HashMap;

pub(crate) const TITLE_SIZE: f32 = 18.0;
pub(crate) const MESSAGE_SIZE: f32 = 14.0;
const SCROLL_GUTTER: f32 = spacing::MD;

pub(crate) fn modal_scroll_id(owner: u64) -> u64 {
    resolve_subwidget_id(owner, WidgetIdTag::ModalViewport, 0)
}

pub(super) fn modal(id: u64, mut host: Style, mut child: LayoutBlueprint) -> LayoutBlueprint {
    position_host(&mut host, DialogPosition::Center);
    child.style.align_self = Some(AlignSelf::FlexStart);
    if child.style.max_size.width.is_auto() {
        child.style.max_size.width = Dimension::percent(1.0);
    }
    let mut card = viewport_style();
    card.size.width = Dimension::percent(0.85);
    card.max_size.width = Dimension::length(480.0);
    card.max_size.height = Dimension::percent(0.9);
    // The application still owns form padding. Reserve only the lateral
    // scrollbar space, including an equal inset on the opposite edge.
    card.padding.left = LengthPercentage::length(SCROLL_GUTTER);
    card.padding.right = card.padding.left;
    // As with the host, resolve horizontal constraints before asking Taffy
    // for the height of a child that may wrap at its own max width.
    card.flex_direction = FlexDirection::Row;
    card.justify_content = Some(JustifyContent::Center);
    let card = LayoutBlueprint::with_children(None, card, vec![child]);
    LayoutBlueprint::with_children(Some(id), host, vec![card])
}

pub(super) fn dialog(
    id: u64,
    mut host: Style,
    legacy_child: LayoutBlueprint,
    position: DialogPosition,
    title: &str,
    message: &str,
) -> LayoutBlueprint {
    position_host(&mut host, position);
    host.padding = taffy::Rect::length(spacing::MD);
    let card = Style {
        size: Size {
            width: Dimension::percent(1.0),
            height: Dimension::auto(),
        },
        min_size: Size::zero(),
        max_size: Size {
            width: Dimension::length(400.0),
            height: Dimension::percent(1.0),
        },
        padding: taffy::Rect::length(spacing::LG),
        gap: Size::length(spacing::MD),
        flex_direction: FlexDirection::Column,
        ..Style::default()
    };
    let body = dialog_body(title, message);
    let card = LayoutBlueprint::with_children(None, card, vec![body, dialog_actions()]);
    LayoutBlueprint::with_children(Some(id), host, vec![legacy_child, card])
}

fn position_host(host: &mut Style, position: DialogPosition) {
    host.display = Display::Flex;
    // Width is the main axis: resolve the preferred width and the viewport
    // cap before measuring cross-axis height. A column's flex-base pass can
    // measure the children at the preferred width before clamping it.
    host.flex_direction = FlexDirection::Row;
    host.justify_content = Some(JustifyContent::Center);
    host.align_items = Some(match position {
        DialogPosition::Top => AlignItems::FlexStart,
        DialogPosition::Center => AlignItems::Center,
        DialogPosition::Bottom => AlignItems::FlexEnd,
    });
}

fn viewport_style() -> Style {
    Style {
        flex_direction: FlexDirection::Column,
        min_size: Size::zero(),
        overflow: Axes {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        },
        ..Style::default()
    }
}

fn dialog_body(title: &str, message: &str) -> LayoutBlueprint {
    let mut style = viewport_style();
    // Keep the text at the same width whether a scrollbar is needed or not.
    style.padding.right = LengthPercentage::length(SCROLL_GUTTER);
    let document = LayoutBlueprint::with_children(
        None,
        Style {
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            gap: Size::length(spacing::SM),
            ..Style::default()
        },
        [(title, TITLE_SIZE), (message, MESSAGE_SIZE)]
            .into_iter()
            .filter(|(text, _)| !text.is_empty())
            .map(|(text, font_size)| text_node(text, font_size))
            .collect(),
    );
    LayoutBlueprint::with_children(None, style, vec![document])
}

fn text_node(text: &str, font_size: f32) -> LayoutBlueprint {
    LayoutBlueprint::leaf_with_context(
        None,
        Style::default(),
        RutterContext::Text(TextContext {
            content: text.into(),
            font_size,
        }),
    )
}

fn dialog_actions() -> LayoutBlueprint {
    let action = Style {
        size: Size {
            width: Dimension::length(100.0),
            height: Dimension::length(36.0),
        },
        min_size: Size::zero(),
        ..Style::default()
    };
    LayoutBlueprint::with_children(
        None,
        Style {
            flex_direction: FlexDirection::Row,
            justify_content: Some(JustifyContent::FlexEnd),
            gap: Size::length(spacing::SM),
            flex_shrink: 0.0,
            ..Style::default()
        },
        vec![
            LayoutBlueprint::leaf(None, action.clone()),
            LayoutBlueprint::leaf(None, action),
        ],
    )
}

type Tree = TaffyTree<RutterContext>;

#[derive(Clone, Copy)]
pub(crate) struct CardViewport {
    pub rect: Rect,
    pub document: NodeId,
    pub document_height: f32,
}

impl CardViewport {
    fn get(tree: &Tree, node: NodeId, rect: Rect) -> Option<Self> {
        let document = tree.child_at_index(node, 0).ok()?;
        let layout = tree.layout(document).ok()?;
        Some(Self {
            rect,
            document,
            document_height: layout.location.y + layout.size.height,
        })
    }

    pub fn scroll(self, states: &HashMap<u64, WidgetState>, id: u64) -> ScrollState {
        let mut state = states
            .get(&id)
            .and_then(WidgetState::as_scroll)
            .cloned()
            .unwrap_or_default();
        self.sync_scroll(&mut state);
        state
    }

    pub fn sync_scroll(self, state: &mut ScrollState) {
        state.set_geometry(self.document_height, self.rect.height());
    }

    pub fn document_origin(self, offset: f32) -> Point {
        Point::new(self.rect.left, self.rect.top - offset)
    }

    pub fn thumb(self, state: &ScrollState) -> Option<(f32, f32)> {
        let scroll_range = state.max_offset();
        let height = self.rect.height();
        if scroll_range <= 0.0 || height <= 0.0 || self.rect.width() < SCROLL_GUTTER {
            return None;
        }
        // A short body still needs some track travel even when the ordinary
        // minimum thumb would cover its entire viewport.
        let minimum = 20.0_f32.min(height * 0.8);
        let thumb = (height * state.thumb_ratio()).max(minimum);
        let top = state.offset_y / scroll_range * (height - thumb);
        Some((top, thumb))
    }
}

pub(crate) fn modal_viewport(tree: &Tree, host: NodeId, origin: Point) -> Option<CardViewport> {
    let card = tree.child_at_index(host, 0).ok()?;
    CardViewport::get(tree, card, frame(tree, card, origin)?)
}

pub(crate) struct DialogCard {
    pub rect: Rect,
    pub body: CardViewport,
    pub cancel: Rect,
    pub confirm: Rect,
}

impl DialogCard {
    pub fn get(tree: &Tree, host: NodeId, origin: Point) -> Option<Self> {
        let card = tree.child_at_index(host, 1).ok()?;
        let rect = frame(tree, card, origin)?;
        let origin = Point::new(rect.left, rect.top);
        let body = tree.child_at_index(card, 0).ok()?;
        let actions = tree.child_at_index(card, 1).ok()?;
        let actions_frame = frame(tree, actions, origin)?;
        let actions_origin = Point::new(actions_frame.left, actions_frame.top);
        Some(Self {
            rect,
            body: CardViewport::get(tree, body, frame(tree, body, origin)?)?,
            cancel: frame(tree, tree.child_at_index(actions, 0).ok()?, actions_origin)?,
            confirm: frame(tree, tree.child_at_index(actions, 1).ok()?, actions_origin)?,
        })
    }

    pub fn action(&self, action: DialogAction) -> Rect {
        let mut rect = match action {
            DialogAction::Cancel => self.cancel,
            DialogAction::Confirm => self.confirm,
        };
        if rect.intersect(self.rect) {
            rect
        } else {
            Rect::default()
        }
    }
}

pub(crate) fn frame(tree: &Tree, node: NodeId, origin: Point) -> Option<Rect> {
    let layout = tree.layout(node).ok()?;
    Some(Rect::from_xywh(
        origin.x + layout.location.x,
        origin.y + layout.location.y,
        layout.size.width,
        layout.size.height,
    ))
}
