// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/guild_overview_tab/sections/OwnerTransferSection.tsx

use super::guild_overview_tab::SettingsSection;
use crate::guild::transfer_ownership_modal::TransferOwnershipModal;
use base::{tr, Id};
use css::OwnerTransferSection as styles;
use icons::WarningIcon;
use shared::add_override_member_search::{get_override_member_label, select_override_members, OverrideMemberSelection};
use shared::avatars::Avatar;
use shared::user_card::UserCard;
use state::member::member_search::{member_search, MemberSearchResult};
use state::member::member_search_worker::MemberSearchFilters;
use state::{guild_members, guilds, users, GuildMember};
use std::rc::Rc;
use ui::combobox::{Combobox, ComboboxOption};
use ui::commands::modal_commands;
use ui::{Button, ButtonVariant};
use view::prelude::*;

const MEMBER_LIMIT: usize = 10;
const SEARCH_DEBOUNCE_MS: i32 = 300;

/// The person whose number `query` is.
fn user_id(query: &str) -> Option<Id> {
    let fits = (15..=20).contains(&query.len()) && query.bytes().all(|byte| byte.is_ascii_digit());
    fits.then(|| query.parse().ok()).flatten()
}

fn use_found_members(guild_id: Id, query: State<Str>) -> State<Vec<Id>> {
    let found = use_state(Vec::<Id>::new);
    use_effect((query.get(), guild_id), move || {
        let asked = rx::untracked(|| query.get()).trim().to_owned();
        if asked.is_empty() {
            found.set(Vec::new());
            return None;
        }
        let deliver = move |results: Vec<MemberSearchResult>| found.set(results.into_iter().map(|result| result.id).collect());
        let context = member_search().get_search_context(deliver, MEMBER_LIMIT);
        let filters = MemberSearchFilters { guild: Some(guild_id), ..Default::default() };
        context.begin_search(&asked, filters, Default::default(), Default::default(), Default::default());
        let timer = Timer::after(SEARCH_DEBOUNCE_MS, move || {
            let wanted = user_id(&asked).filter(|id| guild_members().get_member(guild_id, *id).is_none());
            if !guild_members().is_guild_fully_loaded(guild_id) {
                view::spawn(async move { member_search().fetch_members_in_background(&asked, &[guild_id], Some(guild_id)).await });
            }
            if let Some(id) = wanted {
                view::spawn(async move {
                    let _ = guild_members().fetch_members(guild_id, None, None, Some(vec![id]), None, false).await;
                });
            }
        });
        Some(move || {
            drop(timer);
            context.destroy();
        })
    });
    found
}

/// Only the owner sees it.
#[component]
pub fn OwnerTransferSection(guild_id: Id) -> Node {
    let query = use_state(Str::default);
    let selected_id = use_state(|| None::<Str>);
    let found = use_found_members(guild_id, query);
    let me = users().current_user_id();
    if guilds().get_guild(guild_id).is_none_or(|guild| Some(guild.owner_id) != me) {
        return Node::Empty;
    }
    let is_eligible = |member: &Rc<GuildMember>| !member.user.bot && Some(member.user.id) != me;
    let member = |id: Id| guild_members().get_member(guild_id, id);
    let mut cached_members = guild_members().get_members(guild_id);
    cached_members.retain(is_eligible);
    let mut found_ids = found.get();
    found_ids.retain(|id| member(*id).as_ref().is_some_and(is_eligible));
    let typed = query.get();
    let members = select_override_members(OverrideMemberSelection {
        cached_members,
        worker_member_ids: &found_ids,
        excluded_ids: &[],
        guild: guild_id,
        query: &typed,
        limit: MEMBER_LIMIT,
    });
    let selected = selected_id.get().and_then(|id| member(id.parse().ok()?));
    let by_id = user_id(typed.trim()).and_then(member);
    let mut offered: Vec<Rc<GuildMember>> = [selected.clone(), by_id].into_iter().flatten().filter(is_eligible).collect();
    offered.retain(|member| !members.iter().any(|other| other.user.id == member.user.id));
    offered.extend(members);
    let options: Vec<ComboboxOption> = offered
        .iter()
        .map(|member| ComboboxOption::new(member.user.id.to_string(), get_override_member_label(member, guild_id)))
        .collect();
    let render_option = Callback::new(move |(option, _): (ComboboxOption, bool)| {
        let member = offered.iter().find(|member| option.value.as_deref() == Some(member.user.id.to_string().as_str()));
        jsx! {
            <span className={styles::option} data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.option">
                {member.map(|member| jsx! {
                    <Avatar user={member.user.clone()} size={24} guildId={guild_id}
                        data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.option-avatar" />
                })}
                <span className={styles::optionLabel} data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.option-label">
                    {option.label}
                </span>
            </span>
        }
    });
    let card = selected.map(|member| {
        let user = member.user.clone();
        let begin = with!((user) move || {
            let user = user.clone();
            modal_commands::push(move || jsx!(<TransferOwnershipModal guildId={guild_id} targetUser={user.clone()} />));
        });
        let icon = jsx!(<WarningIcon size={16} weight="fill" data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.warning-icon" />);
        jsx! {
            <UserCard user={user} guildId={guild_id}>
                <Button variant={ButtonVariant::Danger} leftIcon={icon} onClick={begin}
                    data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.button.begin-transfer-ownership">
                    {tr!("Transfer ownership")}
                </Button>
            </UserCard>
        }
    });
    jsx! {
        <SettingsSection title={tr!("Transfer community ownership")}
            description={tr!("Make another member the owner of this community. You cannot undo this.").into_node()}>
            <div className={styles::search} data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.search">
                <Combobox value={selected_id.get()} options={options} onChange={move |value: Option<Str>| selected_id.set(value)}
                    onInputValueChange={move |value: Str| query.set(value)} filterOption={Callback::new(|_| true)} isClearable
                    blurInputOnSelect={false} placeholder={tr!("Search members")} aria-label={tr!("Search members")} renderOption={render_option}
                    data-flx="guild.guild-tabs.guild-overview-tab.owner-transfer-section.member-combobox" />
                {card}
            </div>
        </SettingsSection>
    }
}
