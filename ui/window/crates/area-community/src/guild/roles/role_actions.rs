// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildRolesTab.tsx: what is sent to the server

use super::roles_model::RolesModel;
use crate::said;
use base::constants::thread_permission_utils::THREAD_PERMISSIONS;
use base::wire::{self, Field};
use base::{texts, tr, Id, Permissions, Str};
use state::guild::guild_commands;
use state::guild::guild_role::GuildRole;
use state::guild::guild_role_order_utils::create_submittable_role_order_ids;
use state::threads::thread_guilds::thread_guilds;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::commands::toast_commands;
use ui::dialogs::alerts::{show_generic_error_modal, show_generic_error_modal_later};
use ui::dialogs::ConfirmModal;
use ui::state::{ToastProps, ToastType};
use ui::ButtonVariant;
use view::prelude::*;

fn told(text: Str) {
    toast_commands::create_toast(ToastProps::new(ToastType::Success, said(text)));
}

pub fn save(model: RolesModel) {
    let Some(view) = rx::untracked(|| model.view()).filter(|view| view.can_manage) else { return };
    let updates = rx::untracked(|| model.updates.get());
    let order = rx::untracked(|| model.pending_order.get());
    if updates.iter().any(|(_, update)| update.name.as_ref().is_some_and(|name| name.trim().is_empty())) {
        return show_generic_error_modal(Some(tr!("Role name is required")), tr!("Give the role a name before saving."));
    }
    let guild = view.guild.id;
    let locked = |id: Id| view.guild.roles.get(&id).is_none_or(|role| view.is_locked(role));
    let order = order.map(|order| create_submittable_role_order_ids(guild, &order, locked)).filter(|order| !order.is_empty());
    let retired = if rx::untracked(|| thread_guilds().is_active(guild)) { Permissions(0) } else { Permissions(THREAD_PERMISSIONS) };
    view::spawn(async move {
        let sent = async {
            if let Some(order) = order {
                guild_commands::set_role_order(guild, &order).await?;
            }
            for (id, update) in updates {
                let patch = wire::Role {
                    id,
                    name: update.name.map_or(Field::Absent, Field::Is),
                    color: update.color.map_or(Field::Absent, Field::Is),
                    permissions: update.permissions.map_or(Field::Absent, |permissions| Field::Is(permissions - retired)),
                    ..Default::default()
                };
                guild_commands::update_role(guild, id, &patch).await?;
            }
            Ok::<(), host::http::Error>(())
        };
        match sent.await {
            Ok(()) => {
                model.updates.set(Vec::new());
                model.pending_order.set(None);
                told(tr!("Roles updated successfully"));
            }
            Err(_) => show_generic_error_modal(Some(tr!("Couldn't update roles")), texts::TRY_AGAIN_IN_A_MOMENT),
        }
    });
}

fn create_failed(model: RolesModel) {
    model.creating.set(false);
    show_generic_error_modal(Some(tr!("Couldn't create role")), texts::TRY_AGAIN_IN_A_MOMENT);
}

pub fn create(model: RolesModel) {
    model.creating.set(true);
    view::spawn(async move {
        match guild_commands::create_role(model.guild_id, &tr!("New role"), None, None, None).await {
            Ok(_) => told(tr!("Role created successfully")),
            Err(_) => create_failed(model),
        }
    });
}

/// A copy, right below its original.
pub fn duplicate(model: RolesModel, source_id: Id) {
    let Some(view) = rx::untracked(|| model.view()).filter(|view| view.can_manage) else { return };
    let Some(source) = view.guild.roles.get(&source_id).cloned() else { return };
    let guild = model.guild_id;
    let name: String = tr!("{name} copy", name = source.name.clone()).chars().take(100).collect();
    let permissions = source.permissions & view.own_permissions();
    let mut order: Vec<Id> = rx::untracked(|| model.roles(&view)).iter().map(|role| role.id).collect();
    model.creating.set(true);
    view::spawn(async move {
        let Ok(created) = guild_commands::create_role(guild, &name, Some(source.color), Some(permissions), None).await else {
            return create_failed(model);
        };
        order.retain(|id| *id != created.id);
        let place = order.iter().position(|id| *id == source_id).map_or(order.len(), |place| place + 1);
        order.insert(place, created.id);
        model.optimistic_order.set(Some(order.clone()));
        let patch = wire::Role {
            id: created.id,
            hoist: Field::Is(source.hoist),
            mentionable: Field::Is(source.mentionable),
            ..Default::default()
        };
        if guild_commands::update_role(guild, created.id, &patch).await.is_err() {
            model.optimistic_order.set(None);
            return create_failed(model);
        }
        let locked = |id: Id| id != created.id && view.guild.roles.get(&id).is_none_or(|role| view.is_locked(role));
        let order = create_submittable_role_order_ids(guild, &order, locked);
        if !order.is_empty() && guild_commands::set_role_order(guild, &order).await.is_err() {
            model.optimistic_order.set(None);
        }
        told(tr!("Role created successfully"));
    });
}

/// The role to show once this one is gone.
fn next_role(model: RolesModel, id: Id) -> Option<Id> {
    rx::untracked(|| {
        let roles = model.roles(&model.view()?);
        let place = roles.iter().position(|role| role.id == id)?;
        roles.get(place + 1).or(roles.first()).map(|role| role.id)
    })
}

fn delete_failed(role: &GuildRole) {
    let message = jsx! {
        <>
            {said("We couldn't delete ")}
            <strong data-flx="app.role-delete-failed-modal.strong">{said(format!("\"{}\"", role.name))}</strong>
            {said(". Try again.")}
        </>
    };
    show_generic_error_modal_later(Some(tr!("Couldn't delete role")), message);
}

/// From the menu: at once.
pub fn delete(model: RolesModel, role: Rc<GuildRole>) {
    let next = next_role(model, role.id);
    view::spawn(async move { delete_and_go_on(model, role, next).await });
}

async fn delete_and_go_on(model: RolesModel, role: Rc<GuildRole>, next: Option<Id>) {
    match guild_commands::delete_role(model.guild_id, role.id).await {
        Ok(()) => {
            told(tr!("Role deleted successfully"));
            if rx::untracked(|| model.selected.get()) == Some(role.id) {
                model.selected.set(next);
            }
        }
        Err(_) => delete_failed(&role),
    }
}

/// From the page: asks first.
pub fn ask_to_delete(model: RolesModel, role: Rc<GuildRole>) {
    let next = next_role(model, role.id);
    let run = Callback::new(with!((role) move |_: bool| {
        let role = role.clone();
        ui::utils::work(delete_and_go_on(model, role, next))
    }));
    modal_commands::push(move || {
        let description = jsx! {
            <div data-flx="guild.guild-tabs.guild-roles-tab.handle-delete-role.div">
                {said("Are you sure you want to delete the ")}
                <strong data-flx="guild.guild-tabs.guild-roles-tab.handle-delete-role.strong">{said(role.name.clone())}</strong>
                {said(" role? Any members with this role will no longer have it.")}
            </div>
        };
        jsx! {
            <ConfirmModal title={tr!("Delete role")} description={description} primaryText={tr!("Delete role")} primaryVariant={ButtonVariant::Danger}
                secondaryText={texts::CANCEL} onPrimary={run.clone()} />
        }
    });
}
