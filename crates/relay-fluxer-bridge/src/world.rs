//! Relay's objects as the Fluxer client expects them.
//!
//! One Relay server is one community, shown as one guild. Every id goes
//! through `Ids` with the key `<server id>/<relay id>`, so ids from two
//! servers never collide. The signed-in user is the exception: all of their
//! per-server ids map to one snowflake (`own_user_key`).
//!
//! Shapes: `docs/fluxer-bridge/gateway-protocol.md` sections 3, 5 and 6.

use crate::ids::Kind;
use crate::Ids;
use relay_protocol::{Bootstrap, Channel, Message, User};
use serde_json::{json, Value};

/// Fluxer permission bits used in stage 1 (`ChannelConstants.ts`).
pub const VIEW_CHANNEL: u64 = 1 << 10;
pub const SEND_MESSAGES: u64 = 1 << 11;
pub const READ_MESSAGE_HISTORY: u64 = 1 << 16;
/// Without it the client hides the member sidebar.
pub const VIEW_CHANNEL_MEMBERS: u64 = 1 << 54;

/// Fluxer channel types (`ChannelConstants.ts`).
pub const CHANNEL_TEXT: u8 = 0;
pub const CHANNEL_VOICE: u8 = 2;

/// The key under which the signed-in user is stored, whatever server the id
/// came from.
pub const OWN_USER_KEY: &str = "self";

/// Who is asking: the server the objects come from and the user's own id
/// there.
pub struct Scope<'a> {
    pub server_id: &'a str,
    pub own_user_id: &'a str,
    /// Used as creation time for objects Relay keeps no creation time for.
    pub now_ms: u64,
}

impl Scope<'_> {
    pub fn key(&self, relay_id: &str) -> String {
        format!("{}/{}", self.server_id, relay_id)
    }

    pub fn user_id(&self, ids: &mut dyn Ids, user_id: &str) -> String {
        if user_id == self.own_user_id {
            ids.snowflake(Kind::User, OWN_USER_KEY, self.now_ms)
        } else {
            ids.snowflake(Kind::User, &self.key(user_id), self.now_ms)
        }
    }

    pub fn guild_id(&self, ids: &mut dyn Ids) -> String {
        ids.snowflake(Kind::Community, self.server_id, self.now_ms)
    }

    pub fn channel_id(&self, ids: &mut dyn Ids, channel_id: &str) -> String {
        ids.snowflake(Kind::Channel, &self.key(channel_id), self.now_ms)
    }
}

/// A `UserPartial`.
pub fn user(scope: &Scope, ids: &mut dyn Ids, user: &User) -> Value {
    let display = user.profile.display_name.trim();
    json!({
        "id": scope.user_id(ids, &user.id),
        "username": user.username,
        "discriminator": "0000",
        "global_name": if display.is_empty() { Value::Null } else { json!(display) },
        "avatar": crate::people::users::avatar_hash(user),
        "avatar_color": null,
        "flags": 0
    })
}

/// READY's `user`: a `UserPartial` plus the fields that keep the client calm.
pub fn own_user(scope: &Scope, ids: &mut dyn Ids, own: &User) -> Value {
    let mut value = user(scope, ids, own);
    let extra = json!({
        "email": null,
        "verified": true,
        "mfa_enabled": false,
        "premium_type": null,
        "required_actions": [],
        "account_tier": "verified",
        "nsfw_allowed": true,
        "acls": [],
        "traits": []
    });
    if let (Some(target), Some(extra)) = (value.as_object_mut(), extra.as_object()) {
        for (key, entry) in extra {
            target.insert(key.clone(), entry.clone());
        }
    }
    value
}

/// A guild member. Relay keeps no join time, so the first time the bridge
/// saw the server stands in.
pub fn member(scope: &Scope, ids: &mut dyn Ids, bootstrap: &Bootstrap, member: &User) -> Value {
    let roles: Vec<String> = bootstrap
        .member_roles
        .iter()
        .filter(|entry| entry.user_id == member.id)
        .flat_map(|entry| entry.role_ids.iter())
        .map(|role| ids.snowflake(Kind::Role, &scope.key(role), scope.now_ms))
        .collect();
    json!({
        "user": user(scope, ids, member),
        "roles": roles,
        "joined_at": iso_from_ms(snowflake_ms(&scope.guild_id(ids))),
        "nick": null,
        "mute": false,
        "deaf": false
    })
}

