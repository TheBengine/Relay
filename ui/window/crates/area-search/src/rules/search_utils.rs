// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchUtils.ts, with SearchSegmentManager.ts

use super::search_history::search_history;
use super::search_query_parser::{parse_query, SearchHints};
use base::{tr, wire, Id, Str};
use editor::core::wide::Wide;
use host::http::{self, Error};
use serde::{Deserialize, Serialize};
use state::messaging::messaging_message::Message;
use state::threads::thread_commands::ingest_search_threads;
use state::{message_references, Channel};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Current,
    AllDms,
    OpenDms,
    AllGuilds,
    All,
    OpenDmsAndAllGuilds,
}
impl Scope {
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "current" => Self::Current,
            "open_dms" => Self::OpenDms,
            "all_dms" => Self::AllDms,
            "all_guilds" => Self::AllGuilds,
            "all" => Self::All,
            "open_dms_and_all_guilds" => Self::OpenDmsAndAllGuilds,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SegmentKind {
    User,
    Channel,
}

/// A piece of the query that was picked from the suggestions. Offsets count UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchSegment {
    pub kind: SegmentKind,
    pub filter_key: Str,
    pub id: Id,
    pub display_text: Wide,
    pub start: i32,
    pub end: i32,
}

/// What the server is asked. A field that is `None` is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MessageSearchParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hits_per_page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contents: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact_phrases: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_channel_id: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_type: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_id: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_author_id: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_mentions: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention_everyone: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_has: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embed_type: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_embed_type: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embed_provider: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_embed_provider: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_hostname: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_link_hostname: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_filename: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_attachment_filename: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment_extension: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_attachment_extension: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_by: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_order: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_nsfw: Option<bool>,
}

/// Adds what is not there yet.
pub fn add_unique<T: PartialEq>(values: &mut Option<Vec<T>>, value: T) {
    let values = values.get_or_insert_default();
    if !values.contains(&value) {
        values.push(value);
    }
}

#[derive(Serialize)]
struct Asked<'a> {
    #[serde(flatten)]
    params: &'a MessageSearchParams,
    context_channel_id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    context_guild_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    channel_ids: Option<&'a Vec<Id>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    indexing: bool,
    messages: Option<Vec<wire::Message>>,
    channels: Option<Vec<wire::Channel>>,
    threads: Option<Vec<wire::Channel>>,
    members: Option<Vec<wire::ThreadMember>>,
    total: Option<u32>,
    hits_per_page: Option<u32>,
    page: Option<u32>,
}

#[derive(Clone, Default)]
pub struct FoundMessages {
    pub messages: Rc<Vec<Rc<Message>>>,
    pub channels: Rc<Vec<Rc<Channel>>>,
    pub total: u32,
    pub hits_per_page: u32,
    pub page: u32,
}

/// `Ok(None)`: the server still reads the channel for the first time.
pub async fn search_messages(
    channel_id: Id,
    guild_id: Option<Id>,
    mut params: MessageSearchParams,
) -> Result<Option<FoundMessages>, Error> {
    params.hits_per_page.get_or_insert(25);
    params.page.get_or_insert(1);
    let channel_ids = params.channel_id.as_ref().filter(|ids| !ids.is_empty());
    let asked = Asked { params: &params, context_channel_id: channel_id, context_guild_id: guild_id, channel_ids };
    let answer: Answer = http::post("/search/messages").json(&asked).send().await?;
    if answer.indexing {
        return Ok(None);
    }
    if let Some(threads) = &answer.threads {
        ingest_search_threads(threads, answer.members.as_deref().unwrap_or_default());
    }
    let messages = answer.messages.unwrap_or_default();
    message_references().handle_messages_fetch_success(&messages);
    Ok(Some(FoundMessages {
        messages: Rc::new(messages.iter().map(|message| Rc::new(Message::new(message))).collect()),
        channels: Rc::new(answer.channels.unwrap_or_default().iter().map(|channel| Rc::new(Channel::new(channel))).collect()),
        total: answer.total.unwrap_or(0),
        hits_per_page: answer.hits_per_page.unwrap_or(25),
        page: answer.page.unwrap_or(1),
    }))
}

pub fn still_indexing() -> Str {
    tr!("Still indexing. Check back in a moment")
}

fn segment_value(segment: &SearchSegment) -> Option<String> {
    let text = segment.display_text.text();
    let (_, value) = text.split_once(':')?;
    let value = value.trim();
    let bare = value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(value);
    (!value.is_empty()).then(|| bare.to_owned())
}

fn segment_matches_query(query: &Wide, segment: &SearchSegment) -> bool {
    segment.start >= 0 && segment.end <= query.len() && query.slice(segment.start, segment.end) == segment.display_text
}

fn apply_segments(params: &mut MessageSearchParams, query: &Wide, segments: &[SearchSegment]) {
    for segment in segments.iter().filter(|segment| segment_matches_query(query, segment)) {
        let into = match (segment.kind, segment.filter_key.as_str()) {
            (SegmentKind::User, "from") => &mut params.author_id,
            (SegmentKind::User, "-from") => &mut params.exclude_author_id,
            (SegmentKind::User, "mentions") => &mut params.mentions,
            (SegmentKind::User, "-mentions") => &mut params.exclude_mentions,
            (SegmentKind::Channel, "in") => &mut params.channel_id,
            (SegmentKind::Channel, "-in") => &mut params.exclude_channel_id,
            _ => continue,
        };
        add_unique(into, segment.id);
    }
}

/// `context`: where the history of this search is kept.
pub fn parse_with_segments(
    query: &Wide,
    segments: &[SearchSegment],
    context: Option<Id>,
    guild_id: Option<Id>,
) -> MessageSearchParams {
    let text = query.text();
    let entry = search_history().recent(context).into_iter().find(|entry| entry.query == text);
    let mut hints: SearchHints = entry.and_then(|entry| entry.hints).unwrap_or_default();
    for segment in segments {
        let Some(value) = segment_value(segment).filter(|value| !value.is_empty()) else { continue };
        if segment.kind == SegmentKind::Channel {
            hints.channels_by_name.insert(value, segment.id);
        } else if segment_matches_query(query, segment) {
            hints.users_by_tag.remove(&value);
        }
    }
    let mut params = parse_query(query, &hints, guild_id);
    apply_segments(&mut params, query, segments);
    params
}
