// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchQueryParser.ts: what a query asks

use super::search_dates::*;
use super::search_query_tokens::*;
use super::search_utils::{add_unique, MessageSearchParams, Scope};
use base::constants::channel_constants::GUILD_TEXT_BASED_CHANNEL_TYPES;
use base::{Id, Str};
use editor::core::wide::Wide;
use serde::{Deserialize, Serialize};
use state::{channel_threads, channels, runtime_config, users, Channel};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The people and channels that were meant by names in a query.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchHints {
    pub users_by_tag: BTreeMap<String, Id>,
    pub channels_by_name: BTreeMap<String, Id>,
}

/// The number of a person that stands in the query itself.
pub fn as_snowflake(text: &str) -> Option<Id> {
    Id::parse(text).filter(|id| id.is_snowflake() && id.0 > 0)
}

fn is_tag(text: &str) -> bool {
    let is_name = |name: &str| !name.is_empty() && name.bytes().all(|one| one.is_ascii_alphanumeric() || one == b'_');
    match text.split_once('#') {
        Some((name, number)) => is_name(name) && number.len() == 4 && number.bytes().all(|one| one.is_ascii_digit()),
        None => runtime_config().uses_unique_usernames() && is_name(text),
    }
}

pub fn try_resolve_user(tag: &str, hints: &SearchHints) -> Option<Id> {
    let tag = tag.trim();
    if let Some(id) = as_snowflake(tag) {
        return Some(id);
    }
    if tag.eq_ignore_ascii_case("@me") {
        return users().get_current_user().map(|user| user.id);
    }
    if let Some(id) = hints.users_by_tag.get(tag) {
        return Some(*id);
    }
    if !is_tag(tag) {
        return None;
    }
    users().get_user_by_tag(tag).map(|user| user.id)
}

pub fn resolve_search_channel_display_name(channel: &Channel) -> Str {
    if channel.is_dm() {
        return channel.recipient_id().and_then(|id| users().get_user(id)).map(|user| user.tag()).unwrap_or_default();
    }
    channel.name.as_deref().map(|name| Str::from(name.trim().to_owned())).unwrap_or_default()
}

pub fn get_searchable_guild_channels(guild_id: Id) -> Vec<Rc<Channel>> {
    let listed = channels().get_guild_channels(guild_id);
    let readable = |channel: &&Rc<Channel>| GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) || channel.is_thread_only();
    listed.iter().filter(readable).cloned().chain(channel_threads().get_guild_threads(guild_id)).collect()
}

fn try_resolve_channel(name: &str, guild_id: Option<Id>, hints: &SearchHints) -> Option<Id> {
    if let Some(id) = hints.channels_by_name.get(name) {
        return Some(*id);
    }
    let wanted = name.to_lowercase();
    let named: Vec<(String, Id)> = match guild_id {
        Some(guild_id) => get_searchable_guild_channels(guild_id)
            .iter()
            .map(|channel| (channel.name.as_deref().unwrap_or_default().to_lowercase(), channel.id))
            .collect(),
        None => channels()
            .get_private_channels()
            .iter()
            .map(|channel| (resolve_search_channel_display_name(channel).to_lowercase(), channel.id))
            .collect(),
    };
    let exact = named.iter().find(|(name, _)| *name == wanted);
    exact.or_else(|| named.iter().find(|(name, _)| name.contains(&wanted))).map(|(_, id)| *id)
}

pub fn parse_query(query: &Wide, hints: &SearchHints, guild_id: Option<Id>) -> MessageSearchParams {
    let Tokenized { tokens, content, exact_phrases, .. } = tokenize(query);
    let mut params = MessageSearchParams {
        content: Some(content).filter(|content| !content.is_empty()),
        exact_phrases: Some(exact_phrases).filter(|phrases| !phrases.is_empty()),
        ..Default::default()
    };
    for token in &tokens {
        apply_token(&mut params, token, hints, guild_id);
    }
    params
}

fn plain_items(value: &str) -> impl Iterator<Item = String> + '_ {
    value.split(',').map(normalize_token).filter(|item| !item.is_empty())
}