/// A channel, or `None` for kinds the client has no place for yet.
pub fn channel(scope: &Scope, ids: &mut dyn Ids, channel: &Channel) -> Option<Value> {
    let kind = match channel.kind.as_str() {
        "text" | "announcement" => CHANNEL_TEXT,
        "voice" | "stage" => CHANNEL_VOICE,
        _ => return None,
    };
    let topic = channel.topic.trim();
    Some(json!({
        "id": scope.channel_id(ids, &channel.id),
        // READY adds this itself, but GUILD_CREATE and GUILD_SYNC store the
        // channel as sent. Without it the client computes no permissions and
        // drops the channel from the sidebar.
        "guild_id": scope.guild_id(ids),
        "type": kind,
        "name": channel.name,
        "position": channel.position,
        "parent_id": null,
        "topic": if topic.is_empty() { Value::Null } else { json!(topic) },
        "last_message_id": null,
        "permission_overwrites": [],
        "nsfw": false,
        "rate_limit_per_user": channel.slowmode_seconds
    }))
}

/// Whether a channel belongs to the hidden room of two friends' private call:
/// its group, its call or that call's text. The page shows the call in their
/// direct conversation, never as a channel of the community.
pub fn in_call_room(bootstrap: &Bootstrap, channel: &Channel) -> bool {
    let conversations = &bootstrap.conversations;
    conversations
        .iter()
        .filter(|call| call.kind == "group_voice")
        .filter(|call| {
            let group = conversations
                .iter()
                .find(|c| c.kind == "group" && call.parent_id.as_ref() == Some(&c.channel_id));
            group.is_none_or(|group| group.member_ids.len() <= 2)
        })
        .any(|call| {
            channel.id == call.channel_id
                || call.parent_id.as_ref() == Some(&channel.id)
                || channel.voice_parent_id.as_ref() == Some(&call.channel_id)
        })
}

/// One guild in READY, `GUILD_CREATE` or `GUILD_SYNC`.
pub fn guild(scope: &Scope, ids: &mut dyn Ids, bootstrap: &Bootstrap) -> Value {
    let guild_id = scope.guild_id(ids);
    let name = if bootstrap.server_presentation.name.trim().is_empty() {
        bootstrap.server_name.as_str()
    } else {
        bootstrap.server_presentation.name.as_str()
    };
    let owner = bootstrap
        .members
        .iter()
        .find(|member| member.role == "admin")
        .map(|member| scope.user_id(ids, &member.id))
        // The client only compares this with the user's own id.
        .unwrap_or_else(|| guild_id.clone());
    let system_channel = bootstrap
        .server_presentation
        .system_channel_id
        .as_deref()
        .map(|id| scope.channel_id(ids, id));
    let mut channels: Vec<Value> = bootstrap
        .channels
        .iter()
        .filter(|entry| !in_call_room(bootstrap, entry))
        // Listed once, among the private channels (`people::channels::list`).
        .filter(|entry| !crate::people::channels::is_group(bootstrap, &entry.id))
        .filter_map(|entry| channel(scope, ids, entry))
        .collect();
    channels.sort_by_key(|entry| entry["position"].as_i64().unwrap_or(0));
    let mut roles = vec![json!({
        // The everyone role carries the guild's id.
        "id": guild_id,
        "name": "@everyone",
        "color": 0,
        "position": 0,
        "permissions": (VIEW_CHANNEL | READ_MESSAGE_HISTORY | SEND_MESSAGES | VIEW_CHANNEL_MEMBERS).to_string(),
        "hoist": false,
        "mentionable": false,
        "icon": null,
        "unicode_emoji": null
    })];
    for role in &bootstrap.roles {
        roles.push(json!({
            "id": ids.snowflake(Kind::Role, &scope.key(&role.id), scope.now_ms),
            "name": role.name,
            "color": role.color,
            "position": role.position,
            "permissions": "0",
            "hoist": false,
            "mentionable": false,
            "icon": null,
            "unicode_emoji": null
        }));
    }
    let members: Vec<Value> = bootstrap
        .members
        .iter()
        .map(|entry| member(scope, ids, bootstrap, entry))
        .collect();
    json!({
        "id": guild_id,
        "properties": {
            "id": guild_id,
            "name": name,
            "icon": null,
            "vanity_url_code": null,
            "owner_id": owner,
            "system_channel_id": system_channel,
            "features": []
        },
        "channels": channels,
        "roles": roles,
        "member_count": members.len(),
        "members": members,
        "emojis": [],
        "joined_at": iso_from_ms(snowflake_ms(&guild_id))
    })
}

