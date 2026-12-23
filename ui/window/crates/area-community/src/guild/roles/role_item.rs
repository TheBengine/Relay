// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/guild_roles_tab/RoleItem.tsx and
// ui/action_menu/RoleContextMenu.tsx

use super::role_actions;
use super::role_move_operation::{move_role, Movable};
use super::role_reorder_state_machine::{can_role_drop, resolve_role_reorder, RoleReorder, RoleReorderAccess};
use super::roles_model::RolesModel;
use base::{tr, Id};
use css::GuildRolesTab as styles;
use icons::LockIcon;
use shared::drop_indicator::DropIndicator;
use shared::permission_components::get_role_swatch_color;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use state::guild::guild_role::GuildRole;
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{CopyIcon, DeleteIcon};
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::context_menu_commands;
use ui_base::dnd::{get_empty_image, use_drag, use_drop, DragPreviewOptions, DragSpec, DropSpec};
use ui_base::tooltip::Tooltip;
use view::prelude::*;

pub const ROLE_DND_TYPE: &str = "guild-role";

#[component]
fn RoleContextMenu(on_close: Callback, on_duplicate: Option<Callback>, on_delete: Option<Callback>) -> Node {
    let then = |run: Callback| {
        with!((on_close) move || {
            on_close.run();
            run.run();
        })
    };
    let duplicate = on_duplicate.map(|run| jsx! {
        <MenuItem icon={jsx! { <CopyIcon /> }} onClick={then(run)} data-flx="ui.action-menu.role-context-menu.duplicate-role-menu-item">
            {tr!("Duplicate role")}
        </MenuItem>
    });
    let delete = on_delete.map(|run| jsx! {
        <MenuGroup data-flx="ui.action-menu.role-context-menu.menu-group--danger">
            <MenuItem danger icon={jsx! { <DeleteIcon /> }} onClick={then(run)} data-flx="ui.action-menu.role-context-menu.delete-role-menu-item">
                {tr!("Delete role")}
            </MenuItem>
        </MenuGroup>
    });
    jsx! {
        <>
            <MenuGroup data-flx="ui.action-menu.role-context-menu.menu-group">{duplicate}</MenuGroup>
            {delete}
        </>
    }
}

/// `role`: with what was changed. `order`: all roles, as they stand.
#[component]
pub fn RoleItem(model: RolesModel, role: Rc<GuildRole>, order: Rc<Vec<Movable>>, place: usize, access: RoleReorderAccess) -> Node {
    let own = order[place];
    let is_last = place + 1 == order.len();
    let element = use_ref(|| None::<web::Element>);
    let indicator = use_state(|| None::<RoleReorder>);
    let menu_open = use_context_menu_hover_state(element, true);
    let can_drag = access.can_manage_roles && !own.is_everyone && !own.is_locked;
    let (is_dragging, drag_ref, preview) = use_drag((own, can_drag), || {
        DragSpec::new(ROLE_DND_TYPE).item(own).can_drag(can_drag).end(move |_, _| indicator.set(None)).collect(|monitor| monitor.is_dragging())
    });
    use_effect(preview.clone(), move || {
        preview.connect_with(&get_empty_image(), DragPreviewOptions { capture_dragging_state: true, ..Default::default() });
    });
    // The line, and the order a drop would make.
    let resolve = with!((order) move |item: &Movable, y: f64| -> Option<(RoleReorder, Option<Vec<Id>>)> {
        let rect = element.get()?.get_bounding_client_rect();
        let mut found = resolve_role_reorder(item, &own, is_last, access, y, rect.top(), rect.height())?;
        let moved = found.is_allowed.then(|| move_role(&order, item.id, own.id, found.after)).flatten();
        found.is_allowed = moved.is_some();
        Some((found, moved))
    });
    let (is_over, drop_ref) = use_drop((order.clone(), place, access), || {
        DropSpec::<Movable>::new([ROLE_DND_TYPE])
            .can_drop(move |item, _| can_role_drop(&item, access))
            .hover(with!((resolve) move |item, monitor| {
                indicator.set(monitor.get_client_offset().and_then(|at| resolve(&item, at.y)).map(|(line, _)| line));
            }))
            .drop(move |item, monitor| {
                let moved = monitor.get_client_offset().and_then(|at| resolve(&item, at.y)).and_then(|(_, moved)| moved);
                if moved.is_some() {
                    model.pending_order.set(moved);
                }
                indicator.set(None);
            })
            .collect(|monitor| monitor.is_over_shallow())
    });
    use_effect(is_over, move || {
        if !is_over {
            indicator.set(None);
        }
    });
    let connect = use_callback((drag_ref.clone(), drop_ref.clone()), move |node: Option<web::Element>| {
        element.set(node.clone());
        drag_ref.call(node.clone());
        drop_ref.call(node);
    });
    let on_context_menu = with!((role) move |event: MouseEvent| {
        let duplicate = access.can_manage_roles.then(|| Callback::new(with!((role) move |()| role_actions::duplicate(model, role.id))));
        let delete = can_drag.then(|| Callback::new(with!((role) move |()| role_actions::delete(model, role.clone()))));
        let render = move |close: Callback| jsx! { <RoleContextMenu onClose={close} onDuplicate={duplicate.clone()} onDelete={delete.clone()} /> };
        context_menu_commands::open_from_event(&event, render, Default::default());
    });
    let is_selected = model.selected.get() == Some(own.id);
    let name = if role.name.is_empty() { "\u{a0}".into() } else { role.name.clone() };
    let classes = cx![
        styles::overwriteItem,
        styles::roleButton,
        (is_selected, styles::overwriteItemSelected),
        (menu_open, styles::overwriteItemHovered),
        (is_dragging, styles::dragging),
        (!can_drag, styles::noDrag)
    ];
    let id = own.id;
    jsx! {
        <div className={styles::itemWrap} data-flx="guild.guild-tabs.guild-roles-tab.role-item.item-wrap">
            {indicator.get().map(|line| jsx! { <DropIndicator bottom={line.after} isValid={line.is_allowed} /> })}
            <button type="button" ref={connect} className={classes} onClick={move || model.selected.set(Some(id))} onContextMenu={on_context_menu}
                data-flx="guild.guild-tabs.guild-roles-tab.role-item.overwrite-item.click.button">
                <div className={styles::roleDot} style={style! { "background-color" => get_role_swatch_color(role.color) }}
                    data-flx="guild.guild-tabs.guild-roles-tab.role-item.role-dot" />
                <span className={styles::overwriteName} data-flx="guild.guild-tabs.guild-roles-tab.role-item.overwrite-name">{name}</span>
                {own.is_locked.then(|| jsx! {
                    <Tooltip text={tr!("You cannot edit this role because it is at or above your highest role")} data-flx="guild.guild-tabs.guild-roles-tab.role-item.tooltip">
                        <LockIcon className={styles::lockIcon} data-flx="guild.guild-tabs.guild-roles-tab.role-item.lock-icon" />
                    </Tooltip>
                })}
            </button>
        </div>
    }
}
