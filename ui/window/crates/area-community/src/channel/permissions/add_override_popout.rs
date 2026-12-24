// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/AddOverridePopout.tsx

use super::channel_permissions_model::{MEMBER, ROLE};
use crate::said;
use base::{texts, tr, Id};
use css::AddOverridePopout as styles;
use shared::add_override_member_search::{get_override_member_label, select_override_members, use_member_search, OverrideMemberSelection};
use base::match_sorter::match_texts;
use shared::permission_components::get_role_swatch_color;
use state::guild::guild_role::GuildRole;
use state::{guild_members, guilds};
use std::rc::Rc;
use shared::avatars::Avatar;
use ui::searchable_list_popout::{SearchableListPopout, SearchableListPopoutItem, SearchableListPopoutSection};
use view::prelude::*;

const MEMBERS_LIMIT: usize = 10;
const WORKER_RESULT_LIMIT: usize = 25;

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
        roles = match_texts(roles, typed.trim(), |role| vec![role.name.clone(), role.id.to_string().into()]);
    }
    let members = select_override_members(OverrideMemberSelection {
        cached_members: guild_members().get_members(guild_id),
        worker_member_ids: &found.get(),
        excluded_ids: &existing_overwrite_ids,
        guild: guild_id,
        query: &typed,
        limit: MEMBERS_LIMIT,
    });
    let sections: Rc<[SearchableListPopoutSection]> = use_memo((roles.clone(), members.clone()), || {
        let choose = |id: Id, kind: u32| {
            Callback::new(with!((on_select, on_close) move |()| {
                on_select.call((id, kind));
                on_close.run();
            }))
        };
        let item = |id: String, label: Str, content: Node, on_select: Callback| SearchableListPopoutItem {
            id: id.into(),
            aria_label: label,
            render: Callback::new(move |_| content.clone()),
            search_values: Vec::new(),
            on_select,
            on_context_menu: None,
            is_selected: false,
        };
        let role_items = roles.iter().map(|role| {
            let content = jsx! {
                <>
                    <div className={styles::roleIndicator} style={style! { "background-color" => get_role_swatch_color(role.color) }}
                        data-flx="app.add-override-popout.role-items.role-indicator" />
                    <span className={styles::itemLabel} data-flx="app.add-override-popout.role-items.item-label">{&role.name}</span>
                </>
            };
            item(format!("role-{}", role.id), role.name.clone(), content, choose(role.id, ROLE))
        });
        let member_items = members.iter().map(|member| {
            let label = get_override_member_label(member, guild_id);
            let content = jsx! {
                <>
                    <Avatar user={member.user.clone()} size={12} className={styles::avatar} guildId={guild_id}
                        data-flx="app.add-override-popout.member-items.avatar" />
                    <span className={styles::itemLabel} data-flx="app.add-override-popout.member-items.item-label">{label.clone()}</span>
                </>
            };
            item(format!("member-{}", member.user.id), label, content, choose(member.user.id, MEMBER))
        });
        Rc::from([
            SearchableListPopoutSection { id: "roles".into(), heading: texts::ROLES.into_node(), items: role_items.collect() },
            SearchableListPopoutSection { id: "members".into(), heading: said(tr!("Members")), items: member_items.collect() },
        ])
    });
    jsx! {
        <SearchableListPopout
            className={styles::popoutContainer}
            searchClassName={styles::searchContainer}
            scrollerClassName={styles::scroller}
            sectionClassName={styles::section}
            sectionHeadingClassName={styles::sectionHeader}
            optionClassName={styles::itemButton}
            emptyStateClassName={styles::emptyState}
            placeholder={tr!("Search roles or members…")}
            searchInputAriaLabel={tr!("Search roles or members")}
            listAriaLabel={tr!("Roles and members")}
            noResultsLabel={said(tr!("No matches"))}
            sections={sections}
            disableInternalFiltering
            onSearchQueryChange={move |typed: Str| query.set(typed)}
            onRequestClose={on_close}
        />
    }
}
