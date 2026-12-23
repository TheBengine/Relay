// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/hooks/useVoiceJoinEligibility.ts

use crate::engine::connection::connection;
use base::{Id, Permissions};
use ::state::{channels, guild_members, permission, users, voice_states};

/// Followed while drawing: may this account go into that channel now?
pub fn can_join_voice(guild: Option<Id>, channel: Option<Id>) -> bool {
    let Some(channel) = channel.and_then(|id| channels().get_channel(id)) else { return false };
    let me = users().current_user_id();
    let Some(guild) = guild.or(channel.guild_id) else { return true };
    let is_timed_out = me.and_then(|me| guild_members().get_member(guild, me)).is_some_and(|member| member.is_timed_out());
    if is_timed_out || !permission().can(Permissions::CONNECT, &channel) {
        return false;
    }
    let limit = channel.user_limit.unwrap_or(0);
    if limit > 0 && me.is_some() {
        let own = connection().connection_id();
        let others = voice_states().get_all_voice_states_in_channel(Some(guild), channel.id);
        let others = others.iter().filter(|state| state.connection_id.cloned() != own || own.is_none()).count();
        return others < limit as usize;
    }
    true
}
