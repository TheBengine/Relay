// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/VoicePermissionUtils.ts, without stages, which Relay does not have.

use crate::{channels, permission};
use base::perm::Permissions;
use base::wire::VoiceState;
use base::Id;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VoiceChannelPermissions {
    pub can_speak: bool,
    pub can_stream: bool,
    pub can_use_video: bool,
    pub can_connect: bool,
    pub can_priority_speaker: bool,
    pub can_use_vad: bool,
}

/// `None` outside communities, where everything is allowed.
pub fn get_voice_channel_permissions(channel: Option<Id>) -> Option<VoiceChannelPermissions> {
    let permissions = permission().get_channel_permissions(channel?)?;
    let has = |asked: Permissions| permissions.has(asked);
    Some(VoiceChannelPermissions {
        can_speak: has(Permissions::SPEAK),
        can_stream: has(Permissions::STREAM),
        can_use_video: has(Permissions::STREAM),
        can_connect: has(Permissions::CONNECT),
        can_priority_speaker: has(Permissions::PRIORITY_SPEAKER),
        can_use_vad: has(Permissions::USE_VAD),
    })
}

fn get_guild_voice_channel_permissions(guild: Option<Id>, channel: Option<Id>) -> Option<VoiceChannelPermissions> {
    let known = channels().get_channel(channel?)?;
    let of = known.guild_id?;
    if guild.is_some_and(|guild| guild != of) {
        return None;
    }
    get_voice_channel_permissions(channel)
}

pub fn is_voice_speak_permission_denied(guild: Option<Id>, channel: Option<Id>) -> bool {
    get_guild_voice_channel_permissions(guild, channel).is_some_and(|permissions| !permissions.can_speak)
}

pub fn is_voice_activity_permission_denied(guild: Option<Id>, channel: Option<Id>) -> bool {
    get_guild_voice_channel_permissions(guild, channel).is_some_and(|permissions| !permissions.can_use_vad)
}

/// Not allowed to talk, whoever decided it.
pub fn is_voice_permission_mute_active(state: Option<&VoiceState>, guild: Option<Id>, channel: Option<Id>) -> bool {
    state.is_some_and(|state| state.suppress.or(false)) || is_voice_speak_permission_denied(guild, channel)
}

pub fn is_voice_server_mute_active(state: Option<&VoiceState>, guild: Option<Id>, channel: Option<Id>) -> bool {
    state.is_some_and(|state| state.mute.or(false)) || is_voice_permission_mute_active(state, guild, channel)
}

pub fn is_participant_voice_permission_muted(state: Option<&VoiceState>, guild: Option<Id>, channel: Option<Id>, is_current_user: bool) -> bool {
    state.is_some_and(|state| state.suppress.or(false)) || (is_current_user && is_voice_speak_permission_denied(guild, channel))
}
