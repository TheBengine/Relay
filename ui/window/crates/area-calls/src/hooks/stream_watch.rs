// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/useStreamWatchState.ts and commands/VoiceStreamWatchCommands.ts

use super::use_pending_voice_connection::{use_pending_voice_connection, PendingVoiceConnection};
use super::voice_join_eligibility::can_join_voice;
use crate::engine::connection::{connection, Place};
use crate::engine::stream_watch::stream_watch;
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode, PinnedSource};
use base::{Id, Permissions, Str};
use rx::untracked;
use ::state::navigation::navigation::NavigationMode;
use ::state::navigation::navigation_commands;
use ::state::notification::sound_commands::play_sound;
use ::state::notification::sound_utils::SoundType;
use ::state::permission;
use ::state::permissions::permission::On;

pub fn is_connected_to(guild: Option<Id>, channel: Option<Id>) -> bool {
    channel.is_some_and(|channel| connection().with(|call| call.place()) == Some(Place { guild, channel }))
}

/// Watches these shared screens in place of those before.
fn replace_viewer_stream_keys(keys: &[Str]) {
    let had_streams = !untracked(|| stream_watch().keys()).is_empty();
    if !stream_watch().replace(keys, true) {
        return;
    }
    match (had_streams, !keys.is_empty()) {
        (true, false) => play_sound(SoundType::ViewerLeave, false),
        (false, false) => {}
        (_, true) => play_sound(SoundType::ViewerJoin, false),
    }
}

#[derive(Clone, PartialEq)]
pub struct StreamWatchState {
    pub is_watching: bool,
    pub is_pending_join: bool,
    pub can_watch: bool,
    pub watched_stream_count: usize,
    is_connected: bool,
    stream_key: Str,
    guild: Option<Id>,
    channel: Option<Id>,
    pending: PendingVoiceConnection,
}

/// Watching the screen somebody shares; going into the call first when this window is not in it.
pub fn use_stream_watch_state(stream_key: Str, guild: Option<Id>, channel: Option<Id>) -> StreamWatchState {
    let is_connected = is_connected_to(guild, channel);
    let key = stream_key.clone();
    let pending = use_pending_voice_connection(guild, channel, move || replace_viewer_stream_keys(std::slice::from_ref(&key)));
    let watched = if is_connected { stream_watch().keys() } else { Vec::new() };
    let may_connect =
        guild.is_none() || channel.is_none() || permission().can(Permissions::CONNECT, On::either(channel, guild));
    StreamWatchState {
        is_watching: watched.contains(&stream_key),
        is_pending_join: pending.is_pending,
        can_watch: is_connected || (can_join_voice(guild, channel) && may_connect),
        watched_stream_count: watched.len(),
        is_connected,
        stream_key,
        guild,
        channel,
        pending,
    }
}

impl StreamWatchState {
    pub fn start_watching(&self) {
        if self.stream_key.is_empty() {
            return;
        }
        if self.is_connected {
            replace_viewer_stream_keys(std::slice::from_ref(&self.stream_key));
        } else if self.channel.is_some() && self.can_watch {
            self.pending.start_connection(true, vec![self.stream_key.clone()]);
        }
    }
    pub fn add_stream(&self) {
        if self.stream_key.is_empty() {
            return;
        }
        if !self.is_connected {
            return self.start_watching();
        }
        if !untracked(|| stream_watch().is_watched(&self.stream_key)) {
            stream_watch().add(&self.stream_key);
            play_sound(SoundType::ViewerJoin, false);
        }
    }
    pub fn stop_watching(&self) {
        self.pending.cancel();
        if !self.stream_key.is_empty() && stream_watch().stop(&self.stream_key, self.guild, self.channel) {
            play_sound(SoundType::ViewerLeave, false);
        }
    }
}

pub fn select_call_channel(guild: Option<Id>, channel: Option<Id>) {
    if channel.is_some() {
        navigation_commands::select_channel(guild, channel, None, NavigationMode::Push);
    }
}

/// Brings somebody's shared screen to the front of the call.
pub fn apply_stream_watch_focus(identity: Str, guild: Option<Id>, channel: Option<Id>) {
    voice_call_layout().set_layout_mode(LayoutMode::Focus);
    voice_call_layout().set_pinned_participant(Some(identity), Some(PinnedSource::ScreenShare));
    select_call_channel(guild, channel);
}
