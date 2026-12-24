//! One Relay message as Fluxer's `MessageResponseSchema`
//! (`packages/schema/src/domains/message/MessageResponseSchemas.ts`).
//!
//! The text is what Relay's core has already decrypted. Relay-only facts that
//! Fluxer has no field for travel in a `relay` object, which Fluxer's
//! schemas ignore and Relay's own components read.
use super::{embeds, expressions, forwards, media, mentions, polls::RelayPoll, voice};
use crate::ids::Kind;
use crate::world::{self, Scope};
use crate::Ids;
use relay_protocol::chat_features::LinkPreview;
use relay_protocol::{Attachment, MediaAsset, Message, Reaction, User};
use serde_json::{json, Map, Value};

/// Fluxer's `MessageTypes`.
pub const TYPE_DEFAULT: u64 = 0;
pub const TYPE_REPLY: u64 = 19;

/// What the wiring knows about the community a message is in.
pub trait Lookup {
    /// A member of this server by Relay user id.
    fn member(&self, user_id: &str) -> Option<User>;
    /// A channel of this community by name, as its Relay channel id.
    fn channel_by_name(&self, name: &str) -> Option<String>;
    /// True for a group conversation of the Friends service, whose Fluxer
    /// id is a `GroupDm` keyed by the channel id alone.
    fn is_group(&self, channel_id: &str) -> bool;
    /// The page's own origin, for media URLs (see `media`).
    fn media_origin(&self) -> &str;
    /// The community's own images, for its emoji and stickers in messages.
    fn assets(&self) -> &[MediaAsset] {
        &[]
    }
    /// For a voice channel's companion text channel, the voice channel.
    /// Fluxer shows a voice channel's text inside the voice channel, so the
    /// companion's messages are shown there.
    fn voice_parent(&self, _channel_id: &str) -> Option<String> {
        None
    }
    /// Width and height of an image attachment, once the wiring has read
    /// them from the decrypted file. Relay's server does not store them, and
    /// Fluxer shows an image inline only when it knows its size.
    fn image_size(&self, _attachment_id: &str) -> Option<(u32, u32)> {
        None
    }
    /// The preview of the message's first link, once Relay's core fetched
    /// it through the community's host: the link, the preview and whether
    /// the bridge serves its picture.
    fn link_preview(&self, _content: &str) -> Option<(String, LinkPreview, bool)> {
        None
    }
}

/// How far Relay could protect and read a message (`e2ee::MessageProtection`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Protection {
    Protected,
    Recovered,
    Legacy,
    Unavailable(String),
}

impl Protection {
    pub fn json(&self) -> Value {
        match self {
            Protection::Protected => json!({"protection": "protected"}),
            Protection::Recovered => json!({"protection": "recovered"}),
            Protection::Legacy => json!({"protection": "legacy"}),
            Protection::Unavailable(reason) => {
                json!({"protection": "unavailable", "reason": reason})
            }
        }
    }
}

/// Milliseconds of a Relay message's `created_at`, or `now_ms`.
pub fn created_ms(scope: &Scope, message: &Message) -> u64 {
    world::ms_from_rfc3339(&message.created_at).unwrap_or(scope.now_ms)
}

pub fn snowflake(scope: &Scope, ids: &mut dyn Ids, message: &Message) -> String {
    ids.snowflake(
        Kind::Message,
        &scope.key(&message.id),
        created_ms(scope, message),
    )
}

/// The Fluxer channel a message is shown in: its channel, or the direct
/// conversation with the other person.
pub fn channel_of(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    message: &Message,
) -> Option<String> {
    if message.channel_id.is_some() {
        return fluxer_channel(scope, ids, lookup, message.channel_id.as_deref(), None);
    }
    let recipient = message.recipient_id.as_deref()?;
    let peer = if message.author.id == scope.own_user_id {
        recipient
    } else {
        message.author.id.as_str()
    };
    fluxer_channel(scope, ids, lookup, None, Some(peer))
}

/// The Fluxer channel id of a Relay channel, group or direct conversation
/// with `peer`.
pub fn fluxer_channel(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    channel: Option<&str>,
    peer: Option<&str>,
) -> Option<String> {
    if let Some(channel) = channel {
        if lookup.is_group(channel) {
            return Some(ids.snowflake(Kind::GroupDm, channel, scope.now_ms));
        }
        if let Some(voice) = lookup.voice_parent(channel) {
            return Some(scope.channel_id(ids, &voice));
        }
        return Some(scope.channel_id(ids, channel));
    }
    let peer = peer?;
    Some(ids.snowflake(Kind::DmChannel, &scope.key(peer), scope.now_ms))
}

