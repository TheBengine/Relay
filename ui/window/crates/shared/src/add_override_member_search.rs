// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/AddOverrideMemberSearch.ts

use crate::match_sorter::match_sorter;
use base::{Id, Str};
use state::user::nickname_utils::get_nickname;
use state::member::member_search::{member_search, MemberSearchResult};
use state::member::member_search_worker::MemberSearchFilters;
use state::{guild_members, GuildMember};
use std::rc::Rc;
use view::prelude::*;

const SEARCH_DEBOUNCE_MS: i32 = 300;

pub fn get_override_member_label(member: &GuildMember, guild: Id) -> Str {
    get_nickname(&member.user, Some(guild), None)
}

fn match_override_members(members: Vec<Rc<GuildMember>>, guild: Id, query: &str) -> Vec<Rc<GuildMember>> {
    if let Some((name, tag)) = query.split_once('#') {
        let (name, tag) = (name.to_lowercase(), tag.to_lowercase());
        let starts = |text: &str| text.to_lowercase().starts_with(&name);
        let fits = |member: &Rc<GuildMember>| {
            (starts(&member.user.username) || member.nick.as_deref().is_some_and(starts)) && member.user.discriminator.starts_with(&tag)
        };
        return members.into_iter().filter(fits).collect();
    }
    match_sorter(members, query.trim(), |member| {
        let named = [get_override_member_label(member, guild), member.nick.clone().unwrap_or_default()];
        named.into_iter().chain([member.user.username.clone(), member.user.tag()]).collect()
    })
}

pub struct OverrideMemberSelection<'a> {
    pub cached_members: Vec<Rc<GuildMember>>,
    /// What the search found, best first.
    pub worker_member_ids: &'a [Id],
    pub excluded_ids: &'a [Id],
    pub guild: Id,
    pub query: &'a str,
    pub limit: usize,
}

pub fn select_override_members(asked: OverrideMemberSelection) -> Vec<Rc<GuildMember>> {
    let OverrideMemberSelection { mut cached_members, worker_member_ids, excluded_ids, guild, query, limit } = asked;
    cached_members.retain(|member| !excluded_ids.contains(&member.user.id));
    for id in worker_member_ids.iter().filter(|id| !excluded_ids.contains(id)) {
        if !cached_members.iter().any(|member| member.user.id == *id) {
            cached_members.extend(state::guild_members().get_member(guild, *id));
        }
    }
    let query = query.trim();
    let mut found = if query.is_empty() { cached_members } else { match_override_members(cached_members, guild, query) };
    let ranks: &[Id] = if query.is_empty() { &[] } else { worker_member_ids };
    let label = |member: &Rc<GuildMember>| get_override_member_label(member, guild).to_lowercase();
    let mut keyed: Vec<_> = found
        .drain(..)
        .map(|member| (ranks.iter().position(|id| *id == member.user.id).unwrap_or(usize::MAX), label(&member), member))
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| base::time::compare(&a.1, &b.1, &base::time::system_locale(), "{}")));
    keyed.into_iter().take(limit).map(|(_, _, member)| member).collect()
}

/// The people whom the search finds, while something is typed.
pub fn use_member_search(guild: Id, query: State<Str>, limit: usize) -> State<Vec<Id>> {
    let found = use_state(Vec::<Id>::new);
    use_effect((query.get(), guild), move || {
        let asked = rx::untracked(|| query.get());
        let asked = asked.trim().split('#').next().unwrap_or_default().trim().to_owned();
        if asked.is_empty() {
            found.set(Vec::new());
            return None;
        }
        let deliver = move |results: Vec<MemberSearchResult>| {
            found.set(results.into_iter().map(|result| result.id).collect());
        };
        let context = member_search().get_search_context(deliver, limit);
        let filters = MemberSearchFilters { guild: Some(guild), ..Default::default() };
        context.begin_search(&asked, filters, Default::default(), Default::default(), Default::default());
        let loaded = rx::untracked(|| guild_members().is_guild_fully_loaded(guild));
        let timer = (!loaded).then(|| {
            Timer::after(SEARCH_DEBOUNCE_MS, move || {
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
