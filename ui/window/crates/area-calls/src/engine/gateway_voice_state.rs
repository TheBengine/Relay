// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/engine/MediaEngineFacade.ts (handleGatewayVoiceStateUpdate)

use super::connection::{connection, Place};
use super::gateway_writes::{gateway_writes, GatewayVoiceState};
use super::local_audio::{is_push_to_talk_active, reconcile_local_audio_state};
use super::media_engine::{media_engine, migrate_pinned_screen_share_identity, replace_viewer_stream_connection_id, sync_viewer_stream_keys};
use super::own_media::{set_camera_enabled, stop_screen_share};
use super::stream_keys::{get_stream_key, normalize_stream_guild, parse_stream_key};
use super::stream_watch::stream_watch;
use base::wire::{Field, VoiceState};
use base::{Id, Str};
use rx::untracked;
use ::state::voice::local_voice_state::LocalVoiceStateSeed;
use ::state::notification::sound_commands::{play_sound};
use ::state::notification::sound_utils::SoundType;
use ::state::voice::voice_permission_utils::{is_voice_server_mute_active, is_voice_speak_permission_denied};
use ::state::voice::voice_states::normalize_viewer_stream_keys;
use ::state::{input_keybind, local_voice_state, users, voice_states};

fn keys_of(state: Option<&VoiceState>) -> Vec<Str> {
    state.and_then(|state| state.viewer_stream_keys.value()).map(|keys| normalize_viewer_stream_keys(keys)).unwrap_or_default()
}

pub fn handle_gateway_voice_state_update(guild: Option<Id>, state: &VoiceState) {
    let guild = guild.or(state.guild_id.cloned());
    let me = untracked(|| users().current_user_id());
    let id = state.connection_id.cloned();
    let is_local = me == Some(state.user_id) && id.is_some() && id == untracked(|| connection().connection_id());
    let store = voice_states();
    if id.as_ref().is_some_and(|id| store.is_connection_ignored(id)) {
        store.handle_gateway_voice_state_update(guild, state);
        if is_local {
            media_engine().handle_current_local_removal(state);
        }
        return;
    }
    let previous = id.as_ref().and_then(|id| untracked(|| store.get_voice_state_by_connection_id(id)));
    if is_local {
        handle_own(guild, state, previous.as_deref());
    } else {
        handle_other(guild, state, previous.as_deref());
    }
}

fn handle_other(guild: Option<Id>, state: &VoiceState, previous: Option<&VoiceState>) {
    let Some(id) = state.connection_id.value() else {
        voice_states().handle_gateway_voice_state_update(guild, state);
        return;
    };
    migrate_watched_remote_stream_connection(guild, state, id);
    voice_states().handle_gateway_voice_state_update(guild, state);
    let channel = state.channel_id.cloned();
    if channel.is_some() && untracked(|| connection().connected()) {
        let (old, new) = (keys_of(previous), keys_of(Some(state)));
        if old != new {
            play_spectator_sounds(&old, &new);
        }
    }
    let previous_guild = normalize_stream_guild(previous.and_then(|state| state.guild_id.cloned()));
    let next_guild = normalize_stream_guild(guild);
    let previous_channel = previous.and_then(|state| state.channel_id.cloned());
    let left = previous_channel.is_some() && (previous_channel != channel || previous_guild != next_guild);
    let ended = state.self_stream.cloned() == Some(false);
    let (stream_guild, stream_channel) = if left { (previous_guild, previous_channel) } else { (next_guild, channel) };
    if stream_channel.is_some() && (ended || left) {
        let key = get_stream_key(stream_guild, stream_channel, id);
        if ended {
            stream_watch().defer_stop(&key, stream_guild, stream_channel);
        } else {
            stream_watch().stop(&key, stream_guild, stream_channel);
        }
    }
}

