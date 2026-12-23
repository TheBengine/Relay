// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/guild_roles_tab/RoleSidebar.tsx

use super::role_actions;
use super::role_item::{RoleItem, ROLE_DND_TYPE};
use super::role_reorder_state_machine::RoleReorderAccess;
use super::roles_model::RolesModel;
use crate::said;
use base::{texts, tr};
use css::GuildRolesTab as styles;
use icons::{PlusIcon, Weight};
use std::rc::Rc;
use ui::{Button, ButtonVariant};
use ui_base::dnd::{use_drag_auto_scroll, use_drag_layer, DndProvider, DragAutoScrollAxis, HTML5_BACKEND};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
fn RoleDragAutoScroll(list: Ref<Option<HtmlElement>>) -> Node {
    let is_dragging = use_drag_layer(|monitor| monitor.is_dragging() && monitor.get_item_type() == Some(ROLE_DND_TYPE));
    let get_scroll_element = use_callback((), move |()| {
        let scroller = list.get()?.closest("[data-fluxer-scroll-container=\"true\"]").ok().flatten()?;
        scroller.dyn_into::<HtmlElement>().ok()
    });
    use_drag_auto_scroll(is_dragging, DragAutoScrollAxis::Vertical, get_scroll_element);
    Node::Empty
}

#[component]
pub fn RoleSidebar(model: RolesModel) -> Node {
    let list = use_ref(|| None::<HtmlElement>);
    let Some(view) = model.view() else { return Node::Empty };
    let access = RoleReorderAccess { can_manage_roles: view.can_manage, is_guild_owner: view.is_owner };
    let roles = model.roles(&view);
    let order = Rc::new(roles.iter().map(|role| view.movable(role)).collect::<Vec<_>>());
    let items: Vec<Node> = roles.iter().enumerate().map(|(place, role)| jsx! {
        <RoleItem key={role.id.0} model={model} role={model.with_updates(role)} order={order.clone()} place={place} access={access} />
    }).collect();
    let (small, wide) = (rem_from_px(6.0), rem_from_px(8.0));
    let below = format!("0 {wide} {wide} {wide}");
    jsx! {
        <div data-flx="guild.guild-tabs.guild-roles-tab.sidebar-content.div--4">
            <div className={styles::leftTitle} style={style! { "padding" => format!("{small} {wide}") }}
                data-flx="guild.guild-tabs.guild-roles-tab.sidebar-content.left-title--2">
                {texts::ROLES}
            </div>
            <div style={style! { "padding" => below.clone(), "display" => "flex", "gap" => wide, "flex-direction" => "column" }}
                data-flx="guild.guild-tabs.guild-roles-tab.sidebar-content.div--5">
                <Button variant={ButtonVariant::Secondary} small onClick={move || role_actions::create(model)} disabled={!view.can_manage}
                    leftIcon={jsx! { <PlusIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx="guild.guild-tabs.guild-roles-tab.sidebar-content.plus-icon" /> }}
                    data-flx="guild.guild-tabs.guild-roles-tab.sidebar-content.button.create-role">
                    {said(tr!("Create role"))}
                </Button>
            </div>
            <div ref={list} style={style! { "padding" => below }} data-flx="guild.guild-tabs.guild-roles-tab.sidebar-content.div--6">
                <DndProvider backend={HTML5_BACKEND}>
                    <RoleDragAutoScroll list={list} />
                    {items}
                </DndProvider>
            </div>
        </div>
    }
}
