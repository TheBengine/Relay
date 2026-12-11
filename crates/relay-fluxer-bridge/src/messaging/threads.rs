//! Relay threads and forum posts as Fluxer thread channels.
//!
//! In Relay a thread is an ordinary text channel (`Bootstrap.channels`) plus
//! a conversation record (`Bootstrap.conversations`, `kind = "thread"`,
//! `parent_id`). A forum is a text channel whose conversation kind is
//! `"forum"`; its posts are threads whose parent is the forum. Threads are
//! created with `POST /api/conversations` and renamed or archived with
//! `PATCH /api/conversations/{id}`.
use crate::world::{self, Scope};
use crate::{Dispatch, Ids};
use relay_protocol::{Bootstrap, Channel, ConversationInfo};
use serde_json::{json, Value};

/// Fluxer's `ChannelTypes`.
pub const GUILD_ANNOUNCEMENT: u8 = 5;
pub const PUBLIC_THREAD: u8 = 11;
pub const GUILD_FORUM: u8 = 15;
/// Relay threads do not archive by themselves; Fluxer wants a duration.
/// One week, the longest Fluxer offers.
pub const AUTO_ARCHIVE_MINUTES: u32 = 10_080;

pub fn conversation<'a>(
    bootstrap: &'a Bootstrap,
    channel_id: &str,
) -> Option<&'a ConversationInfo> {
    bootstrap
        .conversations
        .iter()
        .find(|c| c.channel_id == channel_id)
}

/// The Fluxer type for a channel that is a Relay conversation of a kind
/// Fluxer shows differently: threads (not listed among the guild's channels,
/// sent as `threads`), forums and announcement channels. `None` for
/// everything else, which keeps the foundation's mapping.
pub fn channel_type(bootstrap: &Bootstrap, channel_id: &str) -> Option<u8> {
    match conversation(bootstrap, channel_id)?.kind.as_str() {
        "thread" => Some(PUBLIC_THREAD),
        "forum" => Some(GUILD_FORUM),
        "announcement" => Some(GUILD_ANNOUNCEMENT),
        _ => None,
    }
}

pub fn is_thread(bootstrap: &Bootstrap, channel_id: &str) -> bool {
    conversation(bootstrap, channel_id).is_some_and(|c| c.kind == "thread")
}

/// Fluxer's `ThreadChannelResponse` for a Relay thread.
pub fn thread_json(
    scope: &Scope,
    ids: &mut dyn Ids,
    bootstrap: &Bootstrap,
    info: &ConversationInfo,
) -> Option<Value> {
    if info.kind != "thread" {
        return None;
    }
    let parent = info.parent_id.as_deref()?;
    let channel: &Channel = bootstrap
        .channels
        .iter()
        .find(|c| c.id == info.channel_id)?;
    let id = scope.channel_id(ids, &channel.id);
    let created = world::iso_from_ms(snowflake_ms(&id));
    Some(json!({
        "id": id,
        "type": PUBLIC_THREAD,
        "guild_id": scope.guild_id(ids),
        "parent_id": scope.channel_id(ids, parent),
        "owner_id": scope.user_id(ids, &info.owner_id),
        "name": channel.name,
        "topic": null,
        "position": channel.position,
        "last_message_id": null,
        "permission_overwrites": [],
        "nsfw": false,
        "rate_limit_per_user": channel.slowmode_seconds,
        "thread_metadata": {
            "archived": info.archived,
            "auto_archive_duration": AUTO_ARCHIVE_MINUTES,
            "archive_timestamp": created,
            "locked": false,
            "create_timestamp": created,
        },
        "applied_tags": [],
        "flags": 0,
    }))
}

/// Every open (not archived) thread of a community, for the guild's
/// `threads` in READY.
pub fn active_threads(scope: &Scope, ids: &mut dyn Ids, bootstrap: &Bootstrap) -> Vec<Value> {
    bootstrap
        .conversations
        .iter()
        .filter(|c| c.kind == "thread" && !c.archived)
        .filter_map(|c| thread_json(scope, ids, bootstrap, c))
        .collect()
}

