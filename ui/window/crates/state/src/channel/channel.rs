// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/models/Channel.ts

use crate::user::user_pinned_dm::user_pinned_dm;
use crate::users;
use base::constants::channel_constants::channel_types;
use base::constants::{limit_constants::VOICE_CHANNEL_CONNECTION_LIMIT_DEFAULT, thread_constants};
use base::wire::{self, Field, Overwrite, When};
use base::{Id, Str};
use std::collections::BTreeMap;
use std::rc::Rc;

/// What only threads, forums and media channels have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThreadFields {
    pub flags: Option<u32>,
    pub thread_metadata: Option<wire::ThreadMetadata>,
    pub applied_tags: Option<Vec<Id>>,
    pub message_count: Option<u32>,
    pub total_message_sent: Option<u32>,
    pub member_count: Option<u32>,
    pub default_auto_archive_duration: Option<u32>,
    pub default_thread_rate_limit_per_user: Option<u32>,
    pub available_tags: Option<Vec<wire::ForumTag>>,
    pub default_reaction_emoji: Option<wire::DefaultReactionEmoji>,
    pub default_sort_order: Option<u32>,
    pub default_forum_layout: Option<u32>,
    pub default_tag_setting: Option<Str>,
}

/// A channel, direct message, thread or forum post.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub id: Id,
    pub guild_id: Option<Id>,
    pub name: Option<Str>,
    pub topic: Option<Str>,
    pub url: Option<Str>,
    pub icon: Option<Str>,
    pub owner_id: Option<Id>,
    /// `channel_types`
    pub kind: u32,
    pub position: Option<i32>,
    pub parent_id: Option<Id>,
    pub bitrate: Option<u32>,
    pub user_limit: Option<u32>,
    pub voice_connection_limit: Option<u32>,
    pub rtc_region: Option<Str>,
    pub rtc_p2p: bool,
    pub last_message_id: Option<Id>,
    pub last_pin_timestamp: Option<f64>,
    /// At most one for each role or person.
    pub permission_overwrites: Rc<[Overwrite]>,
    pub recipient_ids: Rc<[Id]>,
    pub nsfw: bool,
    pub nsfw_override: Option<bool>,
    pub content_warning_level: u32,
    pub content_warning_text: Option<Str>,
    pub rate_limit_per_user: u32,
    pub nicks: Rc<BTreeMap<Id, Str>>,
    pub thread_fields: Rc<ThreadFields>,
}

fn default_voice_connection_limit(kind: u32) -> Option<u32> {
    match kind {
        channel_types::GUILD_VOICE => Some(VOICE_CHANNEL_CONNECTION_LIMIT_DEFAULT),
        channel_types::GUILD_STAGE_VOICE => Some(1),
        _ => None,
    }
}

fn is_private(kind: u32) -> bool {
    matches!(kind, channel_types::DM | channel_types::GROUP_DM | channel_types::DM_PERSONAL_NOTES)
}

