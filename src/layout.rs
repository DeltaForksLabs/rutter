// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

// ============================================================
// Rutter Framework — layout.rs
// ============================================================

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use cosmic_text::FontSystem;
use taffy::Direction;
use taffy::prelude::*;
use winit::dpi::PhysicalSize;

use crate::engine::widget_state::WidgetState;
use crate::i18n::LayoutDirection;
use crate::render::RichTextRenderer;
use crate::render::kbd::{KbdLayout, min_content_width as kbd_min_content_width};
use crate::render::rich_text::{RichTextDirection, RichTextMetrics, RichTextWidth};
use crate::widget::{CounterValue, Widget};
use crate::widgets::counter::{COUNTER_DEFAULT_HEIGHT, counter_preferred_width};
use crate::widgets::rich_text::OwnedRichTextSpec;
use crate::widgets::table_of_contents::{
    TABLE_OF_CONTENTS_LINK_SIZE, TABLE_OF_CONTENTS_TITLE_SIZE, TableOfContentsEntry,
    TableOfContentsOptions, collect_entries, entry_style, navigation_column_style,
    navigation_entries_style, navigation_header_style, navigation_style,
    root_style as table_of_contents_root_style, viewport_style,
};
use crate::widgets::time::clock_layout_text;

pub(crate) mod field;
pub(crate) mod overlay_card;

#[cfg(test)]
#[path = "../tests/unit/widget_spacing_layout_unit_tests.rs"]
mod widget_spacing_tests;

const ACCORDION_HEADER_H: f32 = 44.0;

pub const OPTION_HEIGHT: f32 = 32.0;
pub const SCROLLBAR_W: f32 = 8.0;
pub const VIRTUAL_GRID_GAP: f32 = 8.0;
pub const VIRTUAL_GRID_PADDING: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub struct TextContext {
    pub content: String,
    pub font_size: f32,
}

/// Intrinsic Counter layout value, compared by numeric mode and float bits.
#[derive(Debug, Clone)]
pub struct CounterContext {
    /// The value formatted to determine the Counter's preferred width.
    pub value: CounterValue,
}

