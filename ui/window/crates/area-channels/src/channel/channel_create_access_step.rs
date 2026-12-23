// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/ChannelCreateAccessStep.tsx

use super::channel_create_modal_utils::ChannelCreateOverwrite;
use base::{tr, Id};
use css::ChannelCreateModal as styles;
use icons::MagnifyingGlassIcon;
use shared::add_override_member_search::{get_override_member_label, select_override_members, OverrideMemberSelection};
use shared::avatar::Avatar;
use shared::match_sorter::match_sorter;
use state::member::member_search::member_search;
use state::member::member_search_worker::MemberSearchFilters;
use state::{guild_members, guilds, Guild, GuildRole};
use std::rc::Rc;
use ui::checkbox::Checkbox;
use ui::components::form::Input;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const MEMBER_LIMIT: usize = 25;
const SEARCH_DEBOUNCE_MS: i32 = 300;

/// The people whom the search finds, while something is typed.
fn use_member_search(guild: Id, query: State<Str>) -> State<Vec<Id>> {
    let found = use_state(Vec::<Id>::new);
    use_effect((query.get(), guild), move || {
        let asked = rx::untracked(|| query.get());
        let asked = asked.trim().to_owned();
        if asked.is_empty() {
            found.set(Vec::new());
            return None;
        }
        let deliver = move |results: Vec<state::member::member_search::MemberSearchResult>| {
            found.set(results.into_iter().map(|result| result.id).collect());
        };
        let context = member_search().get_search_context(deliver, MEMBER_LIMIT);
        let filters = MemberSearchFilters { guild: Some(guild), ..Default::default() };
        context.begin_search(&asked, filters, Default::default(), Default::default(), Default::default());
        let loaded = rx::untracked(|| guild_members().is_guild_fully_loaded(guild));
        let timer = (!loaded).then(|| {
            view::Timer::after(SEARCH_DEBOUNCE_MS, move || {
                view::spawn(async move { member_search().fetch_members_in_background(&asked, &[guild], Some(guild)).await });
            })
        });
        Some(move || {
            drop(timer);
            context.destroy();
        })
    });
    found
}

fn roles_of(guild: &Guild, query: &str) -> Vec<Rc<GuildRole>> {
    let mut roles: Vec<Rc<GuildRole>> = guild.roles.values().filter(|role| role.id != guild.id).cloned().collect();
    roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    if query.trim().is_empty() { roles } else { match_sorter(roles, query.trim(), |role| vec![role.name.clone()]) }
}

/// Second step of a private channel: who may see it.
#[component]
pub fn ChannelCreateAccessStep(guild: Id, selected: Vec<ChannelCreateOverwrite>, on_change: Callback<Vec<ChannelCreateOverwrite>>) -> Node {
    let query = use_state(Str::default);
    let found = use_member_search(guild, query);
    let typed = query.get();
    let roles = guilds().get_guild(guild).map(|guild| roles_of(&guild, &typed)).unwrap_or_default();
    let members = select_override_members(OverrideMemberSelection {
        cached_members: guild_members().get_members(guild),
        worker_member_ids: &found.get(),
        excluded_ids: &[],
        guild,
        query: &typed,
        limit: MEMBER_LIMIT,
    });
    let is_selected = |entry: ChannelCreateOverwrite| selected.contains(&entry);
    let toggle = |entry: ChannelCreateOverwrite| {
        with!((selected, on_change) move |checked: bool| {
            let mut next = selected.clone();
            next.retain(|one| *one != entry);
            if checked {
                next.push(entry);
            }
            on_change.call(next);
        })
    };
    let role_row = |role: &Rc<GuildRole>| {
        let entry = ChannelCreateOverwrite { id: role.id, kind: 0 };
        jsx! {
            <div key={role.id} className={styles::accessRow} data-flx="channel.channel-create-access-step.role-row">
                <Checkbox checked={is_selected(entry)} onChange={toggle(entry)} data-flx="channel.channel-create-access-step.checkbox.role">
                    <span className={styles::accessLabel} data-flx="channel.channel-create-access-step.role-label">
                        <span className={styles::roleDot} style={style! { "background-color" => shared::role_color::get_role_swatch_color(role.color) }}
                            data-flx="channel.channel-create-access-step.role-dot" />
                        {role.name.clone()}
                    </span>
                </Checkbox>
            </div>
        }
    };
    let member_row = |member: &Rc<state::GuildMember>| {
        let entry = ChannelCreateOverwrite { id: member.user.id, kind: 1 };
        jsx! {
            <div key={member.user.id} className={styles::accessRow} data-flx="channel.channel-create-access-step.member-row">
                <Checkbox checked={is_selected(entry)} onChange={toggle(entry)} data-flx="channel.channel-create-access-step.checkbox.member">
                    <span className={styles::accessLabel} data-flx="channel.channel-create-access-step.member-label">
                        <Avatar user={&member.user} size={24} guild_id={guild} data-flx="channel.channel-create-access-step.avatar" />
                        {get_override_member_label(member, guild)}
                    </span>
                </Checkbox>
            </div>
        }
    };
    let glass = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16.0)} weight="bold" data-flx="channel.channel-create-access-step.magnifying-glass-icon" />
    };
    jsx! {
        <div className={styles::accessStep} data-flx="channel.channel-create-access-step.access-step">
            <div className={styles::accessSearch} data-flx="channel.channel-create-access-step.access-search">
                <Input type="text" value={typed.clone()} onChange={move |event: AnyEvent| query.set(event.value().into())}
                    placeholder={tr!("Search members or roles")} aria-label={tr!("Search members or roles")} autoComplete="off" leftIcon={glass}
                    data-flx="channel.channel-create-access-step.search-input.text" />
                <p className={styles::accessHint} data-flx="channel.channel-create-access-step.access-hint">
                    {tr!("Only the members and roles you pick, plus admins, can view this channel.")}
                </p>
            </div>
            <div className={styles::accessList} data-flx="channel.channel-create-access-step.access-list">
                {(!roles.is_empty()).then(|| jsx! {
                    <section className={styles::accessSection} data-flx="channel.channel-create-access-step.roles">
                        <h3 className={styles::accessHeading} data-flx="channel.channel-create-access-step.roles-heading">{tr!("Roles")}</h3>
                        {roles.iter().map(role_row).collect::<Vec<_>>()}
                    </section>
                })}
                {(!members.is_empty()).then(|| jsx! {
                    <section className={styles::accessSection} data-flx="channel.channel-create-access-step.members">
                        <h3 className={styles::accessHeading} data-flx="channel.channel-create-access-step.members-heading">{tr!("Members")}</h3>
                        {members.iter().map(member_row).collect::<Vec<_>>()}
                    </section>
                })}
                {(roles.is_empty() && members.is_empty()).then(|| jsx! {
                    <p className={styles::accessEmpty} data-flx="channel.channel-create-access-step.access-empty">
                        {tr!("No matching members or roles")}
                    </p>
                })}
            </div>
        </div>
    }
}
