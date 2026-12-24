// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/QuickSwitcherResultGenerators.ts

use super::candidates::{channel_entry, user_entry, CandidateSets};
use super::entry::{Entry, Target};
use base::constants::channel_constants::channel_types;
use base::constants::notification_constants::message_notifications;
use base::constants::user_constants::relationship_types;
use base::{tr, Id, Permissions, Str};
use rustc_hash::{FxHashMap, FxHashSet};
use state::search::destination_search_sources::ForwardSearchCandidates;
use state::channel::channel_utils::compare_channels;
use state::search::forward_destination_query::ForwardResultType;
use state::search::forward_destination_search::*;
use state::search::search_text_matching::{score_search_term, unicode_confusables, SearchTerm};
use state::user::nickname_utils::{format_nickname_for_streamer_mode, format_user_tag_for_streamer_mode};
use state::{
    channels, guild_members, guilds, messaging_messages, navigation, permission, read_states, relationships, selected_channel,
    selected_guild, user_guild_settings, users, Channel, GuildMember,
};
use std::cell::RefCell;
use std::rc::Rc;

const HISTORY_LIMIT: usize = 8;
const PREVIOUS_CHANNELS_WITH_SECTIONS: usize = 3;
const PREVIOUS_CHANNELS_ALONE: usize = 7;
const HISTORY_HIDDEN_FROM_SECTIONS: usize = 3;
const CATEGORY_LIMIT: usize = 5;
const MODE_LIMIT: usize = 100;
const RECENT_AUTHOR_LIMIT: usize = 100;
const SCORE_SCALE: f64 = 1000.0;
const LISTING_TEXT_SCORE: f64 = 7.0;
const LISTING_VOICE_IN_TEXT_SCORE: f64 = 6.0;
const LISTING_FRECENCY_BONUS: f64 = 3.0;

/// What a sign in front of the query narrows it to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// `@`: friends and the community that is open.
    Users,
    /// `@@`
    AllUsers,
    /// `#`
    TextChannels,
    /// `!`
    VoiceChannels,
    /// `*`
    Guilds,
}

pub fn parse_prefix(query: &str) -> (Option<Mode>, &str) {
    let signs = [
        ("@@", Mode::AllUsers),
        ("@", Mode::Users),
        ("#", Mode::TextChannels),
        ("!", Mode::VoiceChannels),
        ("*", Mode::Guilds),
    ];
    let found = signs.into_iter().find_map(|(sign, mode)| Some((Some(mode), query.strip_prefix(sign)?.trim())));
    found.unwrap_or((None, query.trim()))
}

pub struct SearchContext {
    pub sets: Rc<CandidateSets>,
    pub sources: Rc<ForwardSearchCandidates>,
}

struct Ranked {
    entry: Entry,
    matched_text: Str,
    score: f64,
}

fn get_current_channel_id() -> Option<Id> {
    navigation().channel_id().or_else(|| selected_channel().current_channel_id())
}

pub fn get_current_guild_id() -> Option<Id> {
    selected_guild().selected_guild_id().filter(|id| *id != Id::ME && guilds().get_guild(*id).is_some())
}

fn is_channel_visible(channel: &Channel) -> bool {
    channel.guild_id.is_none() || permission().can(Permissions::VIEW_CHANNEL, channel)
}

fn collect_channel_results(ids: impl IntoIterator<Item = Id>, seen: &mut FxHashSet<Id>) -> Vec<Entry> {
    let mut results = Vec::new();
    for id in ids {
        let channel = channels().get_channel(id).filter(|channel| !seen.contains(&id) && is_channel_visible(channel));
        if let Some(entry) = channel.and_then(|channel| channel_entry(&channel)) {
            seen.insert(id);
            results.push(entry);
        }
    }
    results
}

fn is_unread_in_current_community(channel: &Channel) -> bool {
    matches!(channel.kind, channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT)
        && is_channel_visible(channel)
        && !user_guild_settings().is_muted_at_any_level(channel.guild_id, channel.id)
        && read_states().has_unread(channel.id)
        && user_guild_settings().resolved_guild_unread_badges_level(channel) == Some(message_notifications::ALL_MESSAGES.into())
}