impl PartialEq for CounterContext {
    fn eq(&self, other: &Self) -> bool {
        match (self.value, other.value) {
            (CounterValue::Integer(left), CounterValue::Integer(right)) => left == right,
            // Signed zero has different display widths; identical NaN bits must
            // remain stable so rebuilding an invalid counter does not dirty layout.
            (CounterValue::Float(left), CounterValue::Float(right)) => {
                left.to_bits() == right.to_bits()
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncedLayoutTree {
    node_id: NodeId,
    key: Option<u64>,
    style: Style,
    context: RutterContext,
    children: Vec<SyncedLayoutTree>,
}

impl SyncedLayoutTree {
    pub fn placeholder(node_id: NodeId) -> Self {
        Self {
            node_id,
            key: None,
            style: Style::default(),
            context: RutterContext::None,
            children: Vec::new(),
        }
    }

    pub fn node_id(&self) -> NodeId {
        self.node_id
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum RutterContext {
    #[default]
    None,
    Text(TextContext),
    Counter(CounterContext),
    RichText(OwnedRichTextSpec),
    /// Owned keycap labels in logical reading order.
    Kbd(Vec<String>),
    Breadcrumb(crate::widgets::breadcrumb::BreadcrumbContext),
    Menubar(crate::widgets::menubar::MenubarContext),
    /// Preferred field height, including annotation rows, before constraints.
    Field {
        intrinsic_height: f32,
    },
    Badge(crate::BadgeContext),
    Avatar(crate::AvatarContext),
}

#[derive(Debug, Clone, PartialEq)]
struct LayoutBlueprint {
    key: Option<u64>,
    direction_override: Option<LayoutDirection>,
    style: Style,
    context: RutterContext,
    children: Vec<LayoutBlueprint>,
}

impl LayoutBlueprint {
    fn leaf(key: Option<u64>, style: Style) -> Self {
        Self {
            key,
            direction_override: None,
            style,
            context: RutterContext::None,
            children: Vec::new(),
        }
    }

    fn leaf_with_context(key: Option<u64>, style: Style, context: RutterContext) -> Self {
        Self {
            key,
            direction_override: None,
            style,
            context,
            children: Vec::new(),
        }
    }

    fn with_children(key: Option<u64>, style: Style, children: Vec<Self>) -> Self {
        Self {
            key,
            direction_override: None,
            style,
            context: RutterContext::None,
            children,
        }
    }

    fn from_widget<'a, Msg>(widget: &Widget<'a, Msg>) -> Self {
        let mut path = Vec::new();
        Self::from_widget_with_path(widget, &mut path)
    }

    fn from_widget_with_direction<'a, Msg>(
        widget: &Widget<'a, Msg>,
        direction: LayoutDirection,
    ) -> Self {
        let mut blueprint = Self::from_widget(widget);
        blueprint.apply_direction(direction);
        blueprint
    }

    fn apply_direction(&mut self, direction: LayoutDirection) {
        let direction = self.direction_override.unwrap_or(direction);
        self.style.direction = direction.into();
        for child in &mut self.children {
            child.apply_direction(direction);
        }
    }

    fn from_widget_with_path<'a, Msg>(widget: &Widget<'a, Msg>, path: &mut Vec<usize>) -> Self {
        match widget {
            Widget::Disabled { child } => Self::from_widget_with_path(child, path),
            Widget::DirectionProvider { direction, child } => {
                let mut blueprint = Self::from_widget_with_path(child, path);
                // Transparent nested providers can share a single layout node.
                // The innermost provider owns that node.
                blueprint.direction_override.get_or_insert(*direction);
                blueprint
            }
            Widget::Column { children, style } => {
                let style = Style {
                    flex_direction: FlexDirection::Column,
                    ..style.clone()
                };
                let children = children
                    .iter()
                    .enumerate()
                    .map(|(index, child)| {
                        path.push(index);
                        let blueprint = Self::from_widget_with_path(child, path);
                        path.pop();
                        blueprint
                    })
                    .collect();
                Self::with_children(None, style, children)
            }
            Widget::Row { children, style } => {
                let style = Style {
                    flex_direction: FlexDirection::Row,
                    ..style.clone()
                };
                let children = children
                    .iter()
                    .enumerate()
                    .map(|(index, child)| {
                        path.push(index);
                        let blueprint = Self::from_widget_with_path(child, path);
                        path.pop();
                        blueprint
                    })
                    .collect();
                Self::with_children(None, style, children)
            }
            Widget::Container { child, style, .. } => {
                path.push(0);
                let child = Self::from_widget_with_path(child, path);
                path.pop();
                Self::with_children(None, style.clone(), vec![child])
            }
            Widget::PointerRegion { child, style, .. }
            | Widget::PointerRegionWith { child, style, .. } => {
                path.push(0);
                let child = Self::from_widget_with_path(child, path);
                path.pop();
                Self::with_children(
                    Some(widget.resolved_id(path).unwrap()),
                    style.clone(),
                    vec![child],
                )
            }
            Widget::ScrollView { child, style, .. } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                path.push(0);
                let mut child = Self::from_widget_with_path(child, path);
                path.pop();
                // Vertical documents must not be stretched to a row viewport's
                // height or shrunk into a column viewport's available height.
                if matches!(
                    style.flex_direction,
                    FlexDirection::Row | FlexDirection::RowReverse
                ) {
                    if matches!(child.style.align_self, None | Some(AlignSelf::Stretch)) {
                        child.style.align_self = Some(AlignSelf::FlexStart);
                    }
                } else {
                    child.style.flex_shrink = 0.0;
                }
                Self::with_children(Some(resolved_id), style.clone(), vec![child])
            }
            Widget::TableOfContents {
                child,
                style,
                title,
                options,
                ..
            } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                let navigation = table_of_contents_navigation(title, child, options);
                path.push(0);
                let mut content = Self::from_widget_with_path(child, path);
                path.pop();
                // Keep the document at its intrinsic height so the viewport can scroll it.
                content.style.flex_shrink = 0.0;
                let viewport = Self::with_children(None, viewport_style(style), vec![content]);
                Self::with_children(
                    Some(resolved_id),
                    table_of_contents_root_style(style),
                    vec![navigation, viewport],
                )
            }
            Widget::Tooltip { child, style, .. } | Widget::TooltipWithKbd { child, style, .. } => {
                path.push(0);
                let child = Self::from_widget_with_path(child, path);
                path.pop();
                Self::with_children(None, style.clone(), vec![child])
            }
            Widget::ContextMenu { child, style, .. }
            | Widget::ContextMenuWith { child, style, .. } => {
                path.push(0);
                let child = Self::from_widget_with_path(child, path);
                path.pop();
                Self::with_children(
                    Some(widget.resolved_id(path).unwrap()),
                    style.clone(),
                    vec![child],
                )
            }
            Widget::Popover {
                anchor,
                content,
                open,
                style,
                popup_style,
                ..
            } => {
                path.push(0);
                let anchor = Self::from_widget_with_path(anchor, path);
                path.pop();

                let popup = if *open {
                    path.push(1);
                    let content = Self::from_widget_with_path(content, path);
                    path.pop();
                    Self::with_children(
                        None,
                        Style {
                            position: Position::Absolute,
                            ..popup_style.clone()
                        },
                        vec![content],
                    )
                } else {
                    Self::leaf(
                        None,
                        Style {
                            position: Position::Absolute,
                            size: Size::zero(),
                            ..popup_style.clone()
                        },
                    )
                };

                Self::with_children(
                    Some(widget.resolved_id(path).unwrap()),
                    style.clone(),
                    vec![anchor, popup],
                )
            }
            Widget::Accordion {
                child,
                style,
                expanded,
                ..
            } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                let mut style = style.clone();
                style.padding.top = LengthPercentage::length(ACCORDION_HEADER_H);
                if *expanded {
                    path.push(0);
                    let child = Self::from_widget_with_path(child, path);
                    path.pop();
                    Self::with_children(Some(resolved_id), style, vec![child])
                } else {
                    style.size.height = Dimension::length(ACCORDION_HEADER_H);
                    Self::leaf(Some(resolved_id), style)
                }
            }
            Widget::Drawer {
                open,
                options,
                child,
                ..
            } => {
                let id = widget.resolved_id(path);
                let mut host = drawer_fill_style();
                if !open {
                    host.display = Display::None;
                    return Self::leaf(id, host);
                }
                path.push(0);
                let content = Self::from_widget_with_path(child, path);
                path.pop();
                let (panel, body) = drawer_panel_styles(*options);
                let body = Self::with_children(None, body, vec![content]);
                let panel = Self::with_children(None, panel, vec![body]);
                Self::with_children(id, host, vec![panel])
            }
            Widget::Modal {
                child,
                style,
                visible,
                ..
            } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                if *visible {
                    path.push(0);
                    let child = Self::from_widget_with_path(child, path);
                    path.pop();
                    overlay_card::modal(resolved_id, overlay_style(style), child)
                } else {
                    Self::leaf(
                        Some(resolved_id),
                        Style {
                            size: Size::zero(),
                            ..style.clone()
                        },
                    )
                }
            }
            Widget::Dialog {
                child,
                style,
                visible,
                title,
                message,
                position,
                ..
            } => {
                let resolved_id = widget.resolved_id(path).unwrap();
                if *visible {
                    path.push(0);
                    let mut child = Self::from_widget_with_path(child, path);
                    path.pop();
                    // The legacy child was never painted by Dialog. Keep its
                    // widget path but exclude it from the built-in card layout.
                    child.style.display = Display::None;
                    overlay_card::dialog(
                        resolved_id,
                        overlay_style(style),
                        child,
                        *position,
                        title,
                        message,
                    )
                } else {
                    Self::leaf(
                        Some(resolved_id),
                        Style {
                            size: Size::zero(),
                            ..style.clone()
                        },
                    )
                }
            }
            Widget::ButtonContent { child, style, .. } => {
                path.push(0);
                let child = Self::from_widget_with_path(child, path);
                path.pop();
                Self::with_children(None, style.clone(), vec![child])
            }
            Widget::Select { style, .. } | Widget::SelectWith { style, .. } => {
                Self::field(widget, path, style, 40.0)
            }
            Widget::TextInput { style, .. }
            | Widget::TextInputWith { style, .. }
            | Widget::TextInputWithKbd { style, .. }
            | Widget::TextArea { style, .. }
            | Widget::TextAreaWith { style, .. }
            | Widget::ComboBox { style, .. }
            | Widget::ComboBoxWith { style, .. } => {
                let body_height = if matches!(
                    widget,
                    Widget::TextArea { .. } | Widget::TextAreaWith { .. }
                ) {
                    120.0
                } else {
                    40.0
                };
                Self::field(widget, path, style, body_height)
            }
            Widget::Custom { style, .. } => {
                Self::leaf(Some(widget.resolved_id(path).unwrap()), style.clone())
            }
            Widget::Counter { config, style, .. } => Self::leaf_with_context(
                Some(widget.resolved_id(path).unwrap()),
                style.clone(),
                RutterContext::Counter(CounterContext {
                    value: config.value(),
                }),
            ),
            Widget::Clock {
                time_zone,
                config,
                style,
                ..
            } => Self::leaf_with_context(
                Some(widget.resolved_id(path).unwrap()),
                style.clone(),
                RutterContext::Text(TextContext {
                    content: clock_layout_text(*time_zone, config.format()),
                    font_size: config.font_size(),
                }),
            ),
            Widget::Text {
                content,
                style,
                size,
                ..
            } => Self::leaf_with_context(
                None,
                style.clone(),
                RutterContext::Text(TextContext {
                    content: content.clone(),
                    font_size: *size,
                }),
            ),
            Widget::Heading {
                content,
                level,
                style,
                ..
            } => Self::leaf_with_context(
                None,
                style.clone(),
                RutterContext::Text(TextContext {
                    content: content.clone(),
                    font_size: level.font_size(),
                }),
            ),
            Widget::RichText { content, style } => Self::leaf_with_context(
                None,
                style.clone(),
                RutterContext::RichText(content.to_owned_spec()),
            ),
            Widget::Kbd { keys, style } => Self::leaf_with_context(
                None,
                style.clone(),
                RutterContext::Kbd(
                    keys.labels()
                        .iter()
                        .map(|label| (*label).to_owned())
                        .collect(),
                ),
            ),
            Widget::Badge { badge, style, .. } => Self::leaf_with_context(
                Some(widget.resolved_id(path).unwrap()),
                crate::widgets::badge::layout_style(style, badge.is_interactive()),
                RutterContext::Badge(crate::BadgeContext::new(badge)),
            ),
            Widget::Avatar { avatar, style, .. } => Self::leaf_with_context(
                Some(widget.resolved_id(path).unwrap()),
                style.clone(),
                RutterContext::Avatar(crate::AvatarContext {
                    diameter: avatar.diameter(),
                    slots: 1,
                }),
            ),
            Widget::AvatarGroup { group, style, .. } => Self::leaf_with_context(
                Some(widget.resolved_id(path).unwrap()),
                style.clone(),
                RutterContext::Avatar(group.context()),
            ),
            Widget::Menubar { model, style, .. } => {
                let mut style = style.clone();
                if style.min_size.width == Dimension::auto() {
                    style.min_size.width = Dimension::length(0.0);
                }
                Self::leaf_with_context(
                    Some(widget.resolved_id(path).unwrap()),
                    style,
                    RutterContext::Menubar(crate::widgets::menubar::MenubarContext::new(model)),
                )
            }
            Widget::Breadcrumb {
                model,
                options,
                style,
                ..
            } => {
                let mut style = style.clone();
                // A flex row may constrain this leaf independently of the window.
                // Its intrinsic minimum is a stacked path, not unbroken text.
                if style.min_size.width == Dimension::auto() {
                    style.min_size.width = Dimension::length(0.0);
                }
                Self::leaf_with_context(
                    Some(widget.resolved_id(path).unwrap()),
                    style,
                    RutterContext::Breadcrumb(crate::widgets::breadcrumb::BreadcrumbContext::new(
                        model, options,
                    )),
                )
            }
            Widget::Button { style, .. }
            | Widget::Checkbox { style, .. }
            | Widget::CheckboxWith { style, .. }
            | Widget::Divider { style, .. }
            | Widget::Image { style, .. }
            | Widget::Radio { style, .. }
            | Widget::RadioWith { style, .. }
            | Widget::Spacer { style, .. }
            | Widget::Switch { style, .. }
            | Widget::SwitchWith { style, .. } => Self::leaf(None, style.clone()),
            Widget::ProgressBar { style, .. }
            | Widget::Spinner { style, .. }
            | Widget::TabBar { style, .. }
            | Widget::TabBarWith { style, .. }
            | Widget::TabBarConfigured { style, .. }
            | Widget::DropdownMenu { style, .. }
            | Widget::SearchBar { style, .. }
            | Widget::SearchBarWith { style, .. }
            | Widget::Slider { style, .. }
            | Widget::SliderWith { style, .. }
            | Widget::CarouselView { style, .. }
            | Widget::CarouselViewWith { style, .. }
            | Widget::InteractiveCarouselViewWith { style, .. }
            | Widget::VirtualListWith { style, .. }
            | Widget::VirtualListContentWith { style, .. }
            | Widget::InteractiveVirtualListContentWith { style, .. }
            | Widget::VirtualGridWith { style, .. }
            | Widget::VirtualGridContentWith { style, .. }
            | Widget::InteractiveVirtualGridContentWith { style, .. }
            | Widget::InteractiveCarouselView { style, .. }
            | Widget::Table { style, .. }
            | Widget::FileTree { style, .. }
            | Widget::VirtualList { style, .. }
            | Widget::VirtualListContent { style, .. }
            | Widget::InteractiveVirtualListContent { style, .. }
            | Widget::VirtualListWithSelection { style, .. }
            | Widget::VirtualListContentWithSelection { style, .. }
            | Widget::VirtualGrid { style, .. } => {
                Self::leaf(Some(widget.resolved_id(path).unwrap()), style.clone())
            }
            Widget::VirtualGridContent { style, .. }
            | Widget::InteractiveVirtualGridContent { style, .. }
            | Widget::VirtualGridWithSelection { style, .. }
            | Widget::VirtualGridContentWithSelection { style, .. } => {
                Self::leaf(Some(widget.resolved_id(path).unwrap()), style.clone())
            }
            Widget::Toast { .. } | Widget::ToastWith { .. } => Self::leaf(
                Some(widget.resolved_id(path).unwrap()),
                Style {
                    size: Size::zero(),
                    ..Default::default()
                },
            ),
        }
    }

    fn field<Msg>(
        widget: &Widget<'_, Msg>,
        path: &[usize],
        style: &Style,
        body_height: f32,
    ) -> Self {
        let insets = field::FieldInsets::for_widget(widget);
        Self::leaf_with_context(
            Some(widget.resolved_id(path).unwrap()),
            insets.reserve(style),
            RutterContext::Field {
                intrinsic_height: insets.intrinsic_height(body_height),
            },
        )
    }
}

