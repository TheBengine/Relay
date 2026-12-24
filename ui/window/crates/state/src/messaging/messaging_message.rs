// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/models/MessagingMessage.ts

use crate::messaging::embeddable_code_link_content::{find_code_links, CodeLinks};
use crate::messaging::reaction_utils::emoji_equals;
use crate::user::user::User;
use crate::{channels, guild_members, guilds, message_poll_votes, message_reactions, relationships, users};
use base::constants::channel_constants::{message_flags, message_states, message_types};
use base::wire::{self, Field, When};
use base::{Id, Str};
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct MessageCall {
    pub participants: Vec<Id>,
    pub ended_timestamp: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: Id,
    pub channel_id: Id,
    pub guild_id: Option<Id>,
    pub author: Rc<User>,
    pub webhook_id: Option<Id>,
    /// `message_types`
    pub kind: u32,
    pub flags: u32,
    pub pinned: bool,
    pub mention_everyone: bool,
    pub tts: bool,
    pub content: Str,
    pub timestamp: f64,
    pub edited_timestamp: Option<f64>,
    pub mentions: Rc<[Rc<User>]>,
    pub mention_roles: Rc<[Id]>,
    pub mention_channels: Rc<[wire::ChannelMention]>,
    /// Every one with an `id`.
    pub embeds: Rc<[wire::Embed]>,
    /// Without its results: those are in [`message_poll_votes`].
    pub poll: Option<Rc<wire::Poll>>,
    pub poll_finalized: bool,
    pub attachments: Rc<[wire::Attachment]>,
    pub sticker_items: Rc<[wire::MessageSticker]>,
    pub message_reference: Option<wire::MessageReference>,
    pub referenced_message: Option<Rc<Message>>,
    pub message_snapshots: Option<Rc<[wire::MessageSnapshot]>>,
    pub call: Option<MessageCall>,
    /// `message_states`
    pub state: Str,
    pub nonce: Option<Str>,
    /// Codes of invites and themes that the text links to.
    pub invites: Rc<[Str]>,
    pub themes: Rc<[Str]>,
    pub allowed_mentions: Option<wire::AllowedMentions>,
    pub favorite_meme_id: Option<Str>,
    pub poll_request: Option<wire::PollRequest>,
    /// How Relay protected the message (lock marks).
    pub relay: Option<wire::RelayMark>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MessageOptions {
    pub skip_user_cache: bool,
    /// Keep what is known about its reactions when the server says nothing about them.
    pub preserve_missing_reactions: bool,
    pub skip_reaction_hydration: bool,
}

const EMBED_CACHE_CAPACITY: usize = 4096;
thread_local! {
    static EMBED_IDS: RefCell<(u64, FxHashMap<String, Str>, VecDeque<String>)> = RefCell::default();
}

/// The same embed gets the same id, so that it stays in place when a message is read again.
fn embed_id(embed: &wire::Embed) -> Str {
    let key = serde_json::to_string(embed).unwrap_or_default();
    EMBED_IDS.with_borrow_mut(|(next, ids, order)| {
        if let Some(id) = ids.get(&key) {
            return id.clone();
        }
        let id: Str = format!("embed_{next}").into();
        *next += 1;
        if ids.len() >= EMBED_CACHE_CAPACITY {
            if let Some(oldest) = order.pop_front() {
                ids.remove(&oldest);
            }
        }
        order.push_back(key.clone());
        ids.insert(key, id.clone());
        id
    })
}

fn list<T: Clone>(field: &Field<Vec<T>>) -> Rc<[T]> {
    field.value().map(|list| Rc::from(&list[..])).unwrap_or_default()
}

/// `??` of the source: `null` does not count as an answer.
fn or<T: Clone>(new: &Field<T>, old: Field<T>) -> Field<T> {
    new.cloned().map_or(old, Field::Is)
}

fn known<T>(value: Option<T>) -> Field<T> {
    value.map_or(Field::Absent, Field::Is)
}

impl Message {
    pub fn new(message: &wire::Message) -> Self {
        Self::with_options(message, MessageOptions::default())
    }

    /// Makes its people known to [`users`] and its reactions and votes to their stores, unless told not to.
    pub fn with_options(message: &wire::Message, options: MessageOptions) -> Self {
        let webhook_id = message.webhook_id.cloned();
        let author = message.author.value();
        if !options.skip_user_cache {
            let author = author.filter(|_| webhook_id.is_none());
            let mentions = message.mentions.value().into_iter().flatten();
            users().cache_users(author.into_iter().chain(mentions).chain(message.users.value().into_iter().flatten()));
        }
        let author = author.cloned().unwrap_or_default();
        let author = users()
            .get_user(author.id)
            .filter(|_| webhook_id.is_none())
            .unwrap_or_else(|| Rc::new(User::new(&author)));
        if !options.skip_reaction_hydration {
            if message.reactions.is_present() || !options.preserve_missing_reactions {
                message_reactions().hydrate_message_reactions(message.id, &list(&message.reactions));
            }
            let results = message.poll.value().and_then(|poll| poll.results.value());
            message_poll_votes().hydrate_results(message.id, results);
        }
        let content = message.content.or(Str::EMPTY);
        let CodeLinks { invites, themes } = find_code_links(&content);
        let embed = |embed: &wire::Embed| match embed.id {
            Field::Is(_) => embed.clone(),
            _ => wire::Embed { id: Field::Is(embed_id(embed)), ..embed.clone() },
        };
        let poll = message.poll.value();
        Self {
            id: message.id,
            channel_id: message.channel_id,
            guild_id: message.guild_id.cloned(),
            author,
            webhook_id,
            kind: message.r#type.or(0),
            flags: message.flags.or(0),
            pinned: message.pinned.or(false),
            mention_everyone: message.mention_everyone.or(false),
            tts: message.tts.or(false),
            content,
            timestamp: message.timestamp.value().map_or(f64::NAN, |at| at.ms()),
            edited_timestamp: message.edited_timestamp.value().map(|at| at.ms()),
            mentions: message.mentions.value().into_iter().flatten().map(|user| Rc::new(User::new(user))).collect(),
            mention_roles: list(&message.mention_roles),
            mention_channels: list(&message.mention_channels),
            embeds: message.embeds.value().into_iter().flatten().map(embed).collect(),
            poll: poll.map(|poll| Rc::new(wire::Poll { results: Field::Absent, ..poll.clone() })),
            poll_finalized: poll.and_then(|poll| poll.results.value()).is_some_and(|results| results.is_finalized),
            attachments: list(&message.attachments),
            sticker_items: list(&message.stickers),
            message_reference: message.message_reference.cloned(),
            referenced_message: message.referenced_message.value().map(|referenced| {
                Rc::new(Self::with_options(
                    referenced,
                    MessageOptions {
                        skip_user_cache: true,
                        preserve_missing_reactions: true,
                        skip_reaction_hydration: options.skip_reaction_hydration,
                    },
                ))
            }),
            message_snapshots: message.message_snapshots.value().map(|snapshots| Rc::from(&snapshots[..])),
            call: message.call.value().map(|call| MessageCall {
                participants: call.participants.clone(),
                ended_timestamp: call.ended_timestamp.value().map(|at| at.ms()),
            }),
            state: message.state.or(Str::Static(message_states::SENT)),
            nonce: message.nonce.cloned(),
            invites,
            themes,
            allowed_mentions: message.allowed_mentions.cloned(),
            favorite_meme_id: message.favorite_meme_id.cloned(),
            poll_request: message.poll_request.cloned(),
            relay: message.relay.cloned(),
        }
    }

    pub fn has_flag(&self, flag: u32) -> bool {
        self.flags & flag == flag
    }
    pub fn suppress_embeds(&self) -> bool {
        self.has_flag(message_flags::SUPPRESS_EMBEDS)
    }
    pub fn is_crossposted(&self) -> bool {
        self.has_flag(message_flags::CROSSPOSTED)
    }
    pub fn is_crosspost_copy(&self) -> bool {
        self.has_flag(message_flags::IS_CROSSPOST)
    }
    pub fn is_crosspost_source_deleted(&self) -> bool {
        self.has_flag(message_flags::IS_CROSSPOST | message_flags::SOURCE_MESSAGE_DELETED)
    }

    /// Written by somebody, not by the system.
    pub fn is_user_message(&self) -> bool {
        matches!(self.kind, message_types::DEFAULT | message_types::REPLY | message_types::CLIENT_SYSTEM)
    }
    pub fn is_client_system_message(&self) -> bool {
        self.kind == message_types::CLIENT_SYSTEM
    }
    pub fn is_system_message(&self) -> bool {
        !self.is_user_message()
    }
    pub fn is_author(&self, user: Option<Id>) -> bool {
        user == Some(self.author.id)
    }
    pub fn is_current_user_author(&self) -> bool {
        self.is_author(users().current_user_id())
    }

    pub fn is_mentioned(&self) -> bool {
        self.is_mentioned_unless(MentionSuppression::default())
    }
    pub fn is_mentioned_unless(&self, suppressed: MentionSuppression) -> bool {
        let people = self.mentions.iter().map(|user| user.id);
        mentions_current_user(self.channel_id, self.mention_everyone, people, &self.mention_roles, suppressed)
    }

    pub fn is_sending(&self) -> bool {
        self.state == message_states::SENDING
    }
    pub fn has_failed(&self) -> bool {
        self.state == message_states::FAILED
    }
    pub fn is_editing(&self) -> bool {
        self.state == message_states::EDITING
    }
    /// Its author is blocked.
    pub fn is_blocked(&self) -> bool {
        relationships().is_blocked(self.author.id)
    }

    pub fn reactions(&self) -> Rc<[wire::Reaction]> {
        message_reactions().get_message_reactions(self.id)
    }

    pub fn poll_answer_counts(&self) -> Rc<[wire::PollAnswerCount]> {
        message_poll_votes().get_items(self.id)
    }

    fn poll_wire(&self) -> Field<wire::Poll> {
        let Some(poll) = &self.poll else { return Field::Absent };
        let results = wire::PollResults { is_finalized: self.poll_finalized, answer_counts: self.poll_answer_counts().to_vec() };
        Field::Is(wire::Poll { results: Field::Is(results), ..(**poll).clone() })
    }

    pub fn with_updates(&self, updates: &wire::Message) -> Self {
        if updates.reactions.is_present() {
            message_reactions().hydrate_message_reactions(self.id, &list(&updates.reactions));
        }
        let was = self.to_wire();
        let there = |new: &Field<bool>, old: bool| Field::Is(new.over(Some(old)).unwrap_or(false));
        let merged = wire::Message {
            id: self.id,
            channel_id: self.channel_id,
            guild_id: or(&updates.guild_id, was.guild_id),
            author: or(&updates.author, was.author),
            webhook_id: or(&updates.webhook_id, was.webhook_id),
            r#type: or(&updates.r#type, was.r#type),
            flags: or(&updates.flags, was.flags),
            pinned: or(&updates.pinned, was.pinned),
            mention_everyone: there(&updates.mention_everyone, self.mention_everyone),
            tts: there(&updates.tts, self.tts),
            content: or(&updates.content, was.content),
            timestamp: was.timestamp,
            edited_timestamp: or(&updates.edited_timestamp, was.edited_timestamp),
            mentions: if updates.mentions.is_present() { updates.mentions.clone() } else { was.mentions },
            mention_roles: if updates.mention_roles.is_present() { updates.mention_roles.clone() } else { was.mention_roles },
            mention_channels: or(&updates.mention_channels, was.mention_channels),
            embeds: or(&updates.embeds, was.embeds),
            poll: if updates.poll.is_present() { updates.poll.clone() } else { was.poll },
            attachments: or(&updates.attachments, was.attachments),
            stickers: or(&updates.stickers, was.stickers),
            reactions: or(&updates.reactions, was.reactions),
            message_reference: or(&updates.message_reference, was.message_reference),
            referenced_message: or(&updates.referenced_message, was.referenced_message),
            message_snapshots: or(&updates.message_snapshots, was.message_snapshots),
            call: or(&updates.call, was.call),
            state: or(&updates.state, was.state),
            nonce: or(&updates.nonce, was.nonce),
            allowed_mentions: or(&updates.allowed_mentions, was.allowed_mentions),
            favorite_meme_id: or(&updates.favorite_meme_id, was.favorite_meme_id),
            poll_request: or(&updates.poll_request, was.poll_request),
            relay: if updates.relay.is_present() { updates.relay.clone() } else { was.relay },
            ..Default::default()
        };
        Self::with_options(&merged, MessageOptions { skip_user_cache: true, ..Default::default() })
    }

    pub fn without_referenced_message(&self) -> Self {
        Self { referenced_message: None, ..self.clone() }
    }

    pub fn without_reaction_emoji(&self, emoji: &wire::ReactionEmoji) -> Self {
        let left = self.reactions().iter().filter(|reaction| !emoji_equals(&reaction.emoji, emoji)).cloned().collect();
        self.with_updates(&wire::Message { reactions: Field::Is(left), ..Default::default() })
    }

    /// `toJSON` of the source.
    pub fn to_wire(&self) -> wire::Message {
        wire::Message {
            id: self.id,
            channel_id: self.channel_id,
            guild_id: known(self.guild_id),
            author: Field::Is(self.author.to_wire()),
            webhook_id: known(self.webhook_id),
            r#type: Field::Is(self.kind),
            flags: Field::Is(self.flags),
            pinned: Field::Is(self.pinned),
            mention_everyone: Field::Is(self.mention_everyone),
            tts: Field::Is(self.tts),
            content: Field::Is(self.content.clone()),
            timestamp: Field::Is(When::from_ms(self.timestamp)),
            edited_timestamp: known(self.edited_timestamp.map(When::from_ms)),
            mentions: Field::Is(self.mentions.iter().map(|user| user.to_wire()).collect()),
            mention_roles: Field::Is(self.mention_roles.to_vec()),
            mention_channels: Field::Is(self.mention_channels.to_vec()),
            embeds: Field::Is(self.embeds.to_vec()),
            poll: self.poll_wire(),
            attachments: Field::Is(self.attachments.to_vec()),
            stickers: Field::Is(self.sticker_items.to_vec()),
            reactions: Field::Is(self.reactions().to_vec()),
            message_reference: known(self.message_reference.clone()),
            referenced_message: known(self.referenced_message.as_ref().map(|message| Box::new(message.to_wire()))),
            message_snapshots: known(self.message_snapshots.as_ref().map(|snapshots| snapshots.to_vec())),
            // As in the source, the end of the call does not survive: its record spells the key differently.
            call: self
                .call
                .as_ref()
                .map(|call| wire::MessageCall { participants: call.participants.clone(), ended_timestamp: Field::Absent })
                .into(),
            state: Field::Is(self.state.clone()),
            nonce: known(self.nonce.clone()),
            allowed_mentions: known(self.allowed_mentions.clone()),
            favorite_meme_id: known(self.favorite_meme_id.clone()),
            poll_request: known(self.poll_request.clone()),
            relay: known(self.relay.clone()),
            ..Default::default()
        }
    }
}

/// `equals` of the source: what shows. Reactions and votes live in their own stores. Previews and forwarded files are
/// compared whole: Relay sends a picture's size a moment after the picture, and here nothing is drawn again without a difference.
impl PartialEq for Message {
    fn eq(&self, other: &Self) -> bool {
        let reference = |reference: &Option<wire::MessageReference>| {
            reference.as_ref().map(|it| (it.message_id, it.channel_id, it.guild_id, it.r#type))
        };
        let expiry = |poll: &Option<Rc<wire::Poll>>| poll.as_ref().map(|poll| poll.expiry);
        self.id == other.id
            && self.channel_id == other.channel_id
            && self.guild_id == other.guild_id
            && self.kind == other.kind
            && self.flags == other.flags
            && self.pinned == other.pinned
            && self.mention_everyone == other.mention_everyone
            && self.tts == other.tts
            && self.content == other.content
            && self.relay == other.relay
            && self.state == other.state
            && self.nonce == other.nonce
            && self.webhook_id == other.webhook_id
            && self.timestamp == other.timestamp
            && self.edited_timestamp == other.edited_timestamp
            && self.author == other.author
            && self.mentions == other.mentions
            && self.mention_roles == other.mention_roles
            && expiry(&self.poll) == expiry(&other.poll)
            && self.poll_finalized == other.poll_finalized
            && self.invites == other.invites
            && self.themes == other.themes
            && same(&self.mention_channels, &other.mention_channels, |a, b| {
                a.id == b.id && a.r#type == b.r#type && a.name == b.name
            })
            && self.embeds == other.embeds
            && same(&self.attachments, &other.attachments, |a, b| {
                a.id == b.id
                    && a.filename == b.filename
                    && a.size == b.size
                    && a.url == b.url
                    && a.proxy_url == b.proxy_url
                    && a.width == b.width
                    && a.height == b.height
                    && a.content_type == b.content_type
                    && a.flags == b.flags
            })
            && same(&self.sticker_items, &other.sticker_items, |a, b| {
                a.id == b.id && a.name == b.name && a.animated == b.animated
            })
            && reference(&self.message_reference) == reference(&other.message_reference)
            && self.referenced_message == other.referenced_message
            && match (&self.message_snapshots, &other.message_snapshots) {
                (Some(a), Some(b)) => same(a, b, snapshots_equal),
                (a, b) => a.is_none() && b.is_none(),
            }
            && self.call == other.call
    }
}

fn same<T>(a: &[T], b: &[T], equal: impl Fn(&T, &T) -> bool) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
}

fn snapshots_equal(a: &wire::MessageSnapshot, b: &wire::MessageSnapshot) -> bool {
    a.r#type == b.r#type
        && a.content == b.content
        && a.flags == b.flags
        && a.edited_timestamp == b.edited_timestamp
        && a.timestamp == b.timestamp
        && a.mentions == b.mentions
        && a.mention_roles == b.mention_roles
        && a.embeds == b.embeds
        && a.attachments == b.attachments
        && same(&list(&a.stickers), &list(&b.stickers), |a, b| a.id == b.id)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MentionSuppression {
    pub everyone: bool,
    pub roles: bool,
}

/// `messageMentionsCurrentUser`
pub fn message_mentions_current_user(message: &wire::Message, suppressed: MentionSuppression) -> bool {
    let people = message.mentions.value().into_iter().flatten().map(|user| user.id);
    let roles = message.mention_roles.value().map_or(&[][..], |roles| roles);
    mentions_current_user(message.channel_id, message.mention_everyone.or(false), people, roles, suppressed)
}

fn mentions_current_user(
    channel: Id,
    everyone: bool,
    mut people: impl Iterator<Item = Id>,
    roles: &[Id],
    suppressed: MentionSuppression,
) -> bool {
    let Some(channel) = channels().get_channel(channel) else { return false };
    if everyone && !suppressed.everyone {
        return true;
    }
    let me = users().current_user_id();
    if people.any(|user| Some(user) == me) {
        return true;
    }
    let (Some(guild), Some(me), false) = (channel.guild_id, me, suppressed.roles) else { return false };
    let Some(guild) = guilds().get_guild(guild) else { return false };
    let Some(member) = guild_members().get_member(guild.id, me) else { return false };
    roles.iter().any(|role| member.has_role(*role))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forwarded_picture_is_another_one_once_its_size_is_known() {
        let forwarded = |size: &str| -> wire::Message {
            serde_json::from_str(&format!(
                r#"{{"id":"1","channel_id":"2","type":0,"content":"","timestamp":"2026-12-23T00:00:00Z",
                "author":{{"id":"3","username":"bo","discriminator":"0001"}},"message_snapshots":[{{"type":0,"content":"",
                "timestamp":"2026-12-23T00:00:00Z","attachments":[{{"id":"4","filename":"a.png","size":9,"flags":0{size}}}]}}]}}"#
            ))
            .unwrap()
        };
        let message = Message::with_options(&forwarded(""), MessageOptions { skip_user_cache: true, ..Default::default() });
        assert!(message == message.with_updates(&forwarded("")));
        assert!(message != message.with_updates(&forwarded(r#","width":640,"height":400"#)));
    }
}