fn apply_token(params: &mut MessageSearchParams, token: &ParsedToken, hints: &SearchHints, guild_id: Option<Id>) {
    let key = normalize_search_filter_key(&token.key);
    let exclude = token.exclude || token.key.starts_with('-');
    let value = token.value.as_str();
    /// Where the values go: beside the others, or among what is left out.
    macro_rules! into {
        ($include:ident, $exclude:ident, $values:expr) => {{
            let into = if exclude { &mut params.$exclude } else { &mut params.$include };
            for value in $values {
                add_unique(into, value);
            }
        }};
    }
    match key {
        "from" => into!(author_id, exclude_author_id, split_csv(value).iter().filter_map(|tag| try_resolve_user(tag, hints))),
        "mentions" => {
            let (all, named): (Vec<_>, Vec<_>) =
                split_csv(value).into_iter().partition(|one| matches!(one.to_lowercase().as_str(), "everyone" | "here"));
            if !all.is_empty() {
                params.mention_everyone = Some(true);
            }
            into!(mentions, exclude_mentions, named.iter().filter_map(|tag| try_resolve_user(tag, hints)));
        }
        "in" => into!(
            channel_id,
            exclude_channel_id,
            split_csv(value).iter().filter_map(|name| try_resolve_channel(name, guild_id, hints))
        ),
        "has" => into!(has, exclude_has, plain_items(value).filter_map(|item| normalize_has_value(&item))),
        "pinned" => params.pinned = boolean_value(value).or(params.pinned),
        "author-type" => {
            plain_items(value)
                .filter_map(|item| one_of(&AUTHOR_FILTERS, &item))
                .for_each(|item| add_unique(&mut params.author_type, item));
        }
        "sort" => params.sort_by = one_of(&SORT_FIELDS, &normalize_token(value)).or(params.sort_by),
        "order" => params.sort_order = one_of(&SORT_ORDERS, &normalize_token(value)).or(params.sort_order),
        "mature" => match normalize_token(value).as_str() {
            "true" => params.include_nsfw = Some(true),
            "false" => params.include_nsfw = Some(false),
            _ => {}
        },
        "embed-type" => into!(
            embed_type,
            exclude_embed_type,
            split_csv(value).iter().filter_map(|item| one_of(&EMBED_TYPE_FILTERS, &item.to_lowercase()))
        ),
        "embed-provider" => into!(embed_provider, exclude_embed_provider, split_csv(value)),
        "link" => into!(link_hostname, exclude_link_hostname, split_csv(value)),
        "filename" => into!(attachment_filename, exclude_attachment_filename, split_csv(value)),
        "ext" => into!(
            attachment_extension,
            exclude_attachment_extension,
            split_csv(value).iter().map(|item| item.strip_prefix('.').unwrap_or(item).to_owned())
        ),
        "scope" => {
            let found = split_csv(value).iter().find_map(|item| Scope::parse(&normalize_token(item)));
            params.scope = found.or(params.scope);
        }
        "last" => {
            if let Some(duration) = parse_duration(value) {
                params.min_id = id_at(base::time::now() - duration);
            }
        }
        "beforeid" | "afterid" => {
            let id = value.trim();
            let into = if key == "beforeid" { &mut params.max_id } else { &mut params.min_id };
            if !id.is_empty() {
                *into = Some(id.to_owned());
            }
        }
        "any" => split_csv(value).into_iter().for_each(|item| add_unique(&mut params.contents, item)),
        "before" | "after" | "during" => apply_dates(params, key, value),
        _ => {}
    }
}

fn id_at(at: f64) -> Option<String> {
    Some(Id::at(at).to_string())
}

fn apply_dates(params: &mut MessageSearchParams, key: &str, value: &str) {
    let now = base::time::now();
    if let Some((lower, upper)) = split_range(value) {
        if let (Some(lower), Some(upper)) = (resolve_search_date_period(lower, now), resolve_search_date_period(upper, now)) {
            params.min_id = id_at(lower.start);
            params.max_id = id_at(upper.end);
        }
        return;
    }
    let Some(period) = resolve_search_date_period(value, now) else { return };
    match key {
        "before" => params.max_id = id_at(period.start),
        "after" => params.min_id = id_at(period.end),
        _ => {
            params.min_id = id_at(period.start);
            params.max_id = id_at(during_upper_bound(period));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(query: &str) -> MessageSearchParams {
        let hints = SearchHints {
            users_by_tag: [("ada".to_owned(), Id(7))].into(),
            channels_by_name: [("the room".to_owned(), Id(9))].into(),
        };
        parse_query(&query.into(), &hints, None)
    }

    #[test]
    fn asks_what_was_written() {
        let params = parse("hi from:ada,12 -from:12 in:\"the room\" has:forward,image,x ext:.png sort:relevance pinned:no");
        assert_eq!(params.content.as_deref(), Some("hi"));
        assert_eq!((params.author_id, params.exclude_author_id), (Some(vec![Id(7), Id(12)]), Some(vec![Id(12)])));
        assert_eq!((params.channel_id, params.has), (Some(vec![Id(9)]), Some(vec!["snapshot", "image"])));
        assert_eq!((params.attachment_extension, params.sort_by), (Some(vec!["png".to_owned()]), Some("relevance")));
        assert_eq!(params.pinned, Some(false));
        assert_eq!(parse("has:x"), MessageSearchParams::default());
    }

    #[test]
    fn asks_for_a_day() {
        let params = parse("on:2026-01-02");
        assert_eq!(params.min_id, id_at(1_767_312_000_000.0));
        assert_eq!(params.max_id, id_at(1_767_398_400_000.0));
        assert_eq!(parse("mentions:everyone").mention_everyone, Some(true));
    }
}