fn handle_own(guild: Option<Id>, state: &VoiceState, previous: Option<&VoiceState>) {
    let local = local_voice_state();
    let engine = media_engine();
    let writes = gateway_writes();
    let channel = state.channel_id.cloned();
    let Some(id) = state.connection_id.cloned() else { return };
    let (had_video, had_stream) = untracked(|| (local.get_self_video(), local.get_self_stream()));
    let audio_of = |state: &VoiceState| {
        let place = (state.guild_id.cloned().or(guild), state.channel_id.cloned());
        let server_mute = untracked(|| is_voice_server_mute_active(Some(state), place.0, place.1));
        (server_mute, state.deaf.or(false), state.self_mute.or(false), state.self_deaf.or(false))
    };
    let previous_audio = previous.map(audio_of);
    let told = channel.map(|channel| GatewayVoiceState {
        guild,
        channel: Some(channel),
        self_mute: state.self_mute.or(false),
        self_deaf: state.self_deaf.or(false),
        self_video: state.self_video.or(false),
        self_stream: state.self_stream.or(false),
    });
    let apply = told.as_ref().is_none_or(|told| writes.should_apply_echo(told));
    let mut projected = state.clone();
    if !apply {
        untracked(|| {
            projected.self_mute = Field::from(Some(local.get_self_mute()));
            projected.self_deaf = Field::from(Some(local.get_self_deaf()));
            projected.self_video = Field::from(Some(local.get_self_video()));
            projected.self_stream = Field::from(Some(local.get_self_stream()));
            projected.viewer_stream_keys = Field::from(Some(local.get_viewer_stream_keys()));
        });
    }
    voice_states().handle_gateway_voice_state_update(guild, &projected);
    if engine.handle_current_local_removal(state) {
        return;
    }
    if channel.is_some() && apply {
        let keep_mute = untracked(|| {
            is_push_to_talk_active() || input_keybind().is_push_to_mute_effective() || is_voice_speak_permission_denied(guild, channel)
        });
        let keys = keys_of(Some(state));
        local.sync_connection_state(
            &id,
            &LocalVoiceStateSeed {
                self_mute: state.self_mute.cloned().filter(|_| !keep_mute),
                self_deaf: state.self_deaf.cloned(),
                self_video: state.self_video.cloned(),
                self_stream: state.self_stream.cloned(),
                viewer_stream_keys: Some(keys.clone()),
                ..Default::default()
            },
        );
        stream_watch().replace(&keys, false);
    }
    writes.apply_echo(told);
    let call = untracked(|| connection().state());
    if let Some(channel) = channel {
        engine.cancel_pending_server_disconnect_of(&id);
        if call.connected && !call.connecting && call.channel != Some(channel) {
            engine.disconnect_for_channel_move(true);
            connection().recover_connection_expectation(Place { guild, channel });
            return;
        }
        if !call.connected && !call.connecting && call.guild.is_none() && call.channel.is_none() {
            connection().recover_connection_expectation(Place { guild, channel });
        }
        if previous_audio.is_some_and(|previous| previous != audio_of(state)) {
            reconcile_local_audio_state();
        }
    }
    if apply && had_video && state.self_video.cloned() == Some(false) && host::relay::is_connected() {
        view::spawn(async {
            let _ = set_camera_enabled(false, None, false).await;
        });
    }
    if apply && had_stream && state.self_stream.cloned() == Some(false) && host::relay::is_connected() {
        view::spawn(async {
            let _ = stop_screen_share(false, true).await;
        });
    }
    if channel.is_none() && call.connected {
        engine.schedule_deferred_server_disconnect(&id);
    }
}

fn play_spectator_sounds(old: &[Str], new: &[Str]) {
    let Some(mine) = untracked(|| connection().connection_id()) else { return };
    let (watched, sharing) = untracked(|| (local_voice_state().get_viewer_stream_keys(), local_voice_state().get_self_stream()));
    let is_mine = |key: &Str| parse_stream_key(key).is_some_and(|parsed| parsed.connection == mine);
    let is_relevant = |key: &Str| is_mine(key) || watched.contains(key);
    if new.iter().any(|key| is_relevant(key) && !old.contains(key)) {
        play_sound(SoundType::ViewerJoin, false);
    } else if old.iter().any(|key| is_relevant(key) && !new.contains(key) && (sharing || !is_mine(key))) {
        play_sound(SoundType::ViewerLeave, false);
    }
}

/// Somebody whose screen is watched comes back with another connection.
fn migrate_watched_remote_stream_connection(guild: Option<Id>, state: &VoiceState, next: &Str) {
    let Some(channel) = state.channel_id.cloned().filter(|_| state.self_stream.or(false)) else { return };
    let guild = normalize_stream_guild(guild);
    let there = untracked(|| voice_states().get_all_voice_states_in_channel(guild, channel));
    let watched = untracked(|| local_voice_state().get_viewer_stream_keys());
    let mut keys = watched.clone();
    for other in there.iter().filter(|other| other.user_id == state.user_id && other.self_stream.or(false)) {
        let Some(before) = other.connection_id.value().filter(|id| *id != next) else { continue };
        let updated = replace_viewer_stream_connection_id(&keys, guild, Some(channel), Some(before), next);
        if updated != keys {
            migrate_pinned_screen_share_identity(state.user_id, Some(before), next);
            keys = updated;
        }
    }
    if keys != watched {
        stream_watch().replace(&keys, false);
        sync_viewer_stream_keys(keys);
    }
}

/// Who is in the call of a direct message, as the call itself lists them.
pub fn handle_call_voice_states(channel: Id, states: &[VoiceState]) {
    let mine = untracked(|| connection().connection_id());
    let known = untracked(|| voice_states().get_all_voice_states_in_channel(None, channel));
    for state in known.iter() {
        let id = state.connection_id.cloned();
        if id == mine || states.iter().any(|listed| listed.connection_id.cloned() == id) {
            continue;
        }
        let mut gone = (**state).clone();
        gone.channel_id = Field::from(None);
        handle_gateway_voice_state_update(None, &gone);
    }
    for state in states {
        let id = state.connection_id.cloned();
        if id.is_none() || id == mine || state.channel_id.cloned() != Some(channel) {
            continue;
        }
        let current = known.iter().find(|known| known.connection_id.cloned() == id);
        if current.is_some_and(|current| state.version.or(0.0) <= current.version.or(0.0)) {
            continue;
        }
        handle_gateway_voice_state_update(None, state);
    }
}