/// Without a query: where this user was, where they are mentioned, and what they have not read here.
pub fn generate_default_results() -> Vec<Entry> {
    let current = get_current_channel_id();
    let mut history: Vec<Id> = Vec::new();
    for visit in selected_channel().sorted_recent_visits() {
        if Some(visit.channel_id) != current && !history.contains(&visit.channel_id) {
            history.push(visit.channel_id);
        }
    }
    history.truncate(HISTORY_LIMIT - 1);
    let mut previous = collect_channel_results(history, &mut FxHashSet::default());
    let shown = previous.iter().take(HISTORY_HIDDEN_FROM_SECTIONS).filter_map(Entry::channel_id);
    let mut seen: FxHashSet<Id> = shown.chain(current).collect();
    let mut sections = Vec::new();
    let mentions = collect_channel_results(read_states().mention_channel_ids().into_iter().rev(), &mut seen);
    if !mentions.is_empty() {
        sections.push(Entry::header("section-mentions", tr!("Mentions")));
        sections.extend(mentions);
    }
    if let Some(guild_id) = get_current_guild_id() {
        let mut unread: Vec<Rc<Channel>> = channels().get_guild_channels(guild_id).iter().cloned().collect();
        unread.retain(|channel| is_unread_in_current_community(channel));
        unread.sort_by(|a, b| compare_channels(a, b));
        let unread = collect_channel_results(unread.iter().map(|channel| channel.id), &mut seen);
        if !unread.is_empty() {
            sections.push(Entry::header("section-unread", tr!("Unread channels")));
            sections.extend(unread);
        }
    }
    previous.truncate(if sections.is_empty() { PREVIOUS_CHANNELS_ALONE } else { PREVIOUS_CHANNELS_WITH_SECTIONS });
    if previous.is_empty() {
        return sections;
    }
    let mut results = vec![Entry::header("section-previous", tr!("Previous channels"))];
    results.extend(previous);
    results.extend(sections);
    results
}

fn get_mode_header(mode: Mode) -> Entry {
    match mode {
        Mode::Users | Mode::AllUsers => {
            let guild = get_current_guild_id().filter(|_| mode == Mode::Users).and_then(|id| guilds().get_guild(id));
            let title = match guild {
                Some(guild) => tr!("Searching friends and members of {communityName}", communityName = guild.name.clone()),
                None => tr!("Searching all users"),
            };
            Entry::header("query-user", title)
        }
        Mode::TextChannels => Entry::header("query-text_channel", tr!("Searching text channels")),
        Mode::VoiceChannels => Entry::header("query-voice_channel", tr!("Searching voice channels")),
        Mode::Guilds => Entry::header("query-guild", tr!("Searching communities")),
    }
}

fn build_user_entry(id: Id, sets: &CandidateSets) -> Option<Entry> {
    sets.users.get(&id).cloned().or_else(|| Some(user_entry(users().get_user(id)?, None)))
}

fn to_ranked(results: Vec<ForwardSearchResult>, sets: &CandidateSets) -> Vec<Ranked> {
    let ranked = results.into_iter().filter_map(|result| {
        let entry = match result.kind {
            ForwardResultType::User => build_user_entry(result.id, sets),
            ForwardResultType::GroupDm => sets.dms.get(&result.id).cloned(),
            _ => sets.channels.get(&result.id).cloned(),
        };
        Some(Ranked { entry: entry?, matched_text: result.matched_text, score: result.score })
    });
    ranked.collect()
}

fn sort_ranked(ranked: &mut [Ranked]) {
    let comparable = |ranked: &Ranked| ForwardSearchResult {
        matched_text: ranked.matched_text.clone(),
        id: Id::ME,
        score: ranked.score,
        kind: if matches!(ranked.entry.target, Target::User(..)) { ForwardResultType::User } else { ForwardResultType::TextChannel },
    };
    ranked.sort_by(|left, right| compare_search_results(&comparable(left), &comparable(right)));
}

/// Somebody found by another name is shown with that one.
fn ranked_to_result(ranked: Ranked) -> Entry {
    let Ranked { mut entry, matched_text, .. } = ranked;
    if let Target::User(user, _) = &entry.target {
        let is_plain = matched_text.is_empty()
            || matched_text == user.username
            || *matched_text == *user.id.to_string()
            || matched_text == format_user_tag_for_streamer_mode(user);
        if !is_plain {
            entry.title = format_nickname_for_streamer_mode(&matched_text);
        }
    }
    entry
}

fn current_user() -> FxHashSet<Id> {
    users().current_user_id().into_iter().collect()
}

