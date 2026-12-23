// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/message_search_bar/useMessageSearchAutocomplete.ts (what is offered)
// and MessageSearchBarUtils.ts (where it is looked for)

use crate::rules::search_filter_options::*;
use crate::rules::search_history::SearchHistoryEntry;
use crate::rules::search_query_parser::{get_searchable_guild_channels, resolve_search_channel_display_name};
use crate::rules::search_utils::Scope;
use base::{Id, Permissions, Str};
use rustc_hash::{FxHashMap, FxHashSet};
use shared::match_sorter::match_sorter;
use state::channel::channel_utils::get_dm_display_name;
use state::{channels, guild_members, guilds, permission, selected_channel, streamer_mode, users, Channel, User};
use std::rc::Rc;

/// Shown filters, people, channels, values, dates, what was searched before, or what plain text could mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutocompleteType {
    Filters,
    Users,
    Channels,
    Values,
    Date,
    /// Its options begin with the filters.
    History,
    Plaintext,
}
impl AutocompleteType {
    /// `isSearchValueMode`: the first one is chosen without asking.
    pub fn is_value(self) -> bool {
        matches!(self, Self::Users | Self::Channels | Self::Values | Self::Date)
    }
}

#[derive(Clone, PartialEq)]
pub enum Suggestion {
    Filter(SearchFilterOption),
    User(Rc<User>),
    Channel(Rc<Channel>),
    Value(SearchValueOption),
    Date { label: Str, value: Str },
    History(SearchHistoryEntry),
    /// Plain text that could be somebody or a channel, with the filter it would become.
    UserFor(&'static str, Rc<User>),
    ChannelFor(&'static str, Rc<Channel>),
}

pub const PLAINTEXT_SUGGESTION_FILTER_KEYS: [&str; 3] = ["from", "in", "mentions"];
pub const PLAINTEXT_SUGGESTIONS_PER_FILTER: usize = 3;
pub const MAX_FILTER_VALUE_SUGGESTIONS: usize = 12;
const MAX_BOOSTED_MEMBERS: usize = 300;

pub fn resolve_channel_suggestion_display_name(channel: &Channel) -> Str {
    if channel.is_group_dm() || channel.is_personal_notes() {
        return get_dm_display_name(channel);
    }
    resolve_search_channel_display_name(channel)
}

/// Whose members are searched.
#[derive(Clone, Copy, PartialEq)]
pub enum GuildSearchPlan {
    /// Only the people of the conversation.
    None,
    Guild(Id),
    All,
}
pub fn get_user_guild_search_plan(scope: Scope, guild_id: Option<Id>) -> GuildSearchPlan {
    match scope {
        Scope::Current => guild_id.map_or(GuildSearchPlan::None, GuildSearchPlan::Guild),
        Scope::AllGuilds | Scope::All | Scope::OpenDmsAndAllGuilds => GuildSearchPlan::All,
        Scope::AllDms | Scope::OpenDms => GuildSearchPlan::None,
    }
}

pub fn build_user_search_boosters(channel: &Channel, plan: GuildSearchPlan) -> FxHashMap<Id, f64> {
    let mut boosters = FxHashMap::default();
    if channel.is_dm() || channel.is_group_dm() || channel.is_personal_notes() {
        boosters.extend(channel.recipient_ids.iter().map(|id| (*id, 3.0)));
    }
    if let (GuildSearchPlan::All, Some(guild_id)) = (plan, channel.guild_id) {
        for member in guild_members().get_members(guild_id).iter().take(MAX_BOOSTED_MEMBERS) {
            boosters.entry(member.user.id).or_insert(2.0);
        }
    }
    boosters
}

/// Oneself and the people of the conversation.
pub fn suggest_people_here(channel: &Channel, term: &str, limit: usize) -> Vec<Rc<User>> {
    let mut known: Vec<Rc<User>> = users().get_current_user().into_iter().collect();
    for user in channel.recipient_ids.iter().filter_map(|id| users().get_user(*id)) {
        if known.iter().all(|one| one.id != user.id) {
            known.push(user);
        }
    }
    let mut found = match_sorter(known, term, |user| vec![user.username.clone(), user.tag()]);
    found.truncate(limit);
    found
}

fn channel_candidates(channel: &Rc<Channel>, scope: Scope) -> Vec<Rc<Channel>> {
    let mut found: Vec<Rc<Channel>> = Vec::new();
    let in_guild = channel.guild_id;
    if !streamer_mode().should_hide_personal_information() {
        match scope {
            Scope::Current if in_guild.is_none() => found.push(channel.clone()),
            Scope::Current | Scope::AllGuilds => {}
            _ => {
                found.extend(channels().get_private_channels().iter().cloned());
                if channel.is_dm() || channel.is_group_dm() {
                    found.push(channel.clone());
                }
            }
        }
    }
    let of_guilds: Vec<Id> = match scope {
        Scope::Current => in_guild.into_iter().collect(),
        Scope::AllGuilds | Scope::All | Scope::OpenDmsAndAllGuilds => channels().channels_by_guild().keys(),
        Scope::AllDms | Scope::OpenDms => Vec::new(),
    };
    let can_search = Permissions::VIEW_CHANNEL | Permissions::READ_MESSAGE_HISTORY;
    for guild_id in of_guilds {
        found.extend(get_searchable_guild_channels(guild_id).into_iter().filter(|one| permission().can(can_search, &**one)));
    }
    let mut seen = FxHashSet::default();
    found.retain(|one| seen.insert(one.id) && !resolve_channel_suggestion_display_name(one).is_empty());
    found
}

/// The channel one is in first, then those visited last, then by how well the name fits.
pub fn suggest_channels(channel: &Rc<Channel>, scope: Scope, term: &str, limit: usize) -> Vec<Rc<Channel>> {
    let mut visited = FxHashMap::default();
    for (index, visit) in selected_channel().sorted_recent_visits().into_iter().enumerate() {
        visited.entry(visit.channel_id).or_insert(index + 1);
    }
    let by_name = |one: &Rc<Channel>| vec![resolve_channel_suggestion_display_name(one)];
    let mut found = match_sorter(channel_candidates(channel, scope), term, by_name);
    found.sort_by_key(|one| if one.id == channel.id { 0 } else { visited.get(&one.id).copied().unwrap_or(usize::MAX) });
    found.truncate(limit);
    found
}

pub fn suggest_filters(options: &[SearchFilterOption], allowed: SearchFilterEligibility, word: &str) -> Vec<SearchFilterOption> {
    const MAX_TYPED_FILTERS: usize = 15;
    let word = word.to_lowercase();
    let fits = |option: &&SearchFilterOption| {
        let excludes = option.key.starts_with('-');
        allowed.allows(option)
            && match () {
                _ if word.is_empty() => !excludes,
                _ if word.starts_with('-') => (excludes && word == "-") || word.starts_with(option.syntax),
                _ => !excludes && option.syntax.contains(&word),
            }
    };
    let limit = if word.is_empty() { usize::MAX } else { MAX_TYPED_FILTERS };
    options.iter().filter(fits).take(limit).cloned().collect()
}

pub fn suggest_values(filter: &SearchFilterOption, term: &str) -> Vec<SearchValueOption> {
    let keys = |option: &&SearchValueOption| {
        let value = Str::from(option.value);
        [value.clone(), value].into_iter().chain(option.description.clone()).collect()
    };
    let found: Vec<&str> = match_sorter(&filter.values, term, keys).iter().map(|option| option.value).collect();
    filter.values.iter().filter(|option| found.contains(&option.value)).cloned().collect()
}

/// The communities whose members the server is asked for.
pub fn guilds_to_search(plan: GuildSearchPlan) -> Vec<Id> {
    match plan {
        GuildSearchPlan::None => Vec::new(),
        GuildSearchPlan::Guild(id) => guilds().get_guild(id).map(|guild| guild.id).into_iter().collect(),
        GuildSearchPlan::All => guilds().get_guilds().iter().map(|guild| guild.id).collect(),
    }
}