impl Channel {
    /// Makes the people of a direct message known to [`users`].
    pub fn new(channel: &wire::Channel) -> Self {
        let kind = channel.r#type.or(0);
        let name = channel.name.cloned();
        if let Some(name) = &name {
            crate::theme::script_font_loader::note_text(name);
        }
        let recipients = channel.recipients.value();
        let people = matches!(kind, channel_types::DM | channel_types::GROUP_DM).then_some(recipients).flatten();
        if let Some(people) = people {
            users().cache_users(people);
        }
        let ids = |people: &Vec<wire::User>| people.iter().map(|user| user.id).collect();
        let recipient_ids = match kind {
            channel_types::DM_PERSONAL_NOTES => recipients.map_or_else(|| Rc::from([channel.id]), ids),
            _ => people.map(ids).unwrap_or_default(),
        };
        let mut overwrites: Vec<Overwrite> = Vec::new();
        if let (false, Some(given)) = (is_private(kind), channel.permission_overwrites.value()) {
            for overwrite in given {
                match overwrites.iter_mut().find(|known| known.id == overwrite.id) {
                    Some(known) => *known = *overwrite,
                    None => overwrites.push(*overwrite),
                }
            }
        }
        Self {
            id: channel.id,
            guild_id: channel.guild_id.cloned(),
            name,
            topic: channel.topic.cloned(),
            url: channel.url.cloned(),
            icon: channel.icon.cloned(),
            owner_id: channel.owner_id.cloned(),
            kind,
            position: channel.position.cloned(),
            parent_id: channel.parent_id.cloned(),
            bitrate: channel.bitrate.cloned(),
            user_limit: channel.user_limit.cloned(),
            voice_connection_limit: channel.voice_connection_limit.cloned().or(default_voice_connection_limit(kind)),
            rtc_region: channel.rtc_region.cloned(),
            rtc_p2p: channel.rtc_p2p.or(false),
            last_message_id: channel.last_message_id.cloned(),
            last_pin_timestamp: channel.last_pin_timestamp.value().map(|at| at.ms()),
            permission_overwrites: overwrites.into(),
            recipient_ids,
            nsfw: channel.nsfw.or(false),
            nsfw_override: channel.nsfw_override.cloned(),
            content_warning_level: channel.content_warning_level.or(0),
            content_warning_text: channel.content_warning_text.cloned(),
            rate_limit_per_user: channel.rate_limit_per_user.or(0),
            nicks: Rc::new(channel.nicks.cloned().unwrap_or_default()),
            thread_fields: Rc::new(ThreadFields {
                flags: channel.flags.cloned(),
                thread_metadata: channel.thread_metadata.cloned(),
                applied_tags: channel.applied_tags.cloned(),
                message_count: channel.message_count.cloned(),
                total_message_sent: channel.total_message_sent.cloned(),
                member_count: channel.member_count.cloned(),
                default_auto_archive_duration: channel.default_auto_archive_duration.cloned(),
                default_thread_rate_limit_per_user: channel.default_thread_rate_limit_per_user.cloned(),
                available_tags: channel.available_tags.cloned(),
                default_reaction_emoji: channel.default_reaction_emoji.cloned(),
                default_sort_order: channel.default_sort_order.cloned(),
                default_forum_layout: channel.default_forum_layout.cloned(),
                default_tag_setting: channel.default_tag_setting.cloned(),
            }),
        }
    }