fn table_of_contents_navigation<Msg>(
    title: &str,
    document: &Widget<'_, Msg>,
    options: &TableOfContentsOptions<Msg>,
) -> LayoutBlueprint {
    let has_accordion = options.is_accordion();
    let mut children = vec![table_of_contents_text(title, has_accordion)];
    if options.is_expanded() {
        let entries = collect_entries(document);
        if !entries.is_empty() {
            children.push(table_of_contents_entries(
                entries,
                options.columns(),
                has_accordion,
            ));
        }
    }
    LayoutBlueprint::with_children(None, navigation_style(has_accordion), children)
}

fn table_of_contents_text(content: &str, has_accordion: bool) -> LayoutBlueprint {
    LayoutBlueprint::leaf_with_context(
        None,
        navigation_header_style(has_accordion),
        RutterContext::Text(TextContext {
            content: content.to_owned(),
            font_size: TABLE_OF_CONTENTS_TITLE_SIZE,
        }),
    )
}

fn table_of_contents_entries(
    entries: Vec<TableOfContentsEntry>,
    columns: usize,
    has_accordion: bool,
) -> LayoutBlueprint {
    let columns = table_of_contents_entry_columns(entries, columns);
    LayoutBlueprint::with_children(None, navigation_entries_style(has_accordion), columns)
}

