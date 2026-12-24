// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/VoiceChannelConnector.ts

// Without the question about other devices of the same person in the channel, and without calls from window to window.

use super::connection::connection;
use base::{Id, Str};
use host::gateway::VoiceStateUpdate;
use rx::untracked;
use ::state::{channels, input_keybind, local_voice_state, users, voice_states};
use ::state::voice::voice_permission_utils::is_voice_speak_permission_denied;

pub fn send(update: &VoiceStateUpdate) -> bool {
    host::gateway::connection().update_voice_state(update)
}

pub fn send_voice_state_disconnect(guild: Option<Id>, connection: Option<&Str>) {
    // Relay's own microphone switch follows a message without a connection, so it says what is true.
    let local = |switch: bool| connection.is_some() || switch;
    let (mute, deaf) = untracked(|| (local_voice_state().get_self_mute(), local_voice_state().get_self_deaf()));
    send(&VoiceStateUpdate {
        guild_id: guild,
        channel_id: None,
        self_mute: local(mute),
        self_deaf: local(deaf),
        self_video: false,
        self_stream: false,
        viewer_stream_keys: Some(Vec::new()),
        connection_id: connection.cloned(),
        p2p: None,
    });
}

pub fn send_voice_state_connect(guild: Option<Id>, channel: Id, viewer_stream_keys: Vec<Str>) {
    let local = local_voice_state();
    let update = untracked(|| {
        let keys = input_keybind();
        let silent = (keys.is_push_to_talk_effective() && !keys.push_to_talk_held())
            || (keys.is_push_to_mute_effective() && keys.push_to_mute_held());
        VoiceStateUpdate {
            guild_id: guild,
            channel_id: Some(channel),
            self_mute: local.get_self_mute() || silent || is_voice_speak_permission_denied(guild, Some(channel)),
            self_deaf: local.get_self_deaf(),
            self_video: false,
            self_stream: false,
            viewer_stream_keys: Some(viewer_stream_keys),
            connection_id: connection().connection_id(),
            p2p: None,
        }
    });
    send(&update);
}

/// `false`: the channel is full. Another connection of the own account in a community counts too.
pub fn is_channel_limit_allowed(guild: Option<Id>, channel: Id) -> bool {
    untracked(|| {
        let Some(limit) = channels().get_channel(channel).and_then(|channel| channel.user_limit).filter(|limit| *limit > 0) else {
            return true;
        };
        let own_connection = connection().connection_id();
        let me = users().current_user_id();
        let there = voice_states()
            .get_all_voice_states_in_channel(guild, channel)
            .iter()
            .filter(|state| state.connection_id.cloned() != own_connection || own_connection.is_none())
            .filter(|state| guild.is_some() || Some(state.user_id) != me)
            .count();
        there < limit as usize
    })
}