/// A server the person has joined but Relay has not connected to in this
/// run: its name in the rail, no channels. Selecting it asks for a sync, and
/// the host connects then. `own` is the person's user from a connected server.
pub fn placeholder_guild(
    ids: &mut dyn Ids,
    server_id: &str,
    name: &str,
    own: Value,
    now_ms: u64,
) -> Value {
    let guild_id = ids.snowflake(Kind::Community, server_id, now_ms);
    let joined = iso_from_ms(snowflake_ms(&guild_id));
    json!({
        "id": guild_id,
        "properties": {
            "id": guild_id,
            "name": name,
            "icon": null,
            "vanity_url_code": null,
            // The client only compares this with the user's own id.
            "owner_id": guild_id,
            "system_channel_id": null,
            "features": []
        },
        "channels": [],
        "roles": [{
            "id": guild_id,
            "name": "@everyone",
            "color": 0,
            "position": 0,
            "permissions": (VIEW_CHANNEL | READ_MESSAGE_HISTORY).to_string(),
            "hoist": false,
            "mentionable": false,
            "icon": null,
            "unicode_emoji": null
        }],
        "member_count": 1,
        "members": [{
            "user": own,
            "roles": [],
            "joined_at": joined,
            "nick": null,
            "mute": false,
            "deaf": false
        }],
        "emojis": [],
        "joined_at": joined
    })
}

/// READY's `d`. `guilds` come from `guild`, one per connected server.
pub fn ready(session_id: &str, own_user: Value, guilds: Vec<Value>) -> Value {
    json!({
        "session_id": session_id,
        "user": own_user,
        "guilds": guilds,
        "private_channels": [],
        "presences": [],
        "read_states": [],
        "user_guild_settings": [],
        "relationships": [],
        "users": []
    })
}

/// A message for `MESSAGE_CREATE` or a history page. `content` is the text
/// to show: the decrypted text, or a placeholder when it could not be read.
pub fn message(
    scope: &Scope,
    ids: &mut dyn Ids,
    message: &Message,
    content: &str,
) -> Option<Value> {
    let channel = message.channel_id.as_deref()?;
    let created_ms = ms_from_rfc3339(&message.created_at).unwrap_or(scope.now_ms);
    let edited = message
        .edited_at
        .as_deref()
        .and_then(ms_from_rfc3339)
        .map(iso_from_ms);
    Some(json!({
        "id": ids.snowflake(Kind::Message, &scope.key(&message.id), created_ms),
        "channel_id": scope.channel_id(ids, channel),
        "guild_id": scope.guild_id(ids),
        "author": user(scope, ids, &message.author),
        "type": 0,
        "flags": 0,
        "content": content,
        "timestamp": iso_from_ms(created_ms),
        "edited_timestamp": edited,
        "pinned": message.pinned_at.is_some(),
        "tts": false,
        "mention_everyone": false,
        "mentions": [],
        "mention_roles": [],
        "attachments": [],
        "embeds": [],
        "nonce": message.client_id
    }))
}

/// The member sidebar's rows for one channel: a `GUILD_MEMBER_LIST_UPDATE`
/// SYNC covering `range`. `online` says who is shown under "online".
pub fn member_list(
    scope: &Scope,
    ids: &mut dyn Ids,
    bootstrap: &Bootstrap,
    channel_snowflake: &str,
    range: (u64, u64),
    online: &dyn Fn(&str) -> bool,
) -> Value {
    Sidebar::new(bootstrap, online).window(scope, ids, channel_snowflake, range)
}