fn table_of_contents_entry_columns(
    entries: Vec<TableOfContentsEntry>,
    columns: usize,
) -> Vec<LayoutBlueprint> {
    let column_count = columns.max(1).min(entries.len());
    let base_size = entries.len() / column_count;
    let larger_columns = entries.len() % column_count;
    let mut remaining = entries.as_slice();
    (0..column_count)
        .map(|index| {
            let size = base_size + usize::from(index < larger_columns);
            let (column, rest) = remaining.split_at(size);
            remaining = rest;
            table_of_contents_entry_column(column)
        })
        .collect()
}

fn table_of_contents_entry_column(entries: &[TableOfContentsEntry]) -> LayoutBlueprint {
    let children = entries
        .iter()
        .cloned()
        .map(table_of_contents_entry)
        .collect();
    LayoutBlueprint::with_children(None, navigation_column_style(), children)
}

fn table_of_contents_entry(entry: TableOfContentsEntry) -> LayoutBlueprint {
    let visual_depth = entry.visual_depth();
    LayoutBlueprint::leaf_with_context(
        None,
        entry_style(visual_depth),
        RutterContext::Text(TextContext {
            content: entry.display_title(),
            font_size: TABLE_OF_CONTENTS_LINK_SIZE,
        }),
    )
}

pub fn build_taffy_tree<'a, Msg>(
    taffy: &mut TaffyTree<RutterContext>,
    widget: &Widget<'a, Msg>,
    _fs: Rc<RefCell<FontSystem>>,
    widget_states: &HashMap<u64, WidgetState>,
) -> NodeId {
    build_taffy_tree_with_direction(
        taffy,
        widget,
        _fs,
        widget_states,
        LayoutDirection::default(),
    )
}

/// Builds a Taffy tree and applies one global layout direction.
///
/// The font-system argument is retained for compatibility; measurement uses
/// the renderer supplied to [`compute_layout`], without borrowing this system.
///
/// # Example
/// ```rust
/// # use std::{cell::RefCell, collections::HashMap, rc::Rc};
/// # use cosmic_text::FontSystem;
/// # use rutter::{LayoutDirection, Widget};
/// # use rutter::layout::{RutterContext, build_taffy_tree_with_direction};
/// # use rutter::engine::widget_state::WidgetState;
/// # use taffy::prelude::{Style, TaffyTree};
/// let mut taffy = TaffyTree::<RutterContext>::new();
/// let states = HashMap::<u64, WidgetState>::new();
/// let widget: Widget<'static, ()> = Widget::Spacer { style: Style::default() };
/// let root = build_taffy_tree_with_direction(
///     &mut taffy,
///     &widget,
///     Rc::new(RefCell::new(FontSystem::new())),
///     &states,
///     LayoutDirection::Rtl,
/// );
/// assert_eq!(taffy.style(root).unwrap().direction, taffy::style::Direction::Rtl);
/// ```
pub fn build_taffy_tree_with_direction<'a, Msg>(
    taffy: &mut TaffyTree<RutterContext>,
    widget: &Widget<'a, Msg>,
    _fs: Rc<RefCell<FontSystem>>,
    _widget_states: &HashMap<u64, WidgetState>,
    direction: LayoutDirection,
) -> NodeId {
    build_layout_tree(taffy, widget, direction)
}

// Virtual-item rendering must not allocate a dummy font system or reborrow the
// engine's system, which is already mutably borrowed for the draw traversal.
pub(crate) fn build_layout_tree<Msg>(
    taffy: &mut TaffyTree<RutterContext>,
    widget: &Widget<'_, Msg>,
    direction: LayoutDirection,
) -> NodeId {
    let blueprint = LayoutBlueprint::from_widget_with_direction(widget, direction);
    mount_layout_blueprint(taffy, &blueprint).node_id
}

pub fn sync_taffy_tree<'a, Msg>(
    taffy: &mut TaffyTree<RutterContext>,
    tree: &mut SyncedLayoutTree,
    widget: &Widget<'a, Msg>,
    widget_states: &HashMap<u64, WidgetState>,
) -> NodeId {
    sync_taffy_tree_with_direction(
        taffy,
        tree,
        widget,
        widget_states,
        LayoutDirection::default(),
    )
}

/// Syncs a reusable Taffy tree and applies one global layout direction.
///
/// # Example
/// ```rust
/// # use std::collections::HashMap;
/// # use rutter::{LayoutDirection, Widget};
/// # use rutter::layout::{RutterContext, SyncedLayoutTree, sync_taffy_tree_with_direction};
/// # use rutter::engine::widget_state::WidgetState;
/// # use taffy::prelude::{Style, TaffyTree};
/// let mut taffy = TaffyTree::<RutterContext>::new();
/// let root = taffy.new_leaf(Style::default()).unwrap();
/// let mut tree = SyncedLayoutTree::placeholder(root);
/// let states = HashMap::<u64, WidgetState>::new();
/// let widget: Widget<'static, ()> = Widget::Spacer { style: Style::default() };
/// sync_taffy_tree_with_direction(&mut taffy, &mut tree, &widget, &states, LayoutDirection::Rtl);
/// assert_eq!(taffy.style(root).unwrap().direction, taffy::style::Direction::Rtl);
/// ```
pub fn sync_taffy_tree_with_direction<'a, Msg>(
    taffy: &mut TaffyTree<RutterContext>,
    tree: &mut SyncedLayoutTree,
    widget: &Widget<'a, Msg>,
    _widget_states: &HashMap<u64, WidgetState>,
    direction: LayoutDirection,
) -> NodeId {
    let blueprint = LayoutBlueprint::from_widget_with_direction(widget, direction);
    sync_layout_blueprint(taffy, tree, &blueprint);
    tree.node_id()
}

fn mount_layout_blueprint(
    taffy: &mut TaffyTree<RutterContext>,
    blueprint: &LayoutBlueprint,
) -> SyncedLayoutTree {
    let node_id = match &blueprint.context {
        RutterContext::None => taffy.new_leaf(blueprint.style.clone()).unwrap(),
        _ => taffy
            .new_leaf_with_context(blueprint.style.clone(), blueprint.context.clone())
            .unwrap(),
    };

    let children: Vec<_> = blueprint
        .children
        .iter()
        .map(|child| mount_layout_blueprint(taffy, child))
        .collect();

    if !children.is_empty() {
        let child_ids: Vec<_> = children.iter().map(|child| child.node_id).collect();
        taffy.set_children(node_id, &child_ids).unwrap();
    }

    SyncedLayoutTree {
        node_id,
        key: blueprint.key,
        style: blueprint.style.clone(),
        context: blueprint.context.clone(),
        children,
    }
}

