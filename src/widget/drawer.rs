//! Model and shared geometry for native in-surface drawers.

use std::fmt;

use skia_safe::{Point, Rect};
use taffy::prelude::{NodeId, TaffyTree};

use crate::layout::RutterContext;
use crate::spacing;

/// Physical panel edge. Left and right do not swap in RTL.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DrawerSide {
    Left,
    Right,
    Top,
    #[default]
    Bottom,
}

impl DrawerSide {
    pub(crate) fn vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

/// A nonempty, strictly increasing list of finite host fractions in `(0, 1]`.
/// Each fraction is a panel height; the selected index is app-controlled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerSnapPoints<'a> {
    points: &'a [f32],
    active: usize,
}

/// Invalid snap fractions or active snap index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrawerSnapError;

impl fmt::Display for DrawerSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("drawer snap points must be strictly increasing finite fractions in (0, 1], with an in-range active index")
    }
}

impl std::error::Error for DrawerSnapError {}

impl<'a> DrawerSnapPoints<'a> {
    /// Validates the fractions and the app's currently selected index.
    pub fn new(points: &'a [f32], active: usize) -> Result<Self, DrawerSnapError> {
        if active >= points.len()
            || points.iter().any(|&point| !(point > 0.0 && point <= 1.0))
            || points.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(DrawerSnapError);
        }
        Ok(Self { points, active })
    }

    pub fn points(self) -> &'a [f32] {
        self.points
    }

    pub fn active_index(self) -> usize {
        self.active
    }
}

/// Controlled panel configuration. Defaults to a modal bottom drawer with
/// pointer dismissal and a swipe handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerOptions<'a> {
    pub side: DrawerSide,
    /// Fraction of the host on the panel's opening axis, in `(0, 1]`.
    /// Invalid values use `0.55`. Vertical snap points override this value.
    pub extent: f32,
    /// Inset the panel from the host edges and round its corners using the theme
    /// instead of docking it flush (default).
    /// Each gap is 2.5% of the corresponding host dimension. The requested
    /// extent is preserved up to 95% so that the panel cannot cover the far gap.
    /// Modal behavior and outside dismissal are unchanged.
    pub floating: bool,
    /// Dim and block the backdrop within the host, and trap keyboard focus.
    pub modal: bool,
    /// Trap keyboard focus even if outside pointer and wheel input can pass through.
    pub trap_focus: bool,
    /// Allow dismissal by a primary press outside the frontmost drawer's panel
    /// (but within its host). On non-modal drawers, the outside mouse press can
    /// also activate the underlying widget. This does not control Escape or swipes.
    pub dismiss_on_pointer: bool,
    /// Reserve an input strip at the panel's inward edge for mouse/touch swipes.
    pub swipe_handle: bool,
    /// Top/bottom only. Ignored for side drawers.
    pub snap_points: Option<DrawerSnapPoints<'a>>,
}

impl Default for DrawerOptions<'_> {
    fn default() -> Self {
        Self {
            side: DrawerSide::Bottom,
            extent: 0.55,
            floating: false,
            modal: true,
            trap_focus: false,
            dismiss_on_pointer: true,
            swipe_handle: true,
            snap_points: None,
        }
    }
}

impl<'a> DrawerOptions<'a> {
    pub(crate) fn traps_focus(self) -> bool {
        self.modal || self.trap_focus
    }

    fn fraction(self) -> f32 {
        if let Some(snap) = self.vertical_snaps() {
            snap.points[snap.active]
        } else if self.extent > 0.0 && self.extent <= 1.0 {
            self.extent
        } else {
            Self::default().extent
        }
    }

    fn max_panel_fraction(self) -> f32 {
        1.0 - 2.0 * self.edge_gap_fraction()
    }

    pub(crate) fn edge_gap_fraction(self) -> f32 {
        if self.floating { 0.025 } else { 0.0 }
    }

    pub(crate) fn panel_fraction(self) -> f32 {
        self.fraction().min(self.max_panel_fraction())
    }