/// The message in Fluxer's shape, without `guild_id` (events add it).
/// `reply` is the message it answers, when that is loaded; otherwise a reply
/// target that was shown before is still linked by its id.
/// `protection` is `None` when Relay has not said.
pub fn to_fluxer(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    message: &Message,
    reply: Option<&Message>,
    protection: Option<&Protection>,
) -> Option<Value> {
    let channel = channel_of(scope, ids, lookup, message)?;
    let mut value = base(scope, ids, lookup, message, &channel, protection);
    if let Some(reply_id) = message.reply_to_id.as_deref().filter(|id| !id.is_empty()) {
        let loaded = reply.filter(|target| target.id == reply_id);
        let target = match loaded {
            Some(target) => Some(snowflake(scope, ids, target)),
            None => ids.existing(Kind::Message, &scope.key(reply_id)),
        };
        if let Some(target) = target {
            let referenced = match loaded {
                Some(found) => base(scope, ids, lookup, found, &channel, None),
                None => Value::Null,
            };
            let object = value.as_object_mut().expect("object");
            object.insert("type".into(), json!(TYPE_REPLY));
            object.insert(
                "message_reference".into(),
                json!({"channel_id": channel, "message_id": target, "type": 0}),
            );
            object.insert("referenced_message".into(), referenced);
        }
    }
    Some(value)
}

fn base(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    message: &Message,
    channel: &str,
    protection: Option<&Protection>,
) -> Value {
    let id = snowflake(scope, ids, message);
    let created = created_ms(scope, message);
    // A forwarded message shows its words and files as a copy inside it.
    let forwarded = forwards::parse(&message.content);
    let text = forwarded.unwrap_or(&message.content);
    let poll = RelayPoll::parse(text).filter(|_| forwarded.is_none());
    let unreadable = matches!(protection, Some(Protection::Unavailable(_)));
    let mentioned: Vec<User> = message
        .mentions
        .iter()
        .filter_map(|id| lookup.member(id))
        .collect();
    let mention_users: Vec<Value> = mentioned
        .iter()
        .map(|user| world::user(scope, ids, user))
        .collect();
    let content = if poll.is_some() || unreadable {
        String::new()
    } else {
        let users: Vec<(String, String)> = mentioned
            .iter()
            .zip(&mention_users)
            .filter_map(|(user, json)| {
                Some((user.username.clone(), json.get("id")?.as_str()?.to_owned()))
            })
            .collect();
        let channels: Vec<(String, String)> = channel_names(text)
            .into_iter()
            .filter_map(|name| {
                let relay = lookup.channel_by_name(&name)?;
                Some((name, scope.channel_id(ids, &relay)))
            })
            .collect();
        mentions::to_fluxer(
            text,
            |name| {
                users
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(name))
                    .map(|(_, s)| s.clone())
            },
            |name| {
                channels
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, s)| s.clone())
            },
        )
    };
    let (content, stickers) = expressions::to_fluxer(&content, |kind, id| {
        let asset = lookup
            .assets()
            .iter()
            .find(|a| a.kind == kind && a.id == id)?;
        Some(asset_snowflake(scope, ids, asset))
    });
    let author = world::user(scope, ids, &message.author);
    let mut flags = 0;
    let mut attachments = Vec::new();
    for attachment in &message.attachments {
        if media::is_voice(attachment) {
            flags |= voice::VOICE_MESSAGE_FLAG;
        }
        attachments.push(attachment_json(
            scope,
            ids,
            lookup.media_origin(),
            attachment,
            created,
            lookup.image_size(&attachment.id),
        ));
    }
    let own = scope.own_user_id;
    let mut object = Map::new();
    object.insert("id".into(), json!(id));
    object.insert("channel_id".into(), json!(channel));
    object.insert("author".into(), author);
    object.insert("type".into(), json!(TYPE_DEFAULT));
    object.insert("flags".into(), json!(flags));
    object.insert("content".into(), json!(content));
    object.insert("timestamp".into(), json!(world::iso_from_ms(created)));
    let edited = message
        .edited_at
        .as_deref()
        .and_then(world::ms_from_rfc3339)
        .map(world::iso_from_ms);
    object.insert("edited_timestamp".into(), json!(edited));
    object.insert("pinned".into(), json!(message.pinned_at.is_some()));
    object.insert("mention_everyone".into(), json!(false));
    object.insert("tts".into(), json!(false));
    object.insert("mentions".into(), json!(mention_users));
    object.insert("mention_roles".into(), json!([]));
    let embeds: Vec<Value> = embeds::gif_embed(lookup.media_origin(), text)
        .or_else(|| {
            let (link, preview, picture) = lookup.link_preview(text)?;
            Some(embeds::link_embed(
                lookup.media_origin(),
                &link,
                &preview,
                picture,
            ))
        })
        .into_iter()
        .collect();
    object.insert("embeds".into(), json!(embeds));
    object.insert("attachments".into(), json!(attachments));
    object.insert(
        "reactions".into(),
        json!(reactions_json(&message.reactions, own, |emoji| {
            emoji_json(scope, ids, lookup.assets(), emoji)
        })),
    );
    if let Some(poll) = &poll {
        object.insert("poll".into(), poll.to_fluxer(&message.reactions, own));
    }
    if !stickers.is_empty() {
        object.insert("stickers".into(), json!(stickers));
    }
    if let Some(nonce) = message.client_id.as_deref().filter(|n| !n.is_empty()) {
        object.insert("nonce".into(), json!(nonce));
    }
    if let Some(protection) = protection {
        object.insert("relay".into(), protection.json());
    }
    if forwarded.is_some() && !unreadable {
        let mut snapshot = Map::new();
        for (key, empty) in [
            ("content", json!("")),
            ("embeds", json!([])),
            ("attachments", json!([])),
            ("stickers", json!([])),
            ("flags", json!(0)),
        ] {
            let moved = object.insert(key.into(), empty.clone()).unwrap_or(empty);
            snapshot.insert(key.into(), moved);
        }
        let mentioned: Vec<&Value> = mention_users.iter().filter_map(|u| u.get("id")).collect();
        snapshot.insert("mentions".into(), json!(mentioned));
        snapshot.insert("timestamp".into(), json!(world::iso_from_ms(created)));
        snapshot.insert("edited_timestamp".into(), Value::Null);
        snapshot.insert("type".into(), json!(TYPE_DEFAULT));
        object.insert(
            "message_snapshots".into(),
            Value::Array(vec![Value::Object(snapshot)]),
        );
    }
    Value::Object(object)
}

