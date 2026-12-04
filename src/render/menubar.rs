// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::widgets::menubar::{geometry::MenubarPlan, menu_id};

pub(super) struct MenubarPaint<'a, 'b, Msg> {
    pub canvas: &'a Canvas,
    pub renderer: &'a RichTextRenderer,
    pub model: &'a crate::MenubarModel<'b, Msg>,
    pub plan: &'a MenubarPlan,
    pub owner: u64,
    pub focus: Option<u64>,
    pub mouse: Point,
    pub theme: &'a Theme,
    pub direction: LayoutDirection,
    pub effects: bool,
    pub states: &'a HashMap<u64, WidgetState>,
}

pub(super) fn draw<Msg>(input: MenubarPaint<'_, '_, Msg>) {
    let MenubarPaint {
        canvas,
        renderer,
        model,
        plan,
        owner,
        focus,
        mouse,
        theme,
        direction,
        effects,
        states,
    } = input;
    canvas.save();
    canvas.clip_rect(plan.clip, None, false);
    for slot in &plan.slots {
        if slot.visible.is_none() {
            continue;
        }
        let menu = &model.menus()[slot.index];
        let id = menu_id(owner, menu.key());
        let focused = effects && focus == Some(id);
        let open = states
            .get(&id)
            .and_then(WidgetState::as_dropdown_menu)
            .is_some_and(|state| state.is_open());
        if open || focused || (effects && menu.is_enabled() && slot.rect.contains(mouse)) {
            let mut paint = Paint::default();
            paint.set_color(Theme::alpha(theme.primary, if open { 40 } else { 24 }));
            canvas.draw_round_rect(slot.rect, theme.radius_sm, theme.radius_sm, &paint);
        }
        if focused {
            let mut rect = slot.rect;
            rect.inset((2.0, 2.0));
            draw_focus_outline(canvas, rect, theme.radius_sm, theme);
        }
        let mut rect = slot.rect;
        rect.inset((crate::spacing::SM, 0.0));
        renderer.draw_single_line(
            canvas,
            menu.label(),
            14.0,
            rect,
            if menu.is_enabled() {
                theme.on_surface
            } else {
                Theme::alpha(theme.on_surface, 100)
            },
            direction,
        );
    }
    canvas.restore();
    if let Some(scroll) = plan.scroll {
        for control in scroll.controls {
            draw_scroll_control(canvas, control, mouse, theme, direction, effects);
        }
    }
}

fn draw_scroll_control(
    canvas: &Canvas,
    control: crate::widgets::menubar::geometry::MenubarScrollControl,
    mouse: Point,
    theme: &Theme,
    direction: LayoutDirection,
    effects: bool,
) {
    canvas.save();
    canvas.clip_rect(control.rect, None, false);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(
        if control.enabled && effects && control.rect.contains(mouse) {
            Theme::alpha(theme.primary, 40)
        } else {
            theme.surface
        },
    );
    canvas.draw_round_rect(control.rect, theme.radius_sm, theme.radius_sm, &paint);
    let color = if control.enabled {
        theme.on_surface
    } else {
        Theme::alpha(theme.on_surface, 100)
    };
    let right = control.forward == (direction == LayoutDirection::Ltr);
    super::control_icons::draw_control_chevron(
        canvas,
        control.rect.center(),
        4.0,
        if right {
            super::control_icons::ControlChevronDirection::Right
        } else {
            super::control_icons::ControlChevronDirection::Left
        },
        color,
    );
    canvas.restore();
}

#[cfg(test)]
#[path = "../../tests/unit/menubar_render_unit_tests.rs"]
mod tests;