fn sync_layout_blueprint(
    taffy: &mut TaffyTree<RutterContext>,
    tree: &mut SyncedLayoutTree,
    blueprint: &LayoutBlueprint,
) {
    if tree.style != blueprint.style {
        taffy
            .set_style(tree.node_id, blueprint.style.clone())
            .unwrap();
        tree.style = blueprint.style.clone();
    }

    if tree.context != blueprint.context {
        taffy
            .set_node_context(tree.node_id, clone_context(&blueprint.context))
            .unwrap();
        tree.context = blueprint.context.clone();
    }

    tree.key = blueprint.key;
    sync_layout_children(taffy, tree, &blueprint.children);
}

fn sync_layout_children(
    taffy: &mut TaffyTree<RutterContext>,
    tree: &mut SyncedLayoutTree,
    blueprints: &[LayoutBlueprint],
) {
    let old_child_ids: Vec<_> = tree.children.iter().map(|child| child.node_id).collect();
    let old_children = std::mem::take(&mut tree.children);
    let mut keyed_children: HashMap<u64, VecDeque<SyncedLayoutTree>> = HashMap::new();
    let mut unkeyed_children = VecDeque::new();

    for child in old_children {
        if let Some(key) = child.key {
            keyed_children.entry(key).or_default().push_back(child);
        } else {
            unkeyed_children.push_back(child);
        }
    }

    let mut new_children = Vec::with_capacity(blueprints.len());
    for blueprint in blueprints {
        let existing_child = match blueprint.key {
            Some(key) => keyed_children
                .get_mut(&key)
                .and_then(|children| children.pop_front()),
            None => unkeyed_children.pop_front(),
        };

        let child = match existing_child {
            Some(mut child) => {
                sync_layout_blueprint(taffy, &mut child, blueprint);
                child
            }
            None => mount_layout_blueprint(taffy, blueprint),
        };
        new_children.push(child);
    }

    let new_child_ids: Vec<_> = new_children.iter().map(|child| child.node_id).collect();
    if old_child_ids != new_child_ids {
        taffy.set_children(tree.node_id, &new_child_ids).unwrap();
    }

    for queue in keyed_children.into_values() {
        for child in queue {
            remove_layout_subtree(taffy, child);
        }
    }
    for child in unkeyed_children {
        remove_layout_subtree(taffy, child);
    }

    tree.children = new_children;
}

fn remove_layout_subtree(taffy: &mut TaffyTree<RutterContext>, tree: SyncedLayoutTree) {
    for child in tree.children {
        remove_layout_subtree(taffy, child);
    }
    taffy.remove(tree.node_id).unwrap();
}

fn clone_context(context: &RutterContext) -> Option<RutterContext> {
    match context {
        RutterContext::None => None,
        _ => Some(context.clone()),
    }
}

/// Computes the current Taffy tree while reusing rich-text font resources.
///
/// The font-system argument is retained for compatibility and is not borrowed.
/// Text measurement uses `rich_text_renderer`, as does widget painting.
///
/// Example:
///
/// ```rust
/// use std::{cell::RefCell, rc::Rc};
/// use cosmic_text::FontSystem;
/// use rutter::layout::{RutterContext, compute_layout};
/// use rutter::render::RichTextRenderer;
/// use taffy::{Style, TaffyTree};
/// use winit::dpi::PhysicalSize;
///
/// let mut taffy = TaffyTree::<RutterContext>::new();
/// let root = taffy.new_leaf(Style::default())?;
/// let fonts = Rc::new(RefCell::new(FontSystem::new()));
/// let rich_text_renderer = RichTextRenderer::default();
/// compute_layout(&mut taffy, root, PhysicalSize::new(320, 200), fonts, &rich_text_renderer);
/// # Ok::<(), taffy::TaffyError>(())
/// ```
pub fn compute_layout(
    taffy: &mut TaffyTree<RutterContext>,
    root: NodeId,
    size: PhysicalSize<u32>,
    _fs_rc: Rc<RefCell<FontSystem>>,
    rich_text_renderer: &RichTextRenderer,
) {
    compute_layout_with_renderer(taffy, root, size, rich_text_renderer);
}

pub(crate) fn compute_layout_with_renderer(
    taffy: &mut TaffyTree<RutterContext>,
    root: NodeId,
    size: PhysicalSize<u32>,
    rich_text_renderer: &RichTextRenderer,
) {
    prepare_breadcrumb_metrics(taffy, root, rich_text_renderer);
    let available = Size {
        width: AvailableSpace::Definite(size.width as f32),
        height: AvailableSpace::Definite(size.height as f32),
    };
    taffy
        .compute_layout_with_measure(root, available, |known, available, _, context, style| {
            match context {
                Some(RutterContext::Text(text)) => {
                    measure_plain_text(text, known, available, style.direction, rich_text_renderer)
                }
                Some(RutterContext::Counter(counter)) => measure_counter(counter, known),
                Some(RutterContext::Badge(context)) => {
                    let direction = if style.direction == Direction::Rtl {
                        LayoutDirection::Rtl
                    } else {
                        LayoutDirection::Ltr
                    };
                    let measured = context.measure(rich_text_renderer, direction);
                    Size {
                        width: known.width.unwrap_or_else(|| match available.width {
                            AvailableSpace::Definite(width) => measured.width.min(width.max(0.0)),
                            AvailableSpace::MinContent => 0.0,
                            AvailableSpace::MaxContent => measured.width,
                        }),
                        height: known.height.unwrap_or(measured.height),
                    }
                }
                Some(RutterContext::Avatar(context)) => {
                    let width = known.width.unwrap_or_else(|| match available.width {
                        AvailableSpace::Definite(width) => {
                            width.max(0.0).min(context.preferred_width())
                        }
                        AvailableSpace::MinContent => context.diameter,
                        AvailableSpace::MaxContent => context.preferred_width(),
                    });
                    Size {
                        width,
                        height: known.height.unwrap_or(context.height(width)),
                    }
                }
                Some(RutterContext::Menubar(context)) => Size {
                    width: known.width.unwrap_or_else(|| match available.width {
                        AvailableSpace::Definite(width) => width.min(context.preferred_width()),
                        AvailableSpace::MinContent => 32.0,
                        AvailableSpace::MaxContent => context.preferred_width(),
                    }),
                    height: known.height.unwrap_or(context.height),
                },
                Some(RutterContext::Breadcrumb(context)) => {
                    let width = known.width.unwrap_or_else(|| match available.width {
                        AvailableSpace::Definite(width) => width.min(context.preferred_width()),
                        AvailableSpace::MinContent => 32.0,
                        AvailableSpace::MaxContent => context.preferred_width(),
                    });
                    Size {
                        width,
                        height: known.height.unwrap_or(context.plan(width).height),
                    }
                }
                Some(RutterContext::Field { intrinsic_height }) => Size {
                    width: known.width.unwrap_or(0.0),
                    height: known.height.unwrap_or(*intrinsic_height),
                },
                Some(RutterContext::RichText(content)) => measure_rich_text(
                    content,
                    known,
                    available,
                    style.direction,
                    rich_text_renderer,
                ),
                Some(RutterContext::Kbd(labels)) => {
                    measure_kbd(labels, available.width, style.direction, rich_text_renderer)
                }
                Some(RutterContext::None) | None => Size::ZERO,
            }
        })
        .unwrap();
}