    pub fn with_updates(&self, updates: &wire::Channel) -> Self {
        let was = self.to_wire();
        let kind = updates.r#type.or(self.kind);
        // `??` of the source: an explicit `null` keeps the old value too.
        fn or<T: Clone>(new: &Field<T>, old: Field<T>) -> Field<T> {
            new.cloned().map_or(old, Field::Is)
        }
        // `!== undefined`: an explicit `null` clears.
        fn over<T: Clone>(new: &Field<T>, old: Field<T>) -> Field<T> {
            if new.is_present() {
                new.clone()
            } else {
                old
            }
        }
        let notes = channel_types::DM_PERSONAL_NOTES;
        let is_dm = self.is_dm() || self.is_group_dm();
        let recipients = if kind == notes || is_dm {
            match updates.recipients.value() {
                Some(given) => {
                    users().cache_users(given);
                    given.clone()
                }
                None if is_dm && kind != notes => was.recipients.cloned().unwrap_or_default(),
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        Self::new(&wire::Channel {
            id: self.id,
            guild_id: or(&updates.guild_id, was.guild_id),
            name: over(&updates.name, was.name),
            topic: over(&updates.topic, was.topic),
            url: over(&updates.url, was.url),
            icon: over(&updates.icon, was.icon),
            owner_id: over(&updates.owner_id, was.owner_id),
            r#type: Field::Is(kind),
            position: or(&updates.position, was.position),
            parent_id: over(&updates.parent_id, was.parent_id),
            bitrate: over(&updates.bitrate, was.bitrate),
            user_limit: over(&updates.user_limit, was.user_limit),
            voice_connection_limit: over(&updates.voice_connection_limit, was.voice_connection_limit),
            rtc_region: over(&updates.rtc_region, was.rtc_region),
            rtc_p2p: or(&updates.rtc_p2p, was.rtc_p2p),
            last_message_id: over(&updates.last_message_id, was.last_message_id),
            last_pin_timestamp: or(&updates.last_pin_timestamp, was.last_pin_timestamp),
            permission_overwrites: if self.is_private() {
                Field::Absent
            } else {
                or(&updates.permission_overwrites, was.permission_overwrites)
            },
            recipients: if recipients.is_empty() { Field::Absent } else { Field::Is(recipients) },
            nsfw: or(&updates.nsfw, was.nsfw),
            nsfw_override: over(&updates.nsfw_override, was.nsfw_override),
            content_warning_level: over(&updates.content_warning_level, was.content_warning_level),
            content_warning_text: over(&updates.content_warning_text, was.content_warning_text),
            rate_limit_per_user: or(&updates.rate_limit_per_user, was.rate_limit_per_user),
            nicks: or(&updates.nicks, was.nicks),
            flags: over(&updates.flags, was.flags),
            thread_metadata: over(&updates.thread_metadata, was.thread_metadata),
            applied_tags: over(&updates.applied_tags, was.applied_tags),
            message_count: over(&updates.message_count, was.message_count),
            total_message_sent: over(&updates.total_message_sent, was.total_message_sent),
            member_count: over(&updates.member_count, was.member_count),
            default_auto_archive_duration: over(&updates.default_auto_archive_duration, was.default_auto_archive_duration),
            default_thread_rate_limit_per_user: over(
                &updates.default_thread_rate_limit_per_user,
                was.default_thread_rate_limit_per_user,
            ),
            available_tags: over(&updates.available_tags, was.available_tags),
            default_reaction_emoji: over(&updates.default_reaction_emoji, was.default_reaction_emoji),
            default_sort_order: over(&updates.default_sort_order, was.default_sort_order),
            default_forum_layout: over(&updates.default_forum_layout, was.default_forum_layout),
            default_tag_setting: over(&updates.default_tag_setting, was.default_tag_setting),
            ..Default::default()
        })
    }

    /// Equal but for `nicks`, which the source does not compare.
    pub fn equals(&self, other: &Self) -> bool {
        *self == Self { nicks: self.nicks.clone(), ..other.clone() }
    }

    /// `toJSON` of the source.
    pub fn to_wire(&self) -> wire::Channel {
        fn known<T>(value: Option<T>) -> Field<T> {
            value.map_or(Field::Absent, Field::Is)
        }
        let thread = &self.thread_fields;
        let people = || self.recipient_ids.iter().filter_map(|id| Some(users().get_user(*id)?.to_wire())).collect();
        wire::Channel {
            id: self.id,
            guild_id: known(self.guild_id),
            name: known(self.name.clone()),
            topic: self.topic.clone().into(),
            url: self.url.clone().into(),
            icon: self.icon.clone().into(),
            owner_id: self.owner_id.into(),
            r#type: Field::Is(self.kind),
            position: known(self.position),
            parent_id: self.parent_id.into(),
            bitrate: self.bitrate.into(),
            user_limit: self.user_limit.into(),
            voice_connection_limit: self.voice_connection_limit.into(),
            rtc_region: self.rtc_region.clone().into(),
            rtc_p2p: Field::Is(self.rtc_p2p),
            last_message_id: self.last_message_id.into(),
            last_pin_timestamp: known(self.last_pin_timestamp.map(When::from_ms)),
            permission_overwrites: Field::Is(self.permission_overwrites.to_vec()),
            recipients: if self.is_dm() || self.is_group_dm() { Field::Is(people()) } else { Field::Absent },
            nsfw: Field::Is(self.nsfw),
            nsfw_override: self.nsfw_override.into(),
            content_warning_level: Field::Is(self.content_warning_level),
            content_warning_text: self.content_warning_text.clone().into(),
            rate_limit_per_user: Field::Is(self.rate_limit_per_user),
            nicks: Field::Is((*self.nicks).clone()),
            flags: known(thread.flags),
            thread_metadata: known(thread.thread_metadata.clone()),
            applied_tags: known(thread.applied_tags.clone()),
            message_count: known(thread.message_count),
            total_message_sent: known(thread.total_message_sent),
            member_count: known(thread.member_count),
            default_auto_archive_duration: known(thread.default_auto_archive_duration),
            default_thread_rate_limit_per_user: known(thread.default_thread_rate_limit_per_user),
            available_tags: known(thread.available_tags.clone()),
            default_reaction_emoji: known(thread.default_reaction_emoji.clone()),
            default_sort_order: known(thread.default_sort_order),
            default_forum_layout: known(thread.default_forum_layout),
            default_tag_setting: known(thread.default_tag_setting.clone()),
            ..Default::default()
        }
    }

    pub fn overwrite(&self, id: Id) -> Option<&Overwrite> {
        self.permission_overwrites.iter().find(|overwrite| overwrite.id == id)
    }

    pub fn is_pinned(&self) -> bool {
        user_pinned_dm().pinned_dms().contains(&self.id)
    }
    pub fn is_private(&self) -> bool {
        is_private(self.kind)
    }
    pub fn is_dm(&self) -> bool {
        self.kind == channel_types::DM
    }
    pub fn is_group_dm(&self) -> bool {
        self.kind == channel_types::GROUP_DM
    }
    pub fn is_personal_notes(&self) -> bool {
        self.kind == channel_types::DM_PERSONAL_NOTES
    }
    pub fn is_guild_category(&self) -> bool {
        self.kind == channel_types::GUILD_CATEGORY
    }
    pub fn is_voice(&self) -> bool {
        self.kind == channel_types::GUILD_VOICE
    }
    pub fn is_stage(&self) -> bool {
        self.kind == channel_types::GUILD_STAGE_VOICE
    }
    /// A voice channel or a stage.
    pub fn is_voice_like(&self) -> bool {
        self.is_voice() || self.is_stage()
    }
    pub fn is_mature(&self) -> bool {
        self.nsfw
    }
    pub fn is_thread(&self) -> bool {
        thread_constants::THREAD_CHANNEL_TYPES.contains(&self.kind)
    }
    pub fn is_private_thread(&self) -> bool {
        self.kind == channel_types::PRIVATE_THREAD
    }
    /// A forum or media channel.
    pub fn is_thread_only(&self) -> bool {
        thread_constants::THREAD_ONLY_CHANNEL_TYPES.contains(&self.kind)
    }

    pub fn flags(&self) -> u32 {
        self.thread_fields.flags.unwrap_or(0)
    }
    pub fn thread_metadata(&self) -> Option<&wire::ThreadMetadata> {
        self.thread_fields.thread_metadata.as_ref()
    }
    pub fn is_archived(&self) -> bool {
        self.thread_metadata().is_some_and(|thread| thread.archived)
    }
    pub fn is_locked(&self) -> bool {
        self.thread_metadata().is_some_and(|thread| thread.locked)
    }
    /// Relay does not count a thread's messages; no number beats a wrong 0.
    pub fn has_message_count(&self) -> bool {
        self.thread_fields.message_count.is_some()
    }
    pub fn message_count(&self) -> u32 {
        self.thread_fields.message_count.unwrap_or(0)
    }
    pub fn total_message_sent(&self) -> u32 {
        self.thread_fields.total_message_sent.unwrap_or(0)
    }
    pub fn member_count(&self) -> u32 {
        self.thread_fields.member_count.unwrap_or(0)
    }
    pub fn applied_tags(&self) -> &[Id] {
        self.thread_fields.applied_tags.as_deref().unwrap_or_default()
    }
    pub fn available_tags(&self) -> &[wire::ForumTag] {
        self.thread_fields.available_tags.as_deref().unwrap_or_default()
    }
    pub fn default_auto_archive_duration(&self) -> Option<u32> {
        self.thread_fields.default_auto_archive_duration
    }
    pub fn default_thread_rate_limit_per_user(&self) -> u32 {
        self.thread_fields.default_thread_rate_limit_per_user.unwrap_or(0)
    }

    /// The other person of a direct message.
    pub fn recipient_id(&self) -> Option<Id> {
        self.recipient_ids.first().copied().filter(|_| self.is_dm())
    }

    pub fn created_at(&self) -> f64 {
        self.id.timestamp()
    }
}