/// Keep presence consistent across all ranges in one subscription. Only
/// requested rows need JSON, role resolution and persistent user IDs.
pub(crate) struct Sidebar<'a> {
    bootstrap: &'a Bootstrap,
    present: Vec<&'a User>,
    away: Vec<&'a User>,
}

impl<'a> Sidebar<'a> {
    pub(crate) fn new(bootstrap: &'a Bootstrap, online: impl Fn(&str) -> bool) -> Self {
        let (present, away) = bootstrap.members.iter().partition(|user| online(&user.id));
        Self {
            bootstrap,
            present,
            away,
        }
    }

    pub(crate) fn window(
        &self,
        scope: &Scope,
        ids: &mut dyn Ids,
        channel: &str,
        range: (u64, u64),
    ) -> Value {
        // Both nonempty groups contribute one header to the inclusive wire range.
        let limit = self.bootstrap.members.len() as u64 + 2;
        let start = range.0.min(limit) as usize;
        let end = range.1.saturating_add(1).min(limit) as usize;
        let mut offset = 0;
        let mut items = Vec::new();
        let mut groups = Vec::new();
        for (status, people) in [("online", &self.present), ("offline", &self.away)] {
            if people.is_empty() {
                continue;
            }
            let group = json!({"id": status, "count": people.len()});
            if (start..end).contains(&offset) {
                items.push(json!({"group": group}));
            }
            groups.push(group);
            offset += 1;
            let first = start.saturating_sub(offset).min(people.len());
            let last = end.saturating_sub(offset).min(people.len()).max(first);
            for person in &people[first..last] {
                let mut row = member(scope, ids, self.bootstrap, person);
                row["presence"] = json!({ "status": status });
                let mut item = Value::Object(Default::default());
                item["member"] = row;
                items.push(item);
            }
            offset += people.len();
        }
        let mut result = json!({
            "guild_id": scope.guild_id(ids),
            "id": "everyone",
            "channel_id": channel,
            "member_count": self.bootstrap.members.len(),
            "online_count": self.present.len(),
            "groups": groups,
            "ops": [{"op": "SYNC", "range": [range.0, range.1]}]
        });
        result["ops"][0]["items"] = Value::Array(items);
        result
    }
}

fn snowflake_ms(snowflake: &str) -> u64 {
    snowflake
        .parse::<u64>()
        .map(|value| (value >> crate::ids::TIMESTAMP_SHIFT) + crate::ids::EPOCH_MS)
        .unwrap_or(crate::ids::EPOCH_MS)
}

/// `2026-12-11T12:00:00.000Z` for a Unix time in milliseconds.
pub fn iso_from_ms(ms: u64) -> String {
    let seconds = ms / 1000;
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        ms % 1000
    )
}

/// Unix milliseconds for an RFC 3339 time such as Relay's `created_at`.
/// `None` when the text is not one.
pub fn ms_from_rfc3339(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    if bytes.len() < 20 || !text.is_ascii() {
        return None;
    }
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut index = 19;
    let mut millis = 0i64;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        let digits = &text[start..index];
        if digits.is_empty() {
            return None;
        }
        let padded = format!("{digits:0<3}");
        millis = padded[..3].parse().ok()?;
    }
    let offset_minutes = match bytes.get(index)? {
        b'Z' | b'z' if index + 1 == bytes.len() => 0,
        sign @ (b'+' | b'-') if index + 6 == bytes.len() && bytes[index + 3] == b':' => {
            let minutes = number(index + 1, index + 3)? * 60 + number(index + 4, index + 6)?;
            if *sign == b'+' {
                minutes
            } else {
                -minutes
            }
        }
        _ => return None,
    };
    // Days since 1970-01-01 from a civil date.
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second - offset_minutes * 60;
    u64::try_from(seconds * 1000 + millis).ok()
}

#[cfg(test)]
#[path = "world_tests.rs"]
mod tests;