/// The messaging part of building a guild (READY, `GUILD_CREATE`,
/// `GUILD_SYNC`): thread channels move from `channels` to `threads`, and
/// forum and announcement channels get their Fluxer types.
pub fn adjust_guild(scope: &Scope, ids: &mut dyn Ids, bootstrap: &Bootstrap, guild: &mut Value) {
    let mut retype = Vec::new();
    let mut threads = Vec::new();
    for info in &bootstrap.conversations {
        let id = scope.channel_id(ids, &info.channel_id);
        match info.kind.as_str() {
            "thread" => threads.push(id),
            "forum" => retype.push((id, GUILD_FORUM)),
            "announcement" => retype.push((id, GUILD_ANNOUNCEMENT)),
            _ => {}
        }
    }
    if let Some(channels) = guild.get_mut("channels").and_then(Value::as_array_mut) {
        channels.retain(|c| !threads.iter().any(|t| c["id"] == json!(t)));
        for channel in channels.iter_mut() {
            if let Some((_, kind)) = retype.iter().find(|(id, _)| channel["id"] == json!(id)) {
                channel["type"] = json!(kind);
            }
        }
    }
    guild["threads"] = json!(active_threads(scope, ids, bootstrap));
}

/// Which threads a list shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub name: Option<String>,
    pub archived: Option<bool>,
    pub offset: usize,
    pub limit: usize,
}

/// Threads under one parent for Fluxer's archive lists and thread search:
/// `archived` filters when given; `name` matches without case. Newest first
/// (by when the bridge first saw them), then `offset` and `limit`.
pub fn list(
    scope: &Scope,
    ids: &mut dyn Ids,
    bootstrap: &Bootstrap,
    parent_id: &str,
    filter: &Filter,
) -> Value {
    let Filter {
        name,
        archived,
        offset,
        limit,
    } = filter;
    let (archived, offset, limit) = (*archived, *offset, *limit);
    let needle = name
        .as_deref()
        .map(str::to_lowercase)
        .filter(|n| !n.trim().is_empty());
    let mut threads: Vec<Value> = bootstrap
        .conversations
        .iter()
        .filter(|c| c.kind == "thread" && c.parent_id.as_deref() == Some(parent_id))
        .filter(|c| archived.is_none_or(|a| c.archived == a))
        .filter(|c| {
            needle.as_ref().is_none_or(|needle| {
                bootstrap.channels.iter().any(|ch| {
                    ch.id == c.channel_id && ch.name.to_lowercase().contains(needle.as_str())
                })
            })
        })
        .filter_map(|c| thread_json(scope, ids, bootstrap, c))
        .collect();
    threads.sort_by_key(|t| {
        std::cmp::Reverse(
            t["id"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0),
        )
    });
    let total = threads.len();
    let page: Vec<Value> = threads
        .into_iter()
        .skip(offset)
        .take(limit.max(1))
        .collect();
    let has_more = offset + page.len() < total;
    json!({"threads": page, "members": [], "has_more": has_more, "total_results": total})
}

/// `THREAD_CREATE`, `THREAD_UPDATE` and `THREAD_DELETE` for the change
/// between two bootstraps of one community.
pub fn changes(
    scope: &Scope,
    ids: &mut dyn Ids,
    before: &Bootstrap,
    after: &Bootstrap,
) -> Vec<Dispatch> {
    let mut events = Vec::new();
    for info in after.conversations.iter().filter(|c| c.kind == "thread") {
        let Some(now) = thread_json(scope, ids, after, info) else {
            continue;
        };
        match before
            .conversations
            .iter()
            .find(|c| c.channel_id == info.channel_id)
        {
            None => events.push(Dispatch {
                event: "THREAD_CREATE",
                data: with_new(now),
            }),
            Some(old) => {
                let then = thread_json(scope, ids, before, old);
                if then.as_ref() != Some(&now) {
                    events.push(Dispatch {
                        event: "THREAD_UPDATE",
                        data: now,
                    });
                }
            }
        }
    }
    for info in before.conversations.iter().filter(|c| c.kind == "thread") {
        let gone = !after
            .conversations
            .iter()
            .any(|c| c.channel_id == info.channel_id);
        if gone {
            let id = scope.channel_id(ids, &info.channel_id);
            let parent = info.parent_id.as_deref().map(|p| scope.channel_id(ids, p));
            events.push(Dispatch {
                event: "THREAD_DELETE",
                data: json!({"id": id, "guild_id": scope.guild_id(ids), "parent_id": parent, "type": PUBLIC_THREAD}),
            });
        }
    }
    events
}

fn with_new(mut thread: Value) -> Value {
    thread["newly_created"] = json!(true);
    thread
}

fn snowflake_ms(snowflake: &str) -> u64 {
    snowflake
        .parse::<u64>()
        .map(|value| (value >> crate::ids::TIMESTAMP_SHIFT) + crate::ids::EPOCH_MS)
        .unwrap_or(crate::ids::EPOCH_MS)
}

#[cfg(test)]
#[path = "threads_tests.rs"]
mod tests;
