use skia_safe::{Contains, Point};
use taffy::prelude::{Dimension, TaffyTree};
use winit::{dpi::PhysicalSize, event::PointerKind};

use super::{RutterEngine, WidgetRuntimeCaches, scroll_runtime::DrawerFrame};
use crate::layout::{RutterContext, compute_layout_with_renderer};
use crate::{AppLogic, ChangeCallback, DrawerEvent, DrawerOptions, DrawerSnapPoints};

pub(super) struct DrawerCapture {
    pub pointer: PointerKind,
    pub frame: DrawerFrame,
    pub generation: u64,
    pub start: Point,
    pub preview_fraction: Option<f32>,
    pub preview: Option<DrawerPreview>,
}

pub(super) struct DrawerPreview {
    layout_revision: u64,
    logical_size: PhysicalSize<u32>,
    tree: TaffyTree<RutterContext>,
    applied_fraction: Option<f32>,
    #[cfg(test)]
    pub reflows: usize,
}

impl DrawerCapture {
    pub(super) fn preview_tree(&self) -> Option<&TaffyTree<RutterContext>> {
        let fraction = self.preview_fraction?;
        let preview = self.preview.as_ref()?;
        (preview.applied_fraction == Some(fraction)).then_some(&preview.tree)
    }
}

#[derive(Debug)]
pub(super) struct DrawerRuntime<Msg> {
    options: DrawerOptions<'static>,
    points: Box<[f32]>,
    active_index: usize,
    pub callback: ChangeCallback<DrawerEvent, Msg>,
    pub generation: u64,
}

impl<Msg> DrawerRuntime<Msg> {
    pub fn new(options: DrawerOptions<'_>, callback: ChangeCallback<DrawerEvent, Msg>) -> Self {
        Self {
            points: options
                .snap_points
                .map_or_else(Box::default, |snap| snap.points().into()),
            active_index: options
                .snap_points
                .map_or(0, DrawerSnapPoints::active_index),
            options: DrawerOptions {
                snap_points: None,
                ..options
            },
            callback,
            generation: 0,
        }
    }

    pub fn options(&self) -> DrawerOptions<'_> {
        DrawerOptions {
            snap_points: DrawerSnapPoints::new(&self.points, self.active_index).ok(),
            ..self.options
        }
    }
}

impl<Msg: Clone> WidgetRuntimeCaches<Msg> {
    pub(super) fn captured_drawer(&self, capture: &DrawerCapture) -> Option<&DrawerRuntime<Msg>> {
        let drawer = self.drawers.get(&capture.frame.id)?;
        (drawer.generation == capture.generation
            && self.drawer_handle_at(capture.start) == Some(capture.frame))
        .then_some(drawer)
    }

    pub(super) fn drawer_allows_focus(&self, target: Option<u64>) -> bool {
        self.drawer_focus_scope.is_none_or(|scope| {
            target.is_some_and(|id| {
                id == scope
                    || self.focus_order.contains(&id)
                    || self
                        .dropdown_menu_items
                        .get(&id)
                        .is_some_and(|item| self.focus_order.contains(&item.parent_id))
            })
        })
    }

    pub(super) fn outside_drawer_at(&self, point: Point) -> Option<u64> {
        let frame = self.viewport_geometry.drawers.last()?;
        (frame.visible_host.contains(point)
            && !frame.panel.contains(point)
            && self.drawers.get(&frame.id)?.options.dismiss_on_pointer)
            .then_some(frame.id)
    }

    #[cfg(test)]
    pub(super) fn drawer_frame(&self, id: u64) -> Option<DrawerFrame> {
        self.viewport_geometry
            .drawers
            .iter()
            .copied()
            .find(|frame| frame.id == id)
    }

    pub(super) fn drawer_handle_at(&self, point: Point) -> Option<DrawerFrame> {
        let frame = self.viewport_geometry.drawers.iter().rev().find(|frame| {
            frame.panel.contains(point) || (frame.modal && frame.visible_host.contains(point))
        })?;
        frame
            .handle
            .filter(|handle| handle.contains(point))
            .map(|_| *frame)
    }
}

impl<A: AppLogic> RutterEngine<A> {
    pub(super) fn prepare_drawer_preview(&mut self, size: PhysicalSize<u32>) -> Option<()> {
        let logical_size = self.logical_layout_size(size);
        let capture = self.drawer_capture.as_mut()?;
        let fraction = capture.preview_fraction?;
        let Some(drawer) = self.runtime_caches.captured_drawer(capture) else {
            capture.preview = None;
            return None;
        };
        let vertical = drawer.options().side.vertical();
        // Keep the scratch tree during the gesture, but never paint a layout
        // from another publication or window size. The live tree stays intact
        // for focus, scrolling, accessibility and release hit testing.
        if !capture.preview.as_ref().is_some_and(|preview| {
            preview.layout_revision == self.layout_revision && preview.logical_size == logical_size
        }) {
            capture.preview = Some(DrawerPreview {
                layout_revision: self.layout_revision,
                logical_size,
                tree: self.taffy.clone(),
                applied_fraction: None,
                #[cfg(test)]
                reflows: 0,
            });
        }
        let preview = capture.preview.as_mut().unwrap();
        if preview.applied_fraction == Some(fraction) {
            return Some(());
        }
        let panel = self.taffy.child_at_index(capture.frame.host_node, 0).ok()?;
        let mut style = self.taffy.style(panel).ok()?.clone();
        let extent = Dimension::percent(fraction);
        if vertical {
            style.size.height = extent;
        } else {
            style.size.width = extent;
        }

        preview.tree.set_style(panel, style).ok()?;
        compute_layout_with_renderer(
            &mut preview.tree,
            self.last_root_node,
            logical_size,
            self.image_cache.rich_text_renderer(),
        );
        preview.applied_fraction = Some(fraction);
        #[cfg(test)]
        {
            preview.reflows += 1;
        }
        Some(())
    }
}