    fn vertical_snaps(self) -> Option<DrawerSnapPoints<'a>> {
        self.snap_points.filter(|_| self.side.vertical())
    }

    fn swipe_delta(self, host: Rect, start: Point, end: Point) -> Option<(f32, f32)> {
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let (opening, cross, length) = match self.side {
            DrawerSide::Left => (dx, dy, host.width()),
            DrawerSide::Right => (-dx, dy, host.width()),
            DrawerSide::Top => (dy, dx, host.height()),
            DrawerSide::Bottom => (-dy, dx, host.height()),
        };
        if !opening.is_finite()
            || !cross.is_finite()
            || !length.is_finite()
            || length <= 0.0
            || opening.abs() < spacing::MD
            || opening.abs() <= cross.abs()
        {
            return None;
        }
        Some((opening, length))
    }

    pub(crate) fn swipe_preview(self, host: Rect, start: Point, end: Point) -> Option<f32> {
        let (opening, length) = self.swipe_delta(host, start, end)?;
        let base = self.panel_fraction();
        // Leave room for the handle and a nonzero body when the base layout has
        // room for both. A short drawer should never grow just to meet this floor.
        let minimum = base.min((HANDLE_DEPTH + 1.0) / length);
        let fraction = (base + opening / length).clamp(minimum, self.max_panel_fraction());
        (fraction != base).then_some(fraction)
    }

    pub(crate) fn swipe_event(self, host: Rect, start: Point, end: Point) -> Option<DrawerEvent> {
        let (opening, length) = self.swipe_delta(host, start, end)?;
        if let Some(snap) = self.vertical_snaps() {
            let target = self.fraction() + opening / length;
            let mut nearest = snap.active;
            for (index, &point) in snap.points.iter().enumerate() {
                if (target - point).abs() < (target - snap.points[nearest]).abs() {
                    nearest = index;
                }
            }
            if target < snap.points[0] * 0.5 {
                return Some(DrawerEvent::Dismiss(DrawerDismissReason::Swipe));
            }
            (nearest != snap.active).then_some(DrawerEvent::SnapTo(nearest))
        } else {
            let threshold = (length * self.panel_fraction() * 0.30).clamp(spacing::MD, 72.0);
            (opening <= -threshold).then_some(DrawerEvent::Dismiss(DrawerDismissReason::Swipe))
        }
    }
}

/// Why the drawer requests closure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawerDismissReason {
    Escape,
    OutsidePress,
    Swipe,
}

/// Requests sent to the app. The view must publish the new open state or active
/// snap index; the drawer does not apply either change by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawerEvent {
    Dismiss(DrawerDismissReason),
    SnapTo(usize),
}

pub(crate) const HANDLE_DEPTH: f32 = spacing::XL;

pub(crate) fn handle_rect(side: DrawerSide, panel: Rect) -> Rect {
    let width = panel.width().min(HANDLE_DEPTH);
    let height = panel.height().min(HANDLE_DEPTH);
    match side {
        DrawerSide::Left => Rect::from_xywh(panel.right - width, panel.top, width, panel.height()),
        DrawerSide::Right => Rect::from_xywh(panel.left, panel.top, width, panel.height()),
        DrawerSide::Top => {
            Rect::from_xywh(panel.left, panel.bottom - height, panel.width(), height)
        }
        DrawerSide::Bottom => Rect::from_xywh(panel.left, panel.top, panel.width(), height),
    }
}

/// The synthetic panel owns edge positioning and the handle's reserved space.
/// The user's content remains index 0 in *widget* paths.
pub(crate) struct DrawerPanel {
    pub rect: Rect,
    pub body: Rect,
    pub content_node: NodeId,
}

impl DrawerPanel {
    pub fn get(
        taffy: &TaffyTree<RutterContext>,
        host_node: NodeId,
        host_origin: Point,
    ) -> Option<Self> {
        let panel = taffy.child_at_index(host_node, 0).ok()?;
        let layout = taffy.layout(panel).ok()?;
        let rect = Rect::from_xywh(
            host_origin.x + layout.location.x,
            host_origin.y + layout.location.y,
            layout.size.width,
            layout.size.height,
        );
        let body = taffy.child_at_index(panel, 0).ok()?;
        let body_layout = taffy.layout(body).ok()?;
        Some(Self {
            rect,
            body: Rect::from_xywh(
                rect.left + body_layout.location.x,
                rect.top + body_layout.location.y,
                body_layout.size.width,
                body_layout.size.height,
            ),
            content_node: taffy.child_at_index(body, 0).ok()?,
        })
    }

    pub fn body_origin(&self) -> Point {
        Point::new(self.body.left, self.body.top)
    }
}
