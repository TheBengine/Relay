// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{wire, Field, Member, User, When};
use crate::{Id, Permissions};
use std::collections::BTreeMap;
use view::Str;

wire! {
    /// One rule of a channel, for a role or a member.
    #[derive(Copy)]
    pub struct Overwrite {
        id: Id,
        /// 0 a role, 1 a member.
        #[serde(rename = "type")]
        r#type: u32,
        allow: Permissions,
        deny: Permissions,
    }

    pub struct MuteConfig {
        end_time: Field<When>,
        selected_time_window: Field<i64>,
    }

    pub struct ThreadMetadata {
        archived: bool,
        auto_archive_duration: u32,
        archive_timestamp: When,
        locked: bool,
        invitable: Field<bool>,
        create_timestamp: When,
    }

    pub struct ThreadMember {
        /// The thread.
        id: Field<Id>,
        user_id: Field<Id>,
        join_timestamp: When,
        flags: u32,
        muted: Field<bool>,
        mute_config: Field<MuteConfig>,
        member: Field<Member>,
    }

    pub struct ForumTag {
        id: Id,
        name: Str,
        moderated: bool,
        emoji_id: Field<Id>,
        emoji_name: Field<Str>,
    }

    pub struct DefaultReactionEmoji {
        emoji_id: Field<Id>,
        emoji_name: Field<Str>,
    }

    /// Channels, direct messages, threads and forum posts (`ChannelWire`).
    pub struct Channel {
        id: Id,
        guild_id: Field<Id>,
        name: Field<Str>,
        topic: Field<Str>,
        url: Field<Str>,
        icon: Field<Str>,
        owner_id: Field<Id>,
        #[serde(rename = "type")]
        r#type: Field<u32>,
        position: Field<i32>,
        parent_id: Field<Id>,
        bitrate: Field<u32>,
        user_limit: Field<u32>,
        voice_connection_limit: Field<u32>,
        rtc_region: Field<Str>,
        rtc_p2p: Field<bool>,
        last_message_id: Field<Id>,
        last_pin_timestamp: Field<When>,
        permission_overwrites: Field<Vec<Overwrite>>,
        recipients: Field<Vec<User>>,
        nsfw: Field<bool>,
        nsfw_override: Field<bool>,
        content_warning_level: Field<u32>,
        content_warning_text: Field<Str>,
        rate_limit_per_user: Field<u32>,
        nicks: Field<BTreeMap<Id, Str>>,
        flags: Field<u32>,
        thread_metadata: Field<ThreadMetadata>,
        applied_tags: Field<Vec<Id>>,
        message_count: Field<u32>,
        total_message_sent: Field<u32>,
        member_count: Field<u32>,
        member_ids_preview: Field<Vec<Id>>,
        default_auto_archive_duration: Field<u32>,
        default_thread_rate_limit_per_user: Field<u32>,
        available_tags: Field<Vec<ForumTag>>,
        default_reaction_emoji: Field<DefaultReactionEmoji>,
        default_sort_order: Field<u32>,
        default_forum_layout: Field<u32>,
        /// `match_some` or `match_all`.
        default_tag_setting: Field<Str>,
        /// The own membership of a thread.
        member: Field<ThreadMember>,
        newly_created: Field<bool>,
    }
}
