//! Gateway events for messaging, from differences between what the bridge
//! last told the client and what Relay's core reports now.
use super::polls::{is_vote, vote_index};
use crate::Dispatch;
use relay_protocol::Reaction;
use serde_json::{json, Value};

/// Where a message lives, as Fluxer ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub channel_id: String,
    pub guild_id: Option<String>,
    pub message_id: String,
}

impl Place {
    fn json(&self) -> serde_json::Map<String, Value> {
        let mut map = serde_json::Map::new();
        map.insert("channel_id".into(), json!(self.channel_id));
        map.insert("message_id".into(), json!(self.message_id));
        if let Some(guild) = &self.guild_id {
            map.insert("guild_id".into(), json!(guild));
        }
        map
    }
}

/// `MESSAGE_REACTION_ADD/REMOVE` and `MESSAGE_POLL_VOTE_ADD/REMOVE` for the
/// change from `before` to `after` (two `ReactionSnapshot`s of one message).
/// `user` maps a Relay user id to its Fluxer user id, `emoji` a stored
/// reaction to Fluxer's emoji object (`message::emoji_json`).
pub fn reaction_changes(
    place: &Place,
    before: &[Reaction],
    after: &[Reaction],
    mut user: impl FnMut(&str) -> String,
    mut emoji_json: impl FnMut(&str) -> Value,
) -> Vec<Dispatch> {
    let pairs = |rows: &[Reaction]| -> Vec<(String, String)> {
        let mut out = Vec::new();
        for row in rows {
            for id in &row.user_ids {
                let pair = (row.emoji.clone(), id.clone());
                if !id.is_empty() && !out.contains(&pair) {
                    out.push(pair);
                }
            }
        }
        out
    };
    let (old, new) = (pairs(before), pairs(after));
    let mut events = Vec::new();
    for (pairs, other, added) in [(&old, &new, false), (&new, &old, true)] {
        for (emoji, id) in pairs.iter() {
            if other.contains(&(emoji.clone(), id.clone())) {
                continue;
            }
            let mut data = place.json();
            data.insert("user_id".into(), json!(user(id)));
            let event = if let Some(index) = vote_index(emoji) {
                data.insert("answer_id".into(), json!(index + 1));
                if added {
                    "MESSAGE_POLL_VOTE_ADD"
                } else {
                    "MESSAGE_POLL_VOTE_REMOVE"
                }
            } else if is_vote(emoji) {
                continue;
            } else {
                data.insert("emoji".into(), emoji_json(emoji));
                if added {
                    "MESSAGE_REACTION_ADD"
                } else {
                    "MESSAGE_REACTION_REMOVE"
                }
            };
            events.push(Dispatch {
                event,
                data: Value::Object(data),
            });
        }
    }
    events
}

/// `TYPING_START` for each person who started typing since `before`.
/// `users` are `(Fluxer user id, member JSON or null)`.
pub fn typing_started(
    channel_id: &str,
    guild_id: Option<&str>,
    before: &[String],
    now: &[(String, Value)],
    timestamp_s: u64,
) -> Vec<Dispatch> {
    now.iter()
        .filter(|(id, _)| !before.contains(id))
        .map(|(id, member)| {
            let mut data =
                json!({"channel_id": channel_id, "user_id": id, "timestamp": timestamp_s});
            if let Some(guild) = guild_id {
                data["guild_id"] = json!(guild);
                if !member.is_null() {
                    data["member"] = member.clone();
                }
            }
            Dispatch {
                event: "TYPING_START",
                data,
            }
        })
        .collect()
}

/// `MESSAGE_DELETE`.
pub fn deleted(channel_id: &str, guild_id: Option<&str>, message_id: &str) -> Dispatch {
    let mut data = json!({"id": message_id, "channel_id": channel_id});
    if let Some(guild) = guild_id {
        data["guild_id"] = json!(guild);
    }
    Dispatch {
        event: "MESSAGE_DELETE",
        data,
    }
}

/// `MESSAGE_CREATE` / `MESSAGE_UPDATE` carry the whole message object, plus
/// `guild_id` in a community.
pub fn message_event(event: &'static str, mut message: Value, guild_id: Option<&str>) -> Dispatch {
    if let (Some(guild), Some(object)) = (guild_id, message.as_object_mut()) {
        object.insert("guild_id".into(), json!(guild));
    }
    Dispatch {
        event,
        data: message,
    }
}

/// `CHANNEL_PINS_UPDATE`.
pub fn pins_changed(
    channel_id: &str,
    guild_id: Option<&str>,
    last_pin_timestamp: Option<&str>,
) -> Dispatch {
    let mut data = json!({"channel_id": channel_id, "last_pin_timestamp": last_pin_timestamp});
    if let Some(guild) = guild_id {
        data["guild_id"] = json!(guild);
    }
    Dispatch {
        event: "CHANNEL_PINS_UPDATE",
        data,
    }
}

/// `MESSAGE_ACK` after a read mark was stored.
pub fn acked(channel_id: &str, message_id: &str, mention_count: u64) -> Dispatch {
    Dispatch {
        event: "MESSAGE_ACK",
        data: json!({"channel_id": channel_id, "message_id": message_id, "mention_count": mention_count, "manual": false}),
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
