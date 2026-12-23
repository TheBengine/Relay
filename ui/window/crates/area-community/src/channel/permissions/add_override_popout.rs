// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/AddOverridePopout.tsx

use super::channel_permissions_model::{MEMBER, ROLE};
use super::searchable_list_popout::{ListPopoutClasses, ListPopoutItem, ListPopoutSection, SearchableListPopout};
use crate::said;
use base::{texts, tr, Id};
use css::AddOverridePopout as styles;
use shared::add_override_member_search::{get_override_member_label, select_override_members, use_member_search, OverrideMemberSelection};
use shared::match_sorter::match_sorter;
use shared::permission_components::get_role_swatch_color;
use state::guild::guild_role::GuildRole;
use state::{guild_members, guilds};
use std::rc::Rc;
use shared::avatar::Avatar;
use view::prelude::*;

const MEMBERS_LIMIT: usize = 10;
const WORKER_RESULT_LIMIT: usize = 25;
const CLASSES: ListPopoutClasses = ListPopoutClasses {
    popout: styles::popoutContainer,
    search: styles::searchContainer,
    scroller: styles::scroller,
    section: styles::section,
    heading: styles::sectionHeader,
    option: styles::itemButton,
    empty: styles::emptyState,
};

/// `on_select` gets the number and what it is: 0 a role, 1 a member.
#[component]
pub fn AddOverridePopout(guild_id: Id, existing_overwrite_ids: Vec<Id>, on_select: Callback<(Id, u32)>, on_close: Callback) -> Node {
    let query = use_state(Str::default);
    let found = use_member_search(guild_id, query, WORKER_RESULT_LIMIT);
    let typed = query.get();
    let mut roles: Vec<Rc<GuildRole>> = guilds().get_guild(guild_id).map(|guild| guild.roles.values().cloned().collect()).unwrap_or_default();
    roles.retain(|role| !existing_overwrite_ids.contains(&role.id));
    roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    if !typed.trim().is_empty() {
        roles = match_sorter(roles, typed.trim(), |role| vec![role.name.clone(), role.id.to_string().into()]);
    }
    let members = select_override_members(OverrideMemberSelection {
        cached_members: guild_members().get_members(guild_id),
        worker_member_ids: &found.get(),
        excluded_ids: &existing_overwrite_ids,
        guild: guild_id,
        query: &typed,
        limit: MEMBERS_LIMIT,
    });
    let choose = |id: Id, kind: u32| {
        Callback::new(with!((on_select, on_close) move |()| {
            on_select.call((id, kind));
            on_close.run();
        }))
    };
    let role_items = roles.iter().map(|role| ListPopoutItem {
        id: format!("role-{}", role.id).into(),
        label: role.name.clone(),
        content: jsx! {
            <>
                <div className={styles::roleIndicator} style={style! { "background-color" => get_role_swatch_color(role.color) }}
                    data-flx="app.add-override-popout.role-items.role-indicator" />
                <span className={styles::itemLabel} data-flx="app.add-override-popout.role-items.item-label">{&role.name}</span>
            </>
        },
        on_select: choose(role.id, ROLE),
    });
    let member_items = members.iter().map(|member| {
        let label = get_override_member_label(member, guild_id);
        ListPopoutItem {
            id: format!("member-{}", member.user.id).into(),
            label: label.clone(),
            content: jsx! {
                <>
                    <Avatar user={member.user.clone()} size={12} className={styles::avatar} guildId={guild_id}
                        data-flx="app.add-override-popout.member-items.avatar" />
                    <span className={styles::itemLabel} data-flx="app.add-override-popout.member-items.item-label">{label}</span>
                </>
            },
            on_select: choose(member.user.id, MEMBER),
        }
    });
    let sections = vec![
        ListPopoutSection { id: "roles", heading: texts::ROLES.into_node(), items: role_items.collect() },
        ListPopoutSection { id: "members", heading: said(tr!("Members")), items: member_items.collect() },
    ];
    jsx! {
        <SearchableListPopout classes={CLASSES} placeholder={tr!("Search roles or members…")} searchLabel={tr!("Search roles or members")}
            listLabel={tr!("Roles and members")} noResults={said(tr!("No matches"))} sections={sections} query={query} onRequestClose={on_close} />
    }
}
