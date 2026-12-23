// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/devtools/commands/VoiceStateCommands.tsx

// Without asking the browser for the microphone: Relay's engine has it.

use crate::engine::connection::connection;
use crate::engine::local_audio::{effective_audio, sync_local_voice_state_with_server, VoiceStatePartial};
use crate::engine::media_engine::{media_engine, ConnectOptions};
use crate::engine::voice_channel_connector::send;
use base::wire::VoiceState;
use base::{Id, Str};
use host::gateway::VoiceStateUpdate;
use rx::untracked;
use ::state::notification::sound_commands::{play_sound};
use ::state::notification::sound_utils::SoundType;
use ::state::voice::voice_permission_utils::is_voice_permission_mute_active;
use ::state::{local_voice_state, voice_states};
use std::rc::Rc;

pub fn toggle_self_deaf() {
    let local = local_voice_state();
    local.toggle_self_deaf();
    play_sound(if untracked(|| local.get_self_deaf()) { SoundType::Deaf } else { SoundType::Undeaf }, false);
}

pub fn toggle_self_mute() {
    let local = local_voice_state();
    let kept_muted = untracked(|| {
        let call = connection().state();
        let state = call.connection.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
        (local.get_self_mute() || local.get_self_deaf()) && is_voice_permission_mute_active(state.as_deref(), call.guild, call.channel)
    });
    if kept_muted {
        sync_local_voice_state_with_server(VoiceStatePartial { self_mute: Some(true), ..Default::default() });
        return;
    }
    local.toggle_self_mute();
    play_sound(if untracked(|| local.get_self_mute()) { SoundType::Mute } else { SoundType::Unmute }, false);
}

/// Another device of this person, or this one.
fn state_of(id: &Str) -> Option<Rc<VoiceState>> {
    untracked(|| voice_states().get_voice_state_by_connection_id(id))
}
fn is_this(id: &Str) -> bool {
    untracked(|| connection().connection_id()).as_ref() == Some(id)
}

fn tell(id: &Str, change: impl Fn(&mut VoiceStateUpdate)) {
    let Some(state) = state_of(id) else { return };
    let mut update = VoiceStateUpdate {
        guild_id: state.guild_id.cloned().filter(|guild| *guild != Id::ME),
        channel_id: state.channel_id.cloned(),
        self_mute: state.self_mute.or(false),
        self_deaf: state.self_deaf.or(false),
        self_video: state.self_video.or(false),
        self_stream: state.self_stream.or(false),
        viewer_stream_keys: None,
        connection_id: Some(id.clone()),
        p2p: None,
    };
    change(&mut update);
    send(&update);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SelfMicrophoneState {
    pub muted: bool,
    pub locked: bool,
}

/// Followed while drawing.
pub fn get_self_microphone_state(id: Option<&Str>) -> SelfMicrophoneState {
    let own = connection().connection_id();
    if id.is_none() || id == own.as_ref() {
        let state = own.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
        return SelfMicrophoneState { muted: effective_audio().mute, locked: state.is_some_and(|state| is_locked(&state)) };
    }
    match id.and_then(|id| voice_states().get_voice_state_by_connection_id(id)) {
        Some(state) => {
            let locked = is_locked(&state);
            SelfMicrophoneState { muted: locked || state.self_mute.or(false) || state.self_deaf.or(false), locked }
        }
        None => SelfMicrophoneState { muted: false, locked: true },
    }
}
fn is_locked(state: &VoiceState) -> bool {
    state.mute.or(false)
        || state.deaf.or(false)
        || is_voice_permission_mute_active(Some(state), state.guild_id.cloned(), state.channel_id.cloned())
}

pub fn toggle_self_mute_for_connection(id: &Str) {
    if is_this(id) {
        toggle_self_mute();
        return;
    }
    let Some(state) = state_of(id) else { return };
    let muted = !state.self_mute.or(false);
    tell(id, |update| update.self_mute = muted);
    play_sound(if muted { SoundType::Mute } else { SoundType::Unmute }, false);
}
pub fn toggle_self_deafen_for_connection(id: &Str) {
    let Some(state) = state_of(id) else { return };
    let deafened = !state.self_deaf.or(false);
    tell(id, |update| update.self_deaf = deafened);
    play_sound(if deafened { SoundType::Deaf } else { SoundType::Undeaf }, false);
}
pub fn turn_off_camera_for_connection(id: &Str) {
    tell(id, |update| update.self_video = false);
}
pub fn turn_off_stream_for_connection(id: &Str) {
    tell(id, |update| update.self_stream = false);
}
pub fn bulk_mute_connections(ids: &[Str], mute: bool) {
    for id in ids {
        if is_this(id) {
            local_voice_state().update_self_mute(mute);
        } else {
            tell(id, |update| update.self_mute = mute);
        }
    }
}
pub fn bulk_deafen_connections(ids: &[Str], deafen: bool) {
    ids.iter().for_each(|id| tell(id, |update| update.self_deaf = deafen));
}
pub fn bulk_turn_off_cameras(ids: &[Str]) {
    ids.iter().for_each(|id| tell(id, |update| update.self_video = false));
}
pub fn bulk_disconnect(ids: &[Str]) {
    for id in ids {
        tell(id, |update| {
            update.channel_id = None;
            update.self_mute = true;
            update.self_deaf = true;
            update.self_video = false;
            update.self_stream = false;
        });
    }
}
pub fn bulk_move_connections(ids: &[Str], target: Id) {
    for id in ids {
        if is_this(id) {
            let guild = state_of(id).and_then(|state| state.guild_id.cloned());
            media_engine().connect_to_voice_channel(guild, target, ConnectOptions::default());
        } else {
            tell(id, |update| update.channel_id = Some(target));
        }
    }
}
