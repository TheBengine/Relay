// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildRolesTab.tsx

use super::role_actions;
use super::role_editor::RoleEditor;
use super::role_sidebar::RoleSidebar;
use super::roles_model::use_roles_model;
use crate::guild::guild_settings_modal::roles_owner;
use base::Id;
use ui::state::unsaved_changes::TabData;
use ui::state::{settings_sidebar, unsaved_changes};
use view::prelude::*;

const TAB: &str = "roles";

#[component]
pub fn GuildRolesTab(guild_id: Id) -> Node {
    let model = use_roles_model(guild_id);
    let view = model.view();
    let ids: Vec<Id> = view.as_ref().map(|view| model.roles(view).iter().map(|role| role.id).collect()).unwrap_or_default();
    let saved: Vec<Id> = view.as_ref().map(|view| view.sorted().iter().map(|role| role.id).collect()).unwrap_or_default();
    // The server has the order that was sent.
    use_effect((saved.clone(), model.pending_order.get(), model.optimistic_order.get()), move || {
        for order in [model.pending_order, model.optimistic_order] {
            if order.with(|order| order.as_ref() == Some(&saved)) {
                order.set(None);
            }
        }
    });
    use_layout_effect((ids.first().copied(), model.selected.get()), with!((ids) move || {
        if model.selected.with(Option::is_none) {
            model.selected.set(ids.first().copied());
        }
    }));
    let previous = use_ref(Vec::<Id>::new);
    use_effect(ids.clone(), move || {
        let before = previous.get();
        if model.creating.get() && ids.len() > before.len() {
            if let Some(new) = ids.iter().find(|id| !before.contains(id)) {
                model.selected.set(Some(*new));
                model.creating.set(false);
            }
        }
        previous.set(ids);
    });
    let has_changes = model.has_unsaved_changes();
    use_effect(has_changes, move || unsaved_changes().set_unsaved_changes(TAB, has_changes));
    use_effect((), move || {
        let data = TabData {
            on_reset: Some(Callback::new(move |()| model.reset())),
            on_save: Some(Callback::new(move |()| role_actions::save(model))),
            ..Default::default()
        };
        unsaved_changes().set_tab_data(TAB, data);
        move || unsaved_changes().clear_unsaved_changes(TAB)
    });
    let is_there = view.is_some();
    use_effect((guild_id, is_there), move || {
        let owner = roles_owner(guild_id);
        if is_there && !settings_sidebar().has_override() {
            settings_sidebar().set_override(&owner, jsx! { <RoleSidebar model={model} /> }, true);
        }
        move || {
            if settings_sidebar().belongs_to(&owner) {
                settings_sidebar().clear_override(Some(&owner));
            }
        }
    });
    if is_there { jsx! { <RoleEditor model={model} /> } } else { Node::Empty }
}