fn merge_member_search_users(known: &[ForwardUserCandidate], found: &[Rc<GuildMember>]) -> Vec<ForwardUserCandidate> {
    let mut ids: FxHashSet<Id> = known.iter().map(|user| user.id).collect();
    let mut all = known.to_vec();
    all.extend(found.iter().filter(|member| ids.insert(member.user.id)).map(|member| ForwardUserCandidate {
        friend_alias: None,
        global_name: member.user.global_name.clone(),
        id: member.user.id,
        nicknames: member.nick.iter().cloned().collect(),
        username: member.user.username.clone(),
    }));
    all
}

fn is_friend_or_member(id: Id, guild_id: Id) -> bool {
    relationships().get_relationship(id).is_some_and(|relationship| relationship.kind == relationship_types::FRIEND)
        || guild_members().get_member(guild_id, id).is_some()
}

fn score_navigation(query: &str, entries: &[Entry], limit: usize) -> Vec<Ranked> {
    let term = SearchTerm::new(query.to_lowercase());
    let ranked = entries.iter().filter_map(|entry| {
        let score = score_search_term(&entry.title.to_lowercase(), &term, true);
        (score > 0.0).then(|| Ranked { entry: entry.clone(), matched_text: entry.title.clone(), score: SCORE_SCALE * score })
    });
    let mut ranked: Vec<Ranked> = ranked.collect();
    ranked.sort_by(|left, right| right.score.total_cmp(&left.score));
    ranked.truncate(limit);
    ranked
}

fn search_guild_entries(query: &str, context: &SearchContext, limit: usize) -> Vec<Ranked> {
    let sources = &context.sources;
    let here = get_current_guild_id().into_iter().collect();
    let found = search_guilds(query, &sources.guilds, &sources.weights.guilds, &here, limit, true);
    let ranked = found.into_iter().filter_map(|result| {
        let id = result.id.to_string();
        let entry = context.sets.guilds.iter().find(|entry| *entry.id == *id)?.clone();
        Some(Ranked { entry, matched_text: result.matched_text, score: result.score })
    });
    ranked.collect()
}

fn search_category(category: usize, search: &str, context: &SearchContext, limit: usize) -> Vec<Ranked> {
    let SearchContext { sets, sources } = context;
    let confusables = unicode_confusables();
    match category {
        0 => to_ranked(search_users(search, &sources.users, &sources.weights.users, &current_user(), confusables, limit), sets),
        1 => to_ranked(search_group_dms(search, &sources.group_dms, &sources.weights.group_dms, confusables, limit), sets),
        2 => {
            let weights = &sources.weights.text_channel;
            to_ranked(search_channels(search, &sources.channels, ForwardChannelKind::Text, weights, limit, true), sets)
        }
        3 => search_guild_entries(search, context, limit),
        4 => score_navigation(search, &sets.virtual_guilds, limit),
        _ => score_navigation(search, &sets.settings, limit),
    }
}

pub fn generate_general_results(search: &str, context: &SearchContext) -> Vec<Entry> {
    let mut categories: Vec<Vec<Ranked>> = (0..6).map(|n| search_category(n, search, context, CATEGORY_LIMIT)).collect();
    let mut filled = (0..6).filter(|n| categories.get(*n).is_some_and(|found| !found.is_empty()));
    // Only one kind of thing is found: then more of it.
    if let (Some(only), None) = (filled.next(), filled.next()) {
        categories = vec![search_category(only, search, context, MODE_LIMIT)];
    }
    let mut seen = FxHashSet::default();
    let mut ranked: Vec<Ranked> = categories.into_iter().flatten().filter(|ranked| seen.insert(ranked.entry.key())).collect();
    sort_ranked(&mut ranked);
    ranked.into_iter().map(ranked_to_result).collect()
}

fn list_recent_authors(sets: &CandidateSets) -> Vec<Entry> {
    let Some(channel_id) = get_current_channel_id() else { return Vec::new() };
    let guild_id = channels().get_channel(channel_id).and_then(|channel| channel.guild_id);
    let me = users().current_user_id();
    let authors = RefCell::new((Vec::new(), FxHashSet::default()));
    if let Some(messages) = messaging_messages().get_cached_messages(channel_id) {
        messages.search_from_newest(|message| {
            let author = &message.author;
            let (found, seen) = &mut *authors.borrow_mut();
            if Some(author.id) == me || author.bot || seen.contains(&author.id) {
                return false;
            }
            if guild_id.is_some_and(|guild_id| guild_members().get_member(guild_id, author.id).is_none()) {
                return false;
            }
            seen.insert(author.id);
            found.extend(build_user_entry(author.id, sets));
            found.len() >= RECENT_AUTHOR_LIMIT
        });
    }
    authors.into_inner().0
}