fn prepare_breadcrumb_metrics(
    taffy: &mut TaffyTree<RutterContext>,
    node: NodeId,
    renderer: &RichTextRenderer,
) {
    let direction = match taffy.style(node).map(|style| style.direction) {
        Ok(Direction::Rtl) => LayoutDirection::Rtl,
        _ => LayoutDirection::Ltr,
    };
    if let Some(RutterContext::Breadcrumb(context)) = taffy.get_node_context_mut(node) {
        context.measure(renderer, direction);
    }
    if let Some(RutterContext::Menubar(context)) = taffy.get_node_context_mut(node) {
        context.measure(renderer, direction);
    }
    if let Ok(children) = taffy.children(node) {
        for child in children {
            prepare_breadcrumb_metrics(taffy, child, renderer);
        }
    }
}

fn measure_counter(counter: &CounterContext, known: Size<Option<f32>>) -> Size<f32> {
    let height = known.height.unwrap_or(COUNTER_DEFAULT_HEIGHT);
    Size {
        width: known
            .width
            .unwrap_or_else(|| counter_preferred_width(counter.value, height)),
        height,
    }
}

fn measure_kbd(
    labels: &[String],
    available_width: AvailableSpace,
    direction: Direction,
    renderer: &RichTextRenderer,
) -> Size<f32> {
    if labels.is_empty() {
        return Size::ZERO;
    }
    let direction = match direction {
        Direction::Ltr => LayoutDirection::Ltr,
        Direction::Rtl => LayoutDirection::Rtl,
    };
    // Taffy has already removed padding/border from definite available space;
    // `known.width` would instead include those insets.
    let max_width = match available_width {
        AvailableSpace::Definite(width) => width,
        AvailableSpace::MinContent => kbd_min_content_width(renderer, direction),
        AvailableSpace::MaxContent => f32::INFINITY,
    };
    let layout = KbdLayout::from_labels(
        renderer,
        labels.iter().map(String::as_str),
        direction,
        max_width,
    );
    Size {
        width: layout.width,
        height: layout.height,
    }
}

fn measure_plain_text(
    text: &TextContext,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
    direction: Direction,
    renderer: &RichTextRenderer,
) -> Size<f32> {
    let width = known
        .width
        .map(AvailableSpace::Definite)
        .unwrap_or(available.width);
    let measured = renderer.measure_plain(
        &text.content,
        text.font_size,
        rich_text_width(width),
        rich_text_direction(direction),
    );
    Size {
        width: known.width.unwrap_or(measured.width),
        height: known.height.unwrap_or(measured.height),
    }
}

fn measure_rich_text(
    content: &OwnedRichTextSpec,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
    direction: Direction,
    renderer: &RichTextRenderer,
) -> Size<f32> {
    let metrics = renderer.measure(
        content,
        rich_text_width(available.width),
        rich_text_direction(direction),
    );
    apply_known_rich_text_size(known, metrics)
}

fn rich_text_width(available: AvailableSpace) -> RichTextWidth {
    match available {
        AvailableSpace::Definite(width) => RichTextWidth::Definite(width),
        AvailableSpace::MinContent => RichTextWidth::MinContent,
        AvailableSpace::MaxContent => RichTextWidth::MaxContent,
    }
}

fn rich_text_direction(direction: Direction) -> RichTextDirection {
    match direction {
        Direction::Rtl => RichTextDirection::RightToLeft,
        Direction::Ltr => RichTextDirection::LeftToRight,
    }
}

fn apply_known_rich_text_size(known: Size<Option<f32>>, measured: RichTextMetrics) -> Size<f32> {
    Size {
        width: known.width.unwrap_or(measured.width),
        height: known.height.unwrap_or(measured.height),
    }
}

fn drawer_fill_style() -> Style {
    Style {
        position: Position::Absolute,
        inset: Rect::zero(),
        flex_direction: FlexDirection::Column,
        ..Style::default()
    }
}

fn drawer_panel_styles(options: crate::DrawerOptions<'_>) -> (Style, Style) {
    use crate::DrawerSide;
    let mut panel = drawer_fill_style();
    let mut body = drawer_fill_style();
    if options.floating {
        panel.inset = Rect::percent(options.edge_gap_fraction());
    }
    let extent = Dimension::percent(options.panel_fraction());
    let handle = LengthPercentageAuto::length(if options.swipe_handle {
        crate::widget::drawer::HANDLE_DEPTH
    } else {
        0.0
    });
    if options.side.vertical() {
        panel.size.height = extent;
    } else {
        panel.size.width = extent;
    }
    match options.side {
        DrawerSide::Left => {
            panel.inset.right = LengthPercentageAuto::auto();
            body.inset.right = handle;
        }
        DrawerSide::Right => {
            panel.inset.left = LengthPercentageAuto::auto();
            body.inset.left = handle;
        }
        DrawerSide::Top => {
            panel.inset.bottom = LengthPercentageAuto::auto();
            body.inset.bottom = handle;
        }
        DrawerSide::Bottom => {
            panel.inset.top = LengthPercentageAuto::auto();
            body.inset.top = handle;
        }
    }
    (panel, body)
}

fn overlay_style(style: &Style) -> Style {
    let mut overlay = style.clone();
    overlay.position = Position::Absolute;
    overlay.inset = Rect {
        left: LengthPercentageAuto::length(0.0),
        right: LengthPercentageAuto::length(0.0),
        top: LengthPercentageAuto::length(0.0),
        bottom: LengthPercentageAuto::length(0.0),
    };
    overlay.size = Size {
        width: Dimension::percent(1.0),
        height: Dimension::percent(1.0),
    };
    overlay
}

#[cfg(test)]
mod tests {
    use super::*;
    use taffy::style::Direction;

    fn empty_states() -> HashMap<u64, WidgetState> {
        HashMap::new()
    }

    fn fs() -> Rc<RefCell<FontSystem>> {
        Rc::new(RefCell::new(FontSystem::new()))
    }