/// `#name` words in Relay text, for looking channels up once each.
fn channel_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (at, _) in text.match_indices('#') {
        let tail = &text[at + 1..];
        let length = tail
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-')))
            .unwrap_or(tail.len());
        let name = &tail[..length];
        if !name.is_empty() && !names.iter().any(|n| n == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// Fluxer's `MessageAttachmentResponse`. The URL points at the bridge, which
/// serves the bytes Relay's core decrypted.
pub fn attachment_json(
    scope: &Scope,
    ids: &mut dyn Ids,
    origin: &str,
    attachment: &Attachment,
    created_ms: u64,
    size: Option<(u32, u32)>,
) -> Value {
    let id = ids.snowflake(Kind::Attachment, &scope.key(&attachment.id), created_ms);
    let url = media::attachment_url(origin, &id);
    let voice = media::is_voice(attachment);
    let content_type = if voice {
        media::OGG_OPUS.to_owned()
    } else {
        attachment.mime.clone()
    };
    let mut value = json!({
        "id": id,
        "filename": attachment.name,
        "content_type": content_type,
        "size": attachment.size,
        "url": url,
        "proxy_url": url,
        "content_hash": media::content_hash(&attachment.id),
        "flags": 0,
    });
    if let Some((width, height)) = size.filter(|(w, h)| *w > 0 && *h > 0) {
        value["width"] = json!(width);
        value["height"] = json!(height);
    }
    value
}

/// True for an attachment Fluxer would show inline once it knows the
/// picture's size, so the wiring reads the size from the file.
pub fn wants_size(attachment: &Attachment) -> bool {
    !media::is_voice(attachment)
        && matches!(
            attachment.mime.as_str(),
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp"
        )
}

/// Fluxer's reaction list. Poll votes are not reactions there.
pub fn reactions_json(
    reactions: &[Reaction],
    own: &str,
    mut emoji: impl FnMut(&str) -> Value,
) -> Vec<Value> {
    reactions
        .iter()
        .filter(|r| !super::polls::is_vote(&r.emoji) && !r.user_ids.is_empty())
        .map(|r| {
            json!({
                "emoji": emoji(&r.emoji),
                "count": r.user_ids.len(),
                "me": r.user_ids.iter().any(|u| u == own),
            })
        })
        .collect()
}

/// Which part of a list of people the window asks for (`limit`, `after`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserPage {
    /// The last id of the page before.
    pub after: Option<u64>,
    pub limit: usize,
}

impl Default for UserPage {
    fn default() -> Self {
        Self {
            after: None,
            limit: MAX_USER_PAGE,
        }
    }
}

/// Fluxer's largest page of people.
const MAX_USER_PAGE: usize = 100;

impl UserPage {
    pub fn of(request: &crate::Request) -> Self {
        Self {
            after: request.query_value("after").and_then(|v| v.parse().ok()),
            limit: request
                .query_value("limit")
                .and_then(|v| v.parse().ok())
                .map_or(MAX_USER_PAGE, |limit: usize| limit.clamp(1, MAX_USER_PAGE)),
        }
    }

    /// The `UserPartial`s of this page, ordered by id, and whether more
    /// follow. Someone who left is still listed, so the names match the count.
    fn users(
        &self,
        scope: &Scope,
        ids: &mut dyn Ids,
        lookup: &dyn Lookup,
        people: &[String],
    ) -> (Vec<Value>, bool) {
        let mut rows: Vec<(u64, Value)> = people
            .iter()
            .map(|id| {
                let user = lookup.member(id).unwrap_or_else(|| User {
                    id: id.clone(),
                    username: "Former member".into(),
                    ..Default::default()
                });
                let value = world::user(scope, ids, &user);
                let flake = value["id"].as_str().and_then(|v| v.parse().ok());
                (flake.unwrap_or(0), value)
            })
            .filter(|(id, _)| self.after.is_none_or(|after| *id > after))
            .collect();
        rows.sort_by_key(|(id, _)| *id);
        rows.dedup_by_key(|(id, _)| *id);
        let more = rows.len() > self.limit;
        rows.truncate(self.limit);
        (rows.into_iter().map(|(_, value)| value).collect(), more)
    }
}

/// Fluxer's `ReactionUsersPageResponse`: who reacted with `emoji`.
pub fn reaction_users(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    message: &Message,
    emoji: &str,
    page: &UserPage,
) -> Value {
    let people: Vec<String> = message
        .reactions
        .iter()
        .filter(|r| r.emoji == emoji)
        .flat_map(|r| r.user_ids.iter().cloned())
        .collect();
    let (items, more) = page.users(scope, ids, lookup, &people);
    let next = items.last().filter(|_| more).map(|user| user["id"].clone());
    json!({"items": items, "has_more": more, "next_after": next})
}

/// Fluxer's `PollAnswerVotersResponse`; `None` when the message is no poll
/// or has no such answer.
pub fn poll_voters(
    scope: &Scope,
    ids: &mut dyn Ids,
    lookup: &dyn Lookup,
    message: &Message,
    answer_id: i64,
    page: &UserPage,
) -> Option<Value> {
    let poll = RelayPoll::parse(&message.content)?;
    let index = usize::try_from(answer_id.checked_sub(1)?).ok()?;
    let people = poll.voters(&message.reactions).into_iter().nth(index)?;
    let (users, _) = page.users(scope, ids, lookup, &people);
    Some(json!({"users": users}))
}

/// A Relay reaction as Fluxer's `ReactionEmojiResponse`. A community's own
/// emoji is stored as `:name:` (see `expressions`).
pub fn emoji_json(
    scope: &Scope,
    ids: &mut dyn Ids,
    assets: &[MediaAsset],
    emoji: &str,
) -> Value {
    let own = expressions::reaction_name(emoji)
        .and_then(|name| assets.iter().find(|a| a.kind == "emoji" && a.name == name));
    match own {
        Some(asset) => json!({
            "id": asset_snowflake(scope, ids, asset), "name": asset.name, "animated": false,
        }),
        None => json!({"id": null, "name": emoji}),
    }
}

/// The same id the community's emoji and sticker lists give the asset
/// (`guild_admin::model`).
fn asset_snowflake(scope: &Scope, ids: &mut dyn Ids, asset: &MediaAsset) -> String {
    let kind = if asset.kind == "sticker" {
        Kind::Sticker
    } else {
        Kind::Emoji
    };
    ids.snowflake(kind, &scope.key(&asset.id), scope.now_ms)
}

#[cfg(test)]
#[path = "message_tests.rs"]
pub(crate) mod tests;
