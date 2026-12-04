// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use super::*;
use crate::widgets::menubar::{
    geometry::{MenubarScroll, plan_for_node, reconcile_for_node},
    menu_id,
};

#[derive(Debug)]
pub(super) struct MenubarRuntime {
    pub triggers: Vec<(u64, u64)>, // (scoped trigger ID, application key)
    pub active: Option<u64>,
    pub scroll: Option<MenubarScroll>,
    pub offset: f32,
    pub ranges: Vec<(u64, f32, f32)>,
}

pub(super) fn collect<Msg: Clone>(
    caches: &mut WidgetRuntimeCaches<Msg>,
    states: &mut HashMap<u64, WidgetState>,
    model: &crate::MenubarModel<'_, Msg>,
    owner: u64,
    node: Option<NodeId>,
    taffy: &TaffyTree<RutterContext>,
) -> Result<(), WidgetIdError> {
    let mut triggers = Vec::new();
    let mut ranges = Vec::new();
    let mut scroll = None;
    let mut offset = 0.0;
    if let Some(node) = node {
        reconcile_for_node(taffy, node, owner, states);
    }
    if let Some(plan) = node.and_then(|node| plan_for_node(taffy, node, owner, states)) {
        scroll = plan.scroll;
        offset = plan.offset;
        for slot in &plan.slots {
            let menu = &model.menus()[slot.index];
            if !menu.is_enabled() {
                continue;
            }
            let id = menu_id(owner, menu.key());
            ranges.push((id, slot.start, slot.end));
            let runtime = DropdownMenuRuntime::from_trigger(id, menu.entries());
            runtime.validate_entry_identities(id)?;
            for (focus_id, item) in runtime.item_focus_entries(id) {
                insert_runtime_entry(
                    &mut caches.dropdown_menu_items,
                    focus_id,
                    item,
                    "menubar menu items",
                )?;
            }
            insert_runtime_entry(&mut caches.dropdown_menus, id, runtime, "menubar menus")?;
            states
                .entry(id)
                .or_insert_with(|| WidgetState::DropdownMenu(Default::default()));
            caches.menubar_triggers.insert(id, owner);
            triggers.push((id, menu.key()));
        }
    }
    let state = states
        .entry(owner)
        .or_insert_with(|| WidgetState::Menubar(Default::default()));
    let active = if let WidgetState::Menubar(state) = state {
        state.active = state
            .active
            .filter(|key| triggers.iter().any(|(_, candidate)| candidate == key))
            .or_else(|| triggers.first().map(|(_, key)| *key));
        state.active.map(|key| menu_id(owner, key))
    } else {
        None
    };
    caches.menubars.insert(
        owner,
        MenubarRuntime {
            triggers,
            active,
            scroll,
            offset,
            ranges,
        },
    );
    Ok(())
}

pub(super) fn replacement_focus<Msg: Clone>(
    old: &WidgetRuntimeCaches<Msg>,
    next: &WidgetRuntimeCaches<Msg>,
    focus: Option<u64>,
) -> Option<u64> {
    let focus = focus?;
    let trigger = old
        .dropdown_menu_items
        .get(&focus)
        .map_or(focus, |item| item.parent_id);
    let owner = old.menubar_triggers.get(&trigger)?;
    let bar = next.menubars.get(owner)?;
    if next.dropdown_menus.contains_key(&trigger) {
        if !next.dropdown_menu_items.contains_key(&focus) && focus != trigger {
            return Some(trigger);
        }
        return None;
    }
    bar.active
}