fn list_channels(voice: bool, context: &SearchContext) -> Vec<Entry> {
    let guild_id = get_current_guild_id();
    let order: FxHashMap<Id, usize> = guilds().get_guild_ids().into_iter().zip(0..).collect();
    let place = |channel: &Channel| channel.guild_id.and_then(|id| order.get(&id).copied()).unwrap_or(0);
    let pool = context.sources.channels.iter().filter_map(|candidate| {
        let is_voice = candidate.kind == ForwardChannelKind::Voice;
        if !candidate.can_access || (voice && !is_voice) || (!voice && is_voice && guild_id.is_some()) {
            return None;
        }
        let channel = channels().get_channel(candidate.id)?;
        if guild_id.is_some() && channel.guild_id != guild_id {
            return None;
        }
        let base = if !voice && is_voice { LISTING_VOICE_IN_TEXT_SCORE } else { LISTING_TEXT_SCORE };
        let most = if base >= LISTING_TEXT_SCORE { 10.0 } else { 7.0 };
        let score = if candidate.has_frecency { f64::min(base + LISTING_FRECENCY_BONUS, most) } else { base };
        Some((score, channel))
    });
    let mut pool: Vec<(f64, Rc<Channel>)> = pool.collect();
    pool.sort_by(|(left_score, left), (right_score, right)| {
        let by_place = || place(left).cmp(&place(right));
        right_score.total_cmp(left_score).then_with(by_place).then_with(|| compare_channels(left, right))
    });
    pool.iter().take(MODE_LIMIT).filter_map(|(_, channel)| context.sets.channels.get(&channel.id).cloned()).collect()
}

fn search_mode_users(search: &str, mode: Mode, context: &SearchContext, members: &[Rc<GuildMember>]) -> Vec<Ranked> {
    let SearchContext { sets, sources } = context;
    let mut people = merge_member_search_users(&sources.users, members);
    if let Some(guild_id) = get_current_guild_id().filter(|_| mode == Mode::Users) {
        people.retain(|user| is_friend_or_member(user.id, guild_id));
    }
    let weights = &sources.weights.users;
    to_ranked(search_users(search, &people, weights, &current_user(), unicode_confusables(), MODE_LIMIT), sets)
}

pub fn generate_query_mode_results(
    mode: Mode,
    search: &str,
    context: &SearchContext,
    members: &[Rc<GuildMember>],
) -> Vec<Entry> {
    let SearchContext { sets, sources } = context;
    let mut results = vec![get_mode_header(mode)];
    if search.is_empty() {
        results.extend(match mode {
            Mode::Users | Mode::AllUsers => list_recent_authors(sets),
            Mode::TextChannels => list_channels(false, context),
            Mode::VoiceChannels => list_channels(true, context),
            Mode::Guilds => sets.guilds.iter().chain(&sets.virtual_guilds).cloned().collect(),
        });
        return results;
    }
    let channels = |kind, weights| to_ranked(search_channels(search, &sources.channels, kind, weights, MODE_LIMIT, true), sets);
    let ranked = match mode {
        Mode::Users | Mode::AllUsers => search_mode_users(search, mode, context, members),
        Mode::TextChannels => channels(ForwardChannelKind::Text, &sources.weights.text_channel),
        Mode::VoiceChannels => channels(ForwardChannelKind::Voice, &sources.weights.voice_channel),
        Mode::Guilds => {
            let mut found = search_guild_entries(search, context, MODE_LIMIT);
            found.extend(score_navigation(search, &sets.virtual_guilds, MODE_LIMIT));
            sort_ranked(&mut found);
            found
        }
    };
    results.extend(ranked.into_iter().map(ranked_to_result));
    results
}

/// The member the search found, from any community.
pub fn resolve_member(id: Id) -> Option<Rc<GuildMember>> {
    guilds().get_guild_ids().into_iter().find_map(|guild_id| guild_members().get_member(guild_id, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sign_in_front() {
        assert_eq!(parse_prefix("@@ Mira "), (Some(Mode::AllUsers), "Mira"));
        assert_eq!(parse_prefix("@Mira"), (Some(Mode::Users), "Mira"));
        assert_eq!(parse_prefix("#"), (Some(Mode::TextChannels), ""));
        assert_eq!(parse_prefix(" #general"), (None, "#general"));
    }
}
