// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/ForwardDestinationSearch.ts

//! Where a message can be forwarded to, by what is typed; the quick switcher searches with it too.

use super::forward_destination_query::ForwardResultType;
use super::search_text_matching::{
    build_channel_search_terms, consume_best_search_term, fuzzy_search, score_search_term, strip_combining_marks, to_confusable_skeleton,
    Confusables, SearchTerm,
};
use base::{Id, Str};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Ordering;

const SCORE_SCALE: f64 = 1000.0;
const FRIEND_BOOST: f64 = 0.2;
const OPEN_DM_BOOST: f64 = 0.1;
const GROUP_DM_MEMBER_SCORE_CAP: f64 = 5.0;
const CHANNEL_CONTEXT_WEIGHT: f64 = 0.5;
const CHANNEL_CONTEXT_SCORE_CAP: f64 = 6.0;
const VOICE_IN_TEXT_SEARCH_PENALTY: f64 = 1.0;
const VOICE_IN_TEXT_SEARCH_FLOOR: f64 = 0.5;
const CHANNEL_FRECENCY_BONUS: f64 = 3.0;
const SNOWFLAKE_SCORE: f64 = 10.0;

pub type Weights = FxHashMap<Id, f64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForwardChannelKind {
    Text,
    Voice,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForwardUserCandidate {
    pub id: Id,
    pub username: Str,
    pub friend_alias: Option<Str>,
    pub global_name: Option<Str>,
    pub nicknames: Vec<Str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForwardGroupDmCandidate {
    pub id: Id,
    pub member_fields: Vec<Str>,
    pub name: Str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForwardChannelCandidate {
    pub id: Id,
    pub kind: ForwardChannelKind,
    pub name: Str,
    pub guild_name: Option<Str>,
    pub parent_name: Option<Str>,
    pub can_access: bool,
    pub has_frecency: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForwardGuildCandidate {
    pub id: Id,
    pub name: Str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrequentKind {
    /// With whom.
    Dm(Option<Id>),
    GroupDm,
    Guild,
    Text,
    Voice,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForwardFrequentItem {
    pub id: Id,
    pub kind: FrequentKind,
    pub score: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForwardSearchWeights {
    pub group_dms: Weights,
    pub guilds: Weights,
    pub text_channel: Weights,
    pub users: Weights,
    pub voice_channel: Weights,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForwardSearchResult {
    pub matched_text: Str,
    pub id: Id,
    pub score: f64,
    pub kind: ForwardResultType,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuildSearchResult {
    pub matched_text: Str,
    pub id: Id,
    pub score: f64,
}

pub struct ForwardSearch<'a> {
    pub query: &'a str,
    pub kinds: &'a [ForwardResultType],
    pub users: &'a [ForwardUserCandidate],
    pub group_dms: &'a [ForwardGroupDmCandidate],
    pub channels: &'a [ForwardChannelCandidate],
    pub excluded_ids: &'a FxHashSet<Id>,
    pub weights: &'a ForwardSearchWeights,
    pub confusables: &'a Confusables,
    pub limit: usize,
}

fn weight(weights: &Weights, id: Id) -> f64 {
    weights.get(&id).copied().unwrap_or(1.0)
}

pub fn build_forward_search_weights(
    dm_user_ids: impl IntoIterator<Item = Id>,
    frequent: &[ForwardFrequentItem],
    friend_ids: impl IntoIterator<Item = Id>,
) -> ForwardSearchWeights {
    let most = frequent.iter().fold(0.0, |most: f64, item| most.max(item.score));
    let mut weights = ForwardSearchWeights::default();
    for item in frequent {
        let (list, id) = match item.kind {
            FrequentKind::Dm(Some(recipient)) => (&mut weights.users, recipient),
            FrequentKind::GroupDm => (&mut weights.group_dms, item.id),
            FrequentKind::Guild => (&mut weights.guilds, item.id),
            FrequentKind::Text => (&mut weights.text_channel, item.id),
            FrequentKind::Voice => (&mut weights.voice_channel, item.id),
            FrequentKind::Dm(None) | FrequentKind::Other => continue,
        };
        list.insert(id, if most > 0.0 { 1.0 + item.score / most } else { 1.0 });
    }
    for id in friend_ids {
        *weights.users.entry(id).or_insert(1.0) += FRIEND_BOOST;
    }
    for id in dm_user_ids {
        *weights.users.entry(id).or_insert(1.0) += OPEN_DM_BOOST;
    }
    weights
}

pub fn search_forward_destinations(search: &ForwardSearch) -> Vec<ForwardSearchResult> {
    use ForwardResultType::*;
    let ForwardSearch { query, kinds, users, group_dms, channels, excluded_ids, weights, confusables, limit } = *search;
    if query.trim().is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    if kinds.contains(&User) {
        results.extend(search_users(query, users, &weights.users, excluded_ids, confusables, limit));
    }
    if kinds.contains(&GroupDm) {
        results.extend(search_group_dms(query, group_dms, &weights.group_dms, confusables, limit));
    }
    if kinds.contains(&TextChannel) {
        results.extend(search_channels(query, channels, ForwardChannelKind::Text, &weights.text_channel, limit, false));
    }
    if kinds.contains(&VoiceChannel) {
        results.extend(search_channels(query, channels, ForwardChannelKind::Voice, &weights.voice_channel, limit, false));
    }
    let mut seen = FxHashSet::default();
    results.retain(|result| seen.insert((result.kind, result.id)));
    results.sort_by(compare_search_results);
    results
}

/// The best first; people who fit equally well by name.
pub fn compare_search_results(left: &ForwardSearchResult, right: &ForwardSearchResult) -> Ordering {
    let by_score = right.score.total_cmp(&left.score);
    if by_score.is_eq() && left.kind == ForwardResultType::User {
        return left.matched_text.to_lowercase().cmp(&right.matched_text.to_lowercase());
    }
    by_score
}

fn sort_and_limit(mut results: Vec<ForwardSearchResult>, limit: usize) -> Vec<ForwardSearchResult> {
    results.sort_by(compare_search_results);
    results.truncate(limit);
    results
}

pub fn search_users(
    query: &str,
    users: &[ForwardUserCandidate],
    weights: &Weights,
    excluded_ids: &FxHashSet<Id>,
    confusables: &Confusables,
    limit: usize,
) -> Vec<ForwardSearchResult> {
    let lowered = query.to_lowercase();
    let skeleton = to_confusable_skeleton(&lowered, confusables);
    let score_field = |field: &str| {
        let field = field.to_lowercase();
        if field.starts_with(&lowered) {
            return 10.0;
        }
        if field.contains(&lowered) {
            return 5.0;
        }
        let stripped = strip_combining_marks(&field);
        let alike = fuzzy_search(&lowered, &stripped) || fuzzy_search(&skeleton, &to_confusable_skeleton(&stripped, confusables));
        if alike { 1.0 } else { 0.0 }
    };
    let mut matches = Vec::new();
    for user in users.iter().filter(|user| !excluded_ids.contains(&user.id)) {
        let boost = weight(weights, user.id) * SCORE_SCALE;
        let found = |matched_text, score| ForwardSearchResult { matched_text, id: user.id, score, kind: ForwardResultType::User };
        if user.id.to_string() == query {
            matches.push(found(query.to_string().into(), 10.0 * boost));
            continue;
        }
        let mut best: Option<ForwardSearchResult> = None;
        for field in [Some(&user.username), user.friend_alias.as_ref(), user.global_name.as_ref()].into_iter().flatten().chain(&user.nicknames) {
            let score = score_field(field) * boost;
            if score > best.as_ref().map_or(0.0, |best| best.score) {
                best = Some(found(field.clone(), score));
            }
        }
        matches.extend(best);
    }
    sort_and_limit(matches, limit)
}

pub fn search_group_dms(
    query: &str,
    group_dms: &[ForwardGroupDmCandidate],
    weights: &Weights,
    confusables: &Confusables,
    limit: usize,
) -> Vec<ForwardSearchResult> {
    let fold = |text: &str| strip_combining_marks(&to_confusable_skeleton(&text.to_lowercase(), confusables));
    let term = SearchTerm::new(fold(query));
    let results = group_dms.iter().filter_map(|group| {
        let by_member = |field: &Str| score_search_term(&fold(field), &term, true).min(GROUP_DM_MEMBER_SCORE_CAP);
        let score = group.member_fields.iter().map(by_member).fold(score_search_term(&fold(&group.name), &term, true), f64::max);
        (score > 0.0).then(|| ForwardSearchResult {
            matched_text: group.name.clone(),
            id: group.id,
            score: SCORE_SCALE * score * weight(weights, group.id),
            kind: ForwardResultType::GroupDm,
        })
    });
    sort_and_limit(results.collect(), limit)
}

/// `match_exact_ids`: the number of a channel finds it.
pub fn search_channels(
    query: &str,
    channels: &[ForwardChannelCandidate],
    search_kind: ForwardChannelKind,
    weights: &Weights,
    limit: usize,
    match_exact_ids: bool,
) -> Vec<ForwardSearchResult> {
    use ForwardChannelKind::*;
    let terms = build_channel_search_terms(query);
    let score_channel = |channel: &ForwardChannelCandidate| {
        if !channel.can_access || (search_kind == Voice && channel.kind != Voice) {
            return None;
        }
        let mut score;
        if match_exact_ids && channel.id.to_string() == query {
            score = SNOWFLAKE_SCORE;
        } else {
            let mut remaining = terms.clone();
            score = consume_best_search_term(&channel.name.to_lowercase(), &mut remaining, true);
            if score == 0.0 {
                return None;
            }
            if !remaining.is_empty() {
                for context in [&channel.guild_name, &channel.parent_name].into_iter().flatten().filter(|name| !name.is_empty()) {
                    score += CHANNEL_CONTEXT_WEIGHT * consume_best_search_term(&context.to_lowercase(), &mut remaining, false);
                }
                score = score.min(CHANNEL_CONTEXT_SCORE_CAP);
            }
            if remaining.len() > 1 || remaining.first().is_some_and(|term| !term.spans_whole_query) {
                return None;
            }
        }
        if search_kind == Text && channel.kind == Voice {
            score = (score - VOICE_IN_TEXT_SEARCH_PENALTY).max(VOICE_IN_TEXT_SEARCH_FLOOR);
        }
        let most = if score >= 7.0 { 10.0 } else { 7.0 };
        Some((score + if channel.has_frecency { CHANNEL_FRECENCY_BONUS } else { 0.0 }).min(most))
    };
    let results = channels.iter().filter_map(|channel| {
        let score = score_channel(channel)?;
        Some(ForwardSearchResult {
            matched_text: channel.name.clone(),
            id: channel.id,
            score: SCORE_SCALE * score * weight(weights, channel.id),
            kind: if channel.kind == Voice { ForwardResultType::VoiceChannel } else { ForwardResultType::TextChannel },
        })
    });
    sort_and_limit(results.collect(), limit)
}

pub fn search_guilds(
    query: &str,
    guilds: &[ForwardGuildCandidate],
    weights: &Weights,
    excluded_ids: &FxHashSet<Id>,
    limit: usize,
    match_exact_ids: bool,
) -> Vec<GuildSearchResult> {
    let term = SearchTerm::new(query.to_lowercase());
    let results = guilds.iter().filter(|guild| !excluded_ids.contains(&guild.id)).filter_map(|guild| {
        let is_exact = match_exact_ids && guild.id.to_string() == query;
        let score = if is_exact { SNOWFLAKE_SCORE } else { score_search_term(&guild.name.to_lowercase(), &term, true) };
        let score = SCORE_SCALE * score * weight(weights, guild.id);
        (score > 0.0).then(|| GuildSearchResult { matched_text: guild.name.clone(), id: guild.id, score })
    });
    let mut results: Vec<_> = results.collect();
    results.sort_by(|left, right| right.score.total_cmp(&left.score));
    results.truncate(limit);
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: u64, username: &'static str) -> ForwardUserCandidate {
        ForwardUserCandidate { id: Id(id), username: username.into(), ..Default::default() }
    }
    fn channel(id: u64, name: &'static str, kind: ForwardChannelKind, guild: &'static str) -> ForwardChannelCandidate {
        ForwardChannelCandidate {
            id: Id(id),
            kind,
            name: name.into(),
            guild_name: Some(guild.into()),
            parent_name: None,
            can_access: true,
            has_frecency: false,
        }
    }

    #[test]
    fn friends_and_open_conversations_come_first() {
        let weights = build_forward_search_weights([Id(2)], &[], [Id(2), Id(3)]);
        let users = [user(1, "sam"), user(2, "samuel"), user(3, "samira"), user(4, "alex")];
        let found = search_users("sam", &users, &weights.users, &FxHashSet::default(), &Confusables::default(), 10);
        assert_eq!(found.iter().map(|one| one.id.0).collect::<Vec<_>>(), [2, 3, 1]);
        assert!((found[0].score - 13_000.0).abs() < 1e-6);
    }

    #[test]
    fn a_channel_is_found_with_its_community() {
        let channels = [
            channel(1, "general", ForwardChannelKind::Text, "Commons"),
            channel(2, "general", ForwardChannelKind::Text, "Diner"),
            channel(3, "General", ForwardChannelKind::Voice, "Diner"),
        ];
        let find = |query, kind| {
            let found = search_channels(query, &channels, kind, &Weights::default(), 10, false);
            found.iter().map(|one| (one.id.0, one.score)).collect::<Vec<_>>()
        };
        assert_eq!(find("general din", ForwardChannelKind::Text), [(2, 6_000.0), (3, 5_000.0)]);
        assert_eq!(find("general nowhere", ForwardChannelKind::Text), []);
        assert_eq!(find("general", ForwardChannelKind::Text), [(1, 10_000.0), (2, 10_000.0), (3, 9_000.0)]);
        assert_eq!(find("general", ForwardChannelKind::Voice), [(3, 10_000.0)]);
    }
}
