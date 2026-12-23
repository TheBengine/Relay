// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMatureMedia.ts. The rules of single countries need Fluxer's place
// finder, which Relay does not have.

use base::constants::channel_constants::channel_types;
use base::constants::user_constants::{relationship_types, sensitive_media_filter_level};
use base::Id;
use state::guild::guild_mature_content_agree::MatureContentGateReason;
use state::messaging::content_warning_utils::get_effective_channel_mature_content;
use state::{channels, guild_mature_content_agree, guilds, relationships, user_settings};
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct MatureMedia {
    pub should_blur: bool,
    pub should_block: bool,
    pub gate_reason: MatureContentGateReason,
    pub can_reveal: bool,
    pub reveal: Callback,
}

fn filter_level(channel_id: Option<Id>) -> u32 {
    let requested = channel_id.and_then(|id| channels().get_channel(id));
    let channel = match requested.as_ref().filter(|channel| channel.is_thread()).and_then(|thread| thread.parent_id) {
        Some(parent) => channels().get_channel(parent),
        None => requested,
    };
    let Some(channel) = channel else { return sensitive_media_filter_level::SHOW };
    if channel.kind == channel_types::DM || channel.kind == channel_types::GROUP_DM {
        let recipient = channel.recipient_ids.first().filter(|_| channel.kind == channel_types::DM);
        let relationship = recipient.and_then(|id| relationships().get_relationship(*id));
        let is_friend = relationship.is_some_and(|relationship| relationship.kind == relationship_types::FRIEND);
        return if is_friend {
            user_settings().sensitive_content_friend_dm_filter()
        } else {
            user_settings().sensitive_content_non_friend_dm_filter()
        };
    }
    let Some(guild_id) = channel.guild_id else { return sensitive_media_filter_level::SHOW };
    if get_effective_channel_mature_content(&channel, guilds().get_guild(guild_id).as_deref()) {
        return sensitive_media_filter_level::SHOW;
    }
    user_settings().sensitive_content_guild_filter()
}

fn is_effective_mature_media(mature: bool, channel_id: Option<Id>) -> bool {
    mature || channel_id.is_some_and(|id| guild_mature_content_agree().get_resolved_context(Some(id), None).effective_mature_content)
}

pub fn is_sensitive_media_hidden(mature: bool, channel_id: Option<Id>) -> bool {
    is_effective_mature_media(mature, channel_id) && filter_level(channel_id) != sensitive_media_filter_level::SHOW
}

pub fn is_sensitive_media_blocked(mature: bool, channel_id: Option<Id>) -> bool {
    is_effective_mature_media(mature, channel_id) && filter_level(channel_id) == sensitive_media_filter_level::BLOCK
}

pub fn use_mature_media(mature: bool, channel_id: Option<Id>) -> MatureMedia {
    let revealed = use_state(|| false);
    let effective = is_effective_mature_media(mature, channel_id);
    let gate_reason = match channel_id.filter(|_| effective) {
        Some(id) => guild_mature_content_agree().get_gate_reason(Some(id), None),
        None => MatureContentGateReason::None,
    };
    let level = filter_level(channel_id);
    let is_filter_blur = effective && level == sensitive_media_filter_level::BLUR;
    let is_gate_blur = effective && gate_reason == MatureContentGateReason::MatureContentCheckRequired;
    let can_reveal = is_filter_blur && !is_gate_blur;
    use_effect((channel_id, gate_reason as u8, mature, level), move || revealed.set(false));
    MatureMedia {
        should_blur: (is_gate_blur || is_filter_blur) && !(can_reveal && revealed.get()),
        should_block: effective && level == sensitive_media_filter_level::BLOCK,
        gate_reason,
        can_reveal,
        reveal: use_callback(can_reveal, move |()| {
            if can_reveal {
                revealed.set(true);
            }
        }),
    }
}
