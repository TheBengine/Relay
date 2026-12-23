// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/CloneExpressionMenuItem.tsx

use super::expression_menu_config::ExpressionItem;
use base::{tr, Id, Permissions};
use icons::CopyIcon;
use shared::guild_icon::GuildIcon;
use state::{advanced_settings, guilds, permission, Guild};
use std::cell::RefCell;
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use ui::commands::toast_commands;
use ui::dialogs::alerts::{show_expression_clone_failed_modal, ExpressionKind};
use view::prelude::*;

const RELEASE_DELAY_MS: i32 = 2000;
type CloneKey = (ExpressionKind, Id, Id);

thread_local! {
    /// `createKeyedActionGuard`: nothing is copied twice by two quick clicks.
    static IN_FLIGHT: RefCell<Vec<CloneKey>> = const { RefCell::new(Vec::new()) };
}

fn clone_into(item: ExpressionItem, id: Id, guild_id: Id) {
    let key = (item.kind(), id, guild_id);
    let is_new = IN_FLIGHT.with_borrow_mut(|keys| {
        let is_new = !keys.contains(&key);
        if is_new {
            keys.push(key);
        }
        is_new
    });
    if !is_new {
        return;
    }
    let target_name = guilds().get_guild(guild_id).map(|guild| guild.name.clone()).unwrap_or_default();
    view::spawn(async move {
        match item.clone_into(guild_id, id).await {
            Ok(()) => drop(toast_commands::success(item.cloned_text(&target_name))),
            Err(error) => {
                web::console::error_1(
                    &format!("[CloneExpression] Failed to clone {id} into {guild_id}: {error}").into(),
                );
                show_expression_clone_failed_modal(error.code.as_deref(), item.kind(), &target_name);
            }
        }
        std::mem::forget(Timer::after(RELEASE_DELAY_MS, move || {
            IN_FLIGHT.with_borrow_mut(|keys| keys.retain(|known| *known != key));
        }));
    });
}

/// The communities one may add to, by name, and whether they have room.
fn eligible_guilds(item: &ExpressionItem) -> Vec<(Rc<Guild>, bool)> {
    let may_add = |guild: &Rc<Guild>| {
        Some(guild.id) != item.guild_id() && permission().can(Permissions::MANAGE_EXPRESSIONS, &**guild)
    };
    let mut found: Vec<_> = guilds().get_guilds().into_iter().filter(may_add).collect();
    found.sort_by(|a, b| base::time::compare(&a.name, &b.name, "", "{}"));
    found.into_iter().map(|guild| (guild.clone(), item.slots_full(&guild))).collect()
}

#[component]
pub fn CloneExpressionMenuItem(item: ExpressionItem, on_close: Callback) -> Node {
    let id = item.id();
    let source_guild = item.guild_id().and_then(|id| guilds().get_guild(id));
    let metadata = id.map(|id| item.metadata(id));
    let shortcut_enabled = advanced_settings().expression_clone_shortcuts_enabled();
    let needs_metadata = shortcut_enabled && id.is_some() && source_guild.is_none();
    let is_unknown = metadata.as_ref().is_some_and(|it| it.data.is_none() && !it.loading && it.error.is_none());
    use_effect(
        (needs_metadata && is_unknown, id),
        with!((item) move || {
            if let Some(id) = id.filter(|_| needs_metadata && is_unknown) {
                view::spawn(item.fetch_metadata(id));
            }
        }),
    );
    let Some(id) = id.filter(|_| shortcut_enabled) else { return Node::Empty };
    let cloning_allowed = match &source_guild {
        Some(guild) => item.cloning_allowed(guild),
        None => metadata.as_ref().and_then(|it| it.data.as_ref()).is_some_and(|data| data.allow_cloning),
    };
    let is_loading_permission = needs_metadata && metadata.is_some_and(|it| it.loading);
    if !cloning_allowed && !is_loading_permission {
        return Node::Empty;
    }
    let eligible = eligible_guilds(&item);
    if eligible.is_empty() {
        return Node::Empty;
    }
    if is_loading_permission {
        return jsx! {
            <MenuGroup>
                <MenuItem icon={jsx! { <CopyIcon data-flx="ui.action-menu.items.clone-expression-menu-item.copy-icon" /> }}
                    disabled={true} hint={tr!("Checking access...")}
                    data-flx="ui.action-menu.items.clone-expression-menu-item.menu-item">{item.clone_label()}</MenuItem>
            </MenuGroup>
        };
    }
    let label = item.clone_label();
    let render = move || {
        let items = eligible.iter().map(|(guild, slots_full)| {
            let guild_id = guild.id;
            let pick = with!((item, on_close) move || {
                clone_into(item.clone(), id, guild_id);
                on_close.run();
            });
            jsx! {
                <MenuItem key={guild.id}
                    icon={jsx! {
                        <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} sizePx={16.0} />
                    }}
                    disabled={*slots_full} hint={slots_full.then(|| item.slots_full_label()).into_node()} onClick={pick}
                    data-flx="ui.action-menu.items.clone-expression-menu-item.menu-item.close">{guild.name.clone()}</MenuItem>
            }
        });
        jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
    };
    jsx! {
        <MenuGroup>
            <SubMenu label={label} render={render}
                data-flx="ui.action-menu.items.clone-expression-menu-item.menu-item-submenu" />
        </MenuGroup>
    }
}
