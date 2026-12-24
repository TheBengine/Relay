// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/MediaEngineFacade.ts (what the microphone and the ears do)
// and fluxer_app/src/features/voice/engine/v2/VoiceEngineV2AppMediaExecutionAdapter.ts

use super::connection::connection;
use super::gateway_writes::{gateway_writes, send_flags, GatewayVoiceState};
use super::own_media::invoke;
use super::stream_watch::stream_watch;
use super::voice_channel_connector::send_voice_state_connect;
use crate::relay::call_state::{relay_call_state, RelayCallPhase};
use base::Str;
use rx::untracked;
use serde_json::json;
use ::state::slots::MuteReason;
use ::state::voice::voice_permission_utils::{is_voice_server_mute_active, is_voice_speak_permission_denied};
use ::state::{input_keybind, local_voice_state, voice_states};
use std::cell::Cell;

thread_local! {
    /// What Relay's engine was told about the microphone in this call.
    static MICROPHONE_ON: Cell<Option<bool>> = const { Cell::new(None) };
}

#[derive(Clone, Debug, Default)]
pub struct VoiceStatePartial {
    pub self_mute: Option<bool>,
    pub self_deaf: Option<bool>,
    pub self_video: Option<bool>,
    pub self_stream: Option<bool>,
    pub viewer_stream_keys: Option<Vec<Str>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct EffectiveAudio {
    pub mute: bool,
    pub deaf: bool,
}

pub fn is_push_to_talk_active() -> bool {
    let keys = input_keybind();
    keys.is_push_to_talk_required() || keys.is_push_to_talk_effective()
}

fn silenced_by_key() -> bool {
    let keys = input_keybind();
    (is_push_to_talk_active() && !keys.push_to_talk_held()) || (keys.is_push_to_mute_effective() && keys.push_to_mute_held())
}

/// `getEffectiveAudioState`. Followed while drawing.
pub fn effective_audio() -> EffectiveAudio {
    let local = local_voice_state();
    let call = connection().state();
    let state = call.connection.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
    let deaf = local.get_self_deaf() || state.as_ref().is_some_and(|state| state.deaf.or(false));
    let server_mute = is_voice_server_mute_active(state.as_deref(), call.guild, call.channel);
    EffectiveAudio { deaf, mute: deaf || server_mute || local.get_self_mute() || silenced_by_key() }
}

/// Why nobody hears this person. Followed while drawing.
pub fn mute_reason() -> Option<MuteReason> {
    let call = connection().state();
    let state = call.connection.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
    let keys = input_keybind();
    if state.as_ref().is_some_and(|state| state.mute.or(false)) {
        Some(MuteReason::Guild)
    } else if is_voice_server_mute_active(state.as_deref(), call.guild, call.channel) {
        Some(MuteReason::Permission)
    } else if local_voice_state().get_self_mute() || (keys.is_push_to_mute_effective() && keys.push_to_mute_held()) {
        Some(MuteReason::SelfMuted)
    } else if is_push_to_talk_active() && !keys.push_to_talk_held() {
        Some(MuteReason::PushToTalk)
    } else {
        None
    }
}

/// `syncLocalVoiceStateWithServer`
pub fn sync_local_voice_state_with_server(partial: VoiceStatePartial) {
    let wanted = untracked(|| {
        let call = connection().state();
        let (channel, _) = (call.channel?, call.connection?);
        let local = local_voice_state();
        let self_mute = partial.self_mute.unwrap_or_else(|| local.get_self_mute() || silenced_by_key());
        Some(GatewayVoiceState {
            guild: call.guild,
            channel: Some(channel),
            self_mute: self_mute || is_voice_speak_permission_denied(call.guild, Some(channel)),
            self_deaf: partial.self_deaf.unwrap_or_else(|| local.get_self_deaf()),
            self_video: partial.self_video.unwrap_or_else(|| local.get_self_video()),
            self_stream: partial.self_stream.unwrap_or_else(|| local.get_self_stream()),
        })
    });
    let Some(wanted) = wanted else { return };
    gateway_writes().set_desired(wanted);
    if partial.viewer_stream_keys.is_some() {
        send_flags(wanted, partial.viewer_stream_keys);
    }
}

/// `reconcileLocalAudioState`: the microphone does what the buttons, keys, rights and the server say together.
pub fn reconcile_local_audio_state() {
    let call = untracked(|| connection().state());
    let Some(channel) = call.channel else { return };
    if call.connection.is_none() {
        // Relay rings or joins with what it was told first: a microphone muted since then must not begin open.
        if call.connecting && matches!(untracked(|| relay_call_state().phase()), RelayCallPhase::Ringing | RelayCallPhase::Joining) {
            send_voice_state_connect(call.guild, channel, untracked(|| stream_watch().keys()));
        }
        return;
    }
    if call.connected {
        set_microphone_enabled(!untracked(effective_audio).mute);
    }
    sync_local_voice_state_with_server(VoiceStatePartial::default());
}

fn set_microphone_enabled(enabled: bool) {
    if MICROPHONE_ON.replace(Some(enabled)) != Some(enabled) {
        invoke("call.setMicrophoneEnabled", json!({ "enabled": enabled }));
    }
}
pub fn forget_microphone() {
    MICROPHONE_ON.set(None);
}

pub fn apply_push_to_talk_hold(held: bool) {
    input_keybind().set_push_to_talk_held(held);
    if untracked(is_push_to_talk_active) {
        reconcile_local_audio_state();
    }
}
pub fn apply_push_to_mute_hold(held: bool) {
    input_keybind().set_push_to_mute_held(held);
    if untracked(|| input_keybind().is_push_to_mute_effective()) {
        reconcile_local_audio_state();
    }
}