    fn sync_tree<'a>(
        taffy: &mut TaffyTree<RutterContext>,
        tree: &mut SyncedLayoutTree,
        widget: &Widget<'a, ()>,
    ) {
        sync_taffy_tree(taffy, tree, widget, &empty_states());
    }

    fn sync_tree_with_direction<'a>(
        taffy: &mut TaffyTree<RutterContext>,
        tree: &mut SyncedLayoutTree,
        widget: &Widget<'a, ()>,
        direction: LayoutDirection,
    ) {
        sync_taffy_tree_with_direction(taffy, tree, widget, &empty_states(), direction);
    }

    fn text(content: &str, size: f32) -> Widget<'static, ()> {
        Widget::Text {
            content: content.to_string(),
            style: Style::default(),
            color: None,
            size,
        }
    }

    #[test]
    fn counter_context_equality_preserves_numeric_mode_and_float_bits() {
        let float_context = |value| CounterContext {
            value: CounterValue::Float(value),
        };
        let integer_context = |value| CounterContext {
            value: CounterValue::Integer(value),
        };

        assert_eq!(integer_context(i64::MAX), integer_context(i64::MAX));
        assert_ne!(integer_context(i64::MAX), integer_context(i64::MAX - 1));
        assert_ne!(integer_context(0), float_context(0.0));
        assert_ne!(float_context(-0.0), float_context(0.0));

        let nan_bits = 0x7ff8_0000_0000_0001;
        assert_eq!(
            float_context(f64::from_bits(nan_bits)),
            float_context(f64::from_bits(nan_bits)),
        );
        assert_ne!(
            float_context(f64::from_bits(nan_bits)),
            float_context(f64::from_bits(nan_bits + 1)),
        );
    }

    #[test]
    fn counter_signed_zero_update_invalidates_intrinsic_width() {
        let counter_row = |value| Widget::Row {
            children: vec![
                Widget::counter(value, -1.0, 1.0, 0.25, |_| (), Style::default(), "Amount")
                    .with_id(17),
            ],
            style: Style::default(),
        };
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        let mut tree = SyncedLayoutTree::placeholder(root);
        let font_system = fs();
        let renderer = RichTextRenderer::default();

        sync_tree(&mut taffy, &mut tree, &counter_row(0.0));
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(300, 100),
            font_system.clone(),
            &renderer,
        );
        let counter_node = tree.children[0].node_id;
        let positive_width = taffy.layout(counter_node).unwrap().size.width;

        sync_tree(&mut taffy, &mut tree, &counter_row(-0.0));
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(300, 100),
            font_system,
            &renderer,
        );

        assert_eq!(tree.children[0].node_id, counter_node);
        assert_eq!(
            taffy.get_node_context(counter_node),
            Some(&RutterContext::Counter(CounterContext {
                value: CounterValue::Float(-0.0),
            })),
        );
        assert!(taffy.layout(counter_node).unwrap().size.width > positive_width);
    }

    #[test]
    fn plain_text_measurement_treats_carriage_return_as_a_line_break() {
        let renderer = RichTextRenderer::default();
        let raw = TextContext {
            content: "first\r\nsecond".to_string(),
            font_size: 16.0,
        };
        let canonical = TextContext {
            content: "first\nsecond".to_string(),
            font_size: 16.0,
        };
        let known = Size::NONE;
        let available = Size {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        };

        let raw_size = measure_plain_text(&raw, known, available, Direction::Ltr, &renderer);
        let canonical_size =
            measure_plain_text(&canonical, known, available, Direction::Ltr, &renderer);

        assert_eq!(raw_size, canonical_size);
        assert!(raw_size.height > raw.font_size * 1.2);
    }

    fn button(width: f32) -> Widget<'static, ()> {
        Widget::Button {
            text: "Run",
            on_press: (),
            style: Style {
                size: Size {
                    width: Dimension::length(width),
                    height: Dimension::length(36.0),
                },
                ..Style::default()
            },
            color: None,
            variant: crate::widget::ButtonVariant::Primary,
        }
    }

    fn button_content(width: f32) -> Widget<'static, ()> {
        Widget::button_content(
            "Run",
            text("Run", 14.0),
            (),
            Style {
                size: Size {
                    width: Dimension::length(width),
                    height: Dimension::length(36.0),
                },
                ..Style::default()
            },
            None,
            crate::widget::ButtonVariant::Primary,
        )
    }

    fn slider(id: u64, width: f32) -> Widget<'static, ()> {
        Widget::Slider {
            id,
            value: 0.0,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            on_change: |_| (),
            style: Style {
                size: Size {
                    width: Dimension::length(width),
                    height: Dimension::length(20.0),
                },
                ..Style::default()
            },
            label: "Slider",
        }
    }

    fn accordion(expanded: bool) -> Widget<'static, ()> {
        Widget::Accordion {
            id: 7,
            title: "Section",
            expanded,
            on_toggle: (),
            child: Box::new(text("Inner", 14.0)),
            style: Style::default(),
        }
    }

    #[test]
    fn dropdown_menu_is_a_keyed_leaf() {
        let menu = Widget::dropdown_menu(
            "File",
            vec![crate::DropdownMenuEntry::item("Save", ())],
            Style {
                size: Size {
                    width: Dimension::length(96.0),
                    height: Dimension::length(36.0),
                },
                ..Style::default()
            },
        )
        .with_id(77);
        let blueprint = LayoutBlueprint::from_widget(&menu);

        assert_eq!(blueprint.key, Some(77));
        assert!(blueprint.children.is_empty());
        assert_eq!(blueprint.style.size.width, Dimension::length(96.0));
    }

    #[test]
    fn sync_taffy_tree_reuses_nodes_for_style_and_text_updates() {
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        let mut tree = SyncedLayoutTree::placeholder(root);

        let initial = Widget::Column {
            children: vec![text("hello", 16.0), button(96.0)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &initial);

        let text_id = tree.children[0].node_id;
        let button_id = tree.children[1].node_id;
        assert_eq!(taffy.total_node_count(), 3);

        let updated = Widget::Column {
            children: vec![text("updated", 18.0), button(144.0)],
            style: Style {
                gap: Size {
                    width: LengthPercentage::length(12.0),
                    height: LengthPercentage::length(12.0),
                },
                ..Style::default()
            },
        };
        sync_tree(&mut taffy, &mut tree, &updated);

        assert_eq!(tree.node_id, root);
        assert_eq!(tree.children[0].node_id, text_id);
        assert_eq!(tree.children[1].node_id, button_id);
        assert_eq!(taffy.total_node_count(), 3);
        assert_eq!(
            taffy.style(button_id).unwrap().size.width,
            Dimension::length(144.0)
        );
        assert_eq!(
            taffy.style(root).unwrap().gap.width,
            LengthPercentage::length(12.0)
        );
        assert_eq!(
            taffy.get_node_context(text_id),
            Some(&RutterContext::Text(TextContext {
                content: "updated".to_string(),
                font_size: 18.0,
            }))
        );
    }

    #[test]
    fn sync_taffy_tree_applies_rtl_direction_to_descendants() {
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        let mut tree = SyncedLayoutTree::placeholder(root);
        let widget = Widget::Row {
            children: vec![text("مرحبا", 16.0), button(96.0)],
            style: Style::default(),
        };

        sync_tree_with_direction(&mut taffy, &mut tree, &widget, LayoutDirection::Rtl);

        assert_eq!(taffy.style(root).unwrap().direction, Direction::Rtl);
        assert_eq!(
            taffy.style(tree.children[0].node_id).unwrap().direction,
            Direction::Rtl
        );
        assert_eq!(
            taffy.style(tree.children[1].node_id).unwrap().direction,
            Direction::Rtl
        );
    }

    #[test]
    fn button_content_creates_child_layout_node() {
        let mut taffy = TaffyTree::new();
        let root = build_taffy_tree(&mut taffy, &button_content(120.0), fs(), &empty_states());
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(200, 100),
            fs(),
            &RichTextRenderer::default(),
        );
        let children = taffy.children(root).unwrap();

        assert_eq!(children.len(), 1);
        assert_eq!(taffy.layout(root).unwrap().size.width, 120.0);
        assert_eq!(
            taffy.get_node_context(children[0]),
            Some(&RutterContext::Text(TextContext {
                content: "Run".to_string(),
                font_size: 14.0,
            }))
        );
    }

    #[test]
    fn visible_modal_is_absolute_overlay_and_does_not_shift_siblings() {
        let mut taffy = TaffyTree::new();
        let widget = Widget::Column {
            style: Style {
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::percent(1.0),
                },
                ..Style::default()
            },
            children: vec![
                button(100.0),
                Widget::Modal {
                    id: 11,
                    visible: true,
                    child: Box::new(button(200.0)),
                    on_dismiss: None,
                    style: Style::default(),
                },
                button(120.0),
            ],
        };

        let root = build_taffy_tree(&mut taffy, &widget, fs(), &empty_states());
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(400, 300),
            fs(),
            &RichTextRenderer::default(),
        );
        let children = taffy.children(root).unwrap();
        let modal = children
            .iter()
            .copied()
            .find(|node| taffy.style(*node).unwrap().position == Position::Absolute)
            .unwrap();
        let modal_style = taffy.style(modal).unwrap();
        let first = taffy.layout(children[0]).unwrap();
        let second = children
            .iter()
            .copied()
            .filter(|node| taffy.style(*node).unwrap().position != Position::Absolute)
            .nth(1)
            .and_then(|node| taffy.layout(node).ok())
            .unwrap();

        assert_eq!(modal_style.position, Position::Absolute);
        assert_eq!(taffy.layout(modal).unwrap().size.width, 400.0);
        assert_eq!(taffy.layout(modal).unwrap().size.height, 300.0);
        assert_eq!(second.location.y, first.size.height);
    }

    #[test]
    fn visible_dialog_is_absolute_overlay_and_does_not_shift_siblings() {
        let mut taffy = TaffyTree::new();
        let widget = Widget::Column {
            style: Style {
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::percent(1.0),
                },
                ..Style::default()
            },
            children: vec![
                button(100.0),
                Widget::Dialog {
                    id: 12,
                    title: "Confirm",
                    message: "Continue?",
                    confirm_label: "Yes",
                    cancel_label: "No",
                    visible: true,
                    on_confirm: (),
                    on_cancel: (),
                    on_dismiss: None,
                    position: crate::widget::DialogPosition::Center,
                    style: Style::default(),
                    child: Box::new(button(200.0)),
                },
                button(120.0),
            ],
        };

        let root = build_taffy_tree(&mut taffy, &widget, fs(), &empty_states());
        compute_layout(
            &mut taffy,
            root,
            PhysicalSize::new(400, 300),
            fs(),
            &RichTextRenderer::default(),
        );
        let children = taffy.children(root).unwrap();
        let dialog = children
            .iter()
            .copied()
            .find(|node| taffy.style(*node).unwrap().position == Position::Absolute)
            .unwrap();
        let first = taffy.layout(children[0]).unwrap();
        let second = children
            .iter()
            .copied()
            .filter(|node| taffy.style(*node).unwrap().position != Position::Absolute)
            .nth(1)
            .and_then(|node| taffy.layout(node).ok())
            .unwrap();

        assert_eq!(taffy.layout(dialog).unwrap().size.width, 400.0);
        assert_eq!(taffy.layout(dialog).unwrap().size.height, 300.0);
        assert_eq!(second.location.y, first.size.height);
    }

    #[test]
    fn sync_taffy_tree_reuses_keyed_children_across_reorder() {
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        let mut tree = SyncedLayoutTree::placeholder(root);

        let initial = Widget::Column {
            children: vec![slider(1, 100.0), slider(2, 120.0)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &initial);

        let first_id = tree.children[0].node_id;
        let second_id = tree.children[1].node_id;

        let reordered = Widget::Column {
            children: vec![slider(2, 180.0), slider(1, 100.0), slider(3, 80.0)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &reordered);

        assert_eq!(tree.children[0].node_id, second_id);
        assert_eq!(tree.children[1].node_id, first_id);
        assert_eq!(taffy.total_node_count(), 4);
        assert_eq!(
            taffy.style(tree.children[0].node_id).unwrap().size.width,
            Dimension::length(180.0)
        );
    }

    #[test]
    fn sync_taffy_tree_preserves_unkeyed_siblings_when_keyed_nodes_are_inserted() {
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        let mut tree = SyncedLayoutTree::placeholder(root);

        let initial = Widget::Column {
            children: vec![text("anchor", 14.0)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &initial);

        let text_id = tree.children[0].node_id;

        let updated = Widget::Column {
            children: vec![slider(10, 90.0), text("anchor", 14.0)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &updated);

        assert_eq!(tree.children[1].node_id, text_id);
        assert_eq!(taffy.total_node_count(), 3);
    }

    #[test]
    fn sync_taffy_tree_removes_orphaned_subtrees() {
        let mut taffy = TaffyTree::new();
        let root = taffy.new_leaf(Style::default()).unwrap();
        let mut tree = SyncedLayoutTree::placeholder(root);

        let initial = Widget::Column {
            children: vec![accordion(true)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &initial);

        let accordion_id = tree.children[0].node_id;
        assert_eq!(taffy.total_node_count(), 3);
        assert_eq!(taffy.child_count(accordion_id), 1);

        let collapsed = Widget::Column {
            children: vec![accordion(false)],
            style: Style::default(),
        };
        sync_tree(&mut taffy, &mut tree, &collapsed);

        assert_eq!(tree.children[0].node_id, accordion_id);
        assert!(tree.children[0].children.is_empty());
        assert_eq!(taffy.total_node_count(), 2);
        assert_eq!(taffy.child_count(accordion_id), 0);
    }
}
