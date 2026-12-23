// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{wire, Channel, Field, Member, User, When};
use crate::Id;
use view::Str;

wire! {
    pub struct EmbedAuthor {
        name: Str,
        url: Field<Str>,
        icon_url: Field<Str>,
        proxy_icon_url: Field<Str>,
    }
    pub struct EmbedProvider {
        name: Str,
        url: Field<Str>,
    }
    pub struct EmbedFooter {
        text: Str,
        icon_url: Field<Str>,
        proxy_icon_url: Field<Str>,
    }
    pub struct EmbedField {
        name: Str,
        value: Str,
        inline: bool,
    }
    pub struct EmbedMedia {
        url: Str,
        proxy_url: Field<Str>,
        content_type: Field<Str>,
        content_hash: Field<Str>,
        width: Field<u32>,
        height: Field<u32>,
        placeholder: Field<Str>,
        flags: u32,
        description: Field<Str>,
        duration: Field<f64>,
        nsfw: Field<bool>,
    }
    pub struct Embed {
        /// Given by this window (`embed_…`), not by the server.
        id: Field<Str>,
        #[serde(rename = "type")]
        r#type: Str,
        url: Field<Str>,
        title: Field<Str>,
        color: Field<u32>,
        timestamp: Field<When>,
        description: Field<Str>,
        author: Field<EmbedAuthor>,
        image: Field<EmbedMedia>,
        thumbnail: Field<EmbedMedia>,
        footer: Field<EmbedFooter>,
        fields: Field<Vec<EmbedField>>,
        provider: Field<EmbedProvider>,
        video: Field<EmbedMedia>,
        audio: Field<EmbedMedia>,
        html: Field<Str>,
        html_width: Field<u32>,
        html_height: Field<u32>,
        flags: Field<u32>,
        nsfw: Field<bool>,
        children: Field<Vec<Embed>>,
    }

    pub struct Attachment {
        id: Id,
        filename: Str,
        title: Field<Str>,
        description: Field<Str>,
        content_type: Field<Str>,
        size: f64,
        url: Field<Str>,
        proxy_url: Field<Str>,
        width: Field<u32>,
        height: Field<u32>,
        placeholder: Field<Str>,
        flags: u32,
        duration: Field<f64>,
        waveform: Field<Str>,
        content_hash: Field<Str>,
        nsfw: Field<bool>,
        expires_at: Field<When>,
        expired: Field<bool>,
    }

    pub struct MessageReference {
        message_id: Field<Id>,
        channel_id: Id,
        guild_id: Field<Id>,
        /// 0 a reply, 1 a forward.
        #[serde(rename = "type")]
        r#type: Field<u32>,
        attachment_ids: Field<Vec<Id>>,
        embed_indices: Field<Vec<u32>>,
    }

    /// An emoji of a community (`id`) or a character (`name`).
    pub struct ReactionEmoji {
        id: Field<Id>,
        name: Str,
        animated: Field<bool>,
        url: Field<Str>,
    }
    pub struct Reaction {
        emoji: ReactionEmoji,
        count: u32,
        me: Field<bool>,
        me_burst: Field<bool>,
    }

    pub struct MessageCall {
        participants: Vec<Id>,
        ended_timestamp: Field<When>,
    }

    pub struct MessageSticker {
        id: Id,
        name: Str,
        animated: bool,
        nsfw: Field<bool>,
    }

    pub struct ChannelMention {
        id: Id,
        guild_id: Field<Id>,
        name: Str,
        #[serde(rename = "type")]
        r#type: u32,
        parent_id: Field<Id>,
    }

    pub struct MessageSnapshot {
        #[serde(rename = "type")]
        r#type: u32,
        content: Str,
        flags: Field<u32>,
        timestamp: When,
        edited_timestamp: Field<When>,
        mentions: Field<Vec<Id>>,
        mention_roles: Field<Vec<Id>>,
        mention_channels: Field<Vec<ChannelMention>>,
        embeds: Field<Vec<Embed>>,
        attachments: Field<Vec<Attachment>>,
        stickers: Field<Vec<MessageSticker>>,
    }

    pub struct AllowedMentions {
        parse: Field<Vec<Str>>,
        roles: Field<Vec<Id>>,
        users: Field<Vec<Id>>,
        replied_user: Field<bool>,
    }

    pub struct PollText {
        text: Str,
    }
    pub struct PollMedia {
        text: Str,
        emoji: Field<ReactionEmoji>,
    }
    pub struct PollAnswer {
        answer_id: Field<u32>,
        poll_media: PollMedia,
    }
    pub struct PollAnswerCount {
        id: u32,
        count: u32,
        me_voted: Field<bool>,
    }
    pub struct PollResults {
        is_finalized: bool,
        answer_counts: Vec<PollAnswerCount>,
    }
    pub struct Poll {
        question: PollText,
        answers: Vec<PollAnswer>,
        expiry: When,
        allow_multiselect: bool,
        anonymous_voting: bool,
        layout_type: u32,
        results: Field<PollResults>,
    }
    /// A poll on its way to the server.
    pub struct PollRequest {
        question: PollText,
        answers: Vec<PollAnswer>,
        /// Hours.
        duration: Field<u32>,
        allow_multiselect: Field<bool>,
        anonymous_voting: Field<bool>,
        layout_type: Field<u32>,
    }

    /// Relay's own field: how the message was protected.
    pub struct RelayMark {
        /// `protected`, `recovered`, `legacy` or `unavailable`.
        protection: Str,
        reason: Field<Str>,
    }

    pub struct Message {
        id: Id,
        channel_id: Id,
        guild_id: Field<Id>,
        author: Field<User>,
        member: Field<Member>,
        webhook_id: Field<Id>,
        #[serde(rename = "type")]
        r#type: Field<u32>,
        flags: Field<u32>,
        pinned: Field<bool>,
        tts: Field<bool>,
        mention_everyone: Field<bool>,
        content: Field<Str>,
        timestamp: Field<When>,
        edited_timestamp: Field<When>,
        mentions: Field<Vec<User>>,
        mention_roles: Field<Vec<Id>>,
        mention_channels: Field<Vec<ChannelMention>>,
        users: Field<Vec<User>>,
        embeds: Field<Vec<Embed>>,
        poll: Field<Poll>,
        attachments: Field<Vec<Attachment>>,
        stickers: Field<Vec<MessageSticker>>,
        reactions: Field<Vec<Reaction>>,
        message_reference: Field<MessageReference>,
        referenced_message: Field<Box<Message>>,
        message_snapshots: Field<Vec<MessageSnapshot>>,
        call: Field<MessageCall>,
        thread: Field<Channel>,
        /// `SENDING`, `FAILED`, ... of a message made here; the server never sends it.
        state: Field<Str>,
        nonce: Field<Str>,
        #[serde(rename = "_allowedMentions")]
        allowed_mentions: Field<AllowedMentions>,
        #[serde(rename = "_favoriteMemeId")]
        favorite_meme_id: Field<Str>,
        #[serde(rename = "_pollRequest")]
        poll_request: Field<PollRequest>,
        relay: Field<RelayMark>,
    }
}
