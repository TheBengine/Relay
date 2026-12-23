// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/hooks/useUserVoiceActivities.ts and what user/components/profile/VoiceActivityCard.tsx
// asks of the call

use super::stream_preview::{can_view_stream_preview, use_stream_preview};
use super::stream_watch::{apply_stream_watch_focus, is_connected_to, use_stream_watch_state};
use super::use_pending_voice_connection::use_pending_voice_connection;
use super::voice_join_eligibility::can_join_voice;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use base::{Id, Str};
use std::cmp::Ordering;
use ::state::slots::{StreamWatch, StreamWatchAsked, VoiceActivity, VoiceJoin, VoiceJoinAsked};
use ::state::{selected_guild, users, voice_states};
use view::prelude::*;

/// Those of the community on the screen first, then shared screens, then private calls last.
fn compare(a: &VoiceActivity, b: &VoiceActivity, selected: Option<Id>) -> Ordering {
    let rank = |one: &VoiceActivity| {
        (selected.is_none() || one.guild != selected, !one.is_streaming, one.guild.is_none(), one.guild.map(|id| id.to_string()), one.channel.to_string())
    };
    rank(a).cmp(&rank(b))
}

/// The calls somebody is in, one for each channel. Followed while drawing.
pub fn user_voice_activities(user: Id) -> Vec<VoiceActivity> {
    let mut all: Vec<VoiceActivity> = Vec::new();
    for state in voice_states().get_voice_states_of_user(user) {
        let (Some(channel), Some(connection)) = (state.channel_id.cloned(), state.connection_id.cloned()) else { continue };
        let guild = state.guild_id.cloned().filter(|guild| *guild != Id::ME);
        let is_streaming = state.self_stream.or(false);
        let is_before = |known: &VoiceActivity| match (is_streaming, known.is_streaming) {
            (true, false) => true,
            (false, true) => false,
            _ => connection < known.connection,
        };
        let same = all.iter().position(|known| known.guild == guild && known.channel == channel);
        if same.and_then(|index| all.get(index)).is_some_and(|known| !is_before(known)) {
            continue;
        }
        let mut participants: Vec<Id> = Vec::new();
        for one in voice_states().get_all_voice_states_in_channel(guild, channel).iter() {
            if !participants.contains(&one.user_id) {
                participants.push(one.user_id);
            }
        }
        let activity = VoiceActivity {
            is_streaming,
            stream_key: is_streaming.then(|| get_stream_key(guild, Some(channel), &connection)),
            participant_users: participants.iter().filter_map(|id| users().get_user(*id)).collect(),
            participants,
            voice_state: state,
            connection,
            guild,
            channel,
        };
        match same.and_then(|index| all.get_mut(index)) {
            Some(known) => *known = activity,
            None => all.push(activity),
        }
    }
    let selected = selected_guild().selected_guild_id();
    all.sort_by(|a, b| compare(a, b, selected));
    all
}

pub fn use_voice_join(VoiceJoinAsked { guild, channel, on_connected }: VoiceJoinAsked) -> VoiceJoin {
    let pending = use_pending_voice_connection(guild, Some(channel), move || on_connected.run());
    let can_join = can_join_voice(guild, Some(channel));
    let is_pending = pending.is_pending;
    let join = can_join.then(|| Callback::new(move |()| pending.start_connection(true, Vec::new())));
    VoiceJoin { can_join, is_pending, join }
}

pub fn use_stream_watch(StreamWatchAsked { activity, on_connected }: StreamWatchAsked) -> StreamWatch {
    let (guild, channel) = (activity.guild, Some(activity.channel));
    let key: Str = activity.stream_key.clone().unwrap_or_default();
    let preview = use_stream_preview(activity.is_streaming && can_view_stream_preview(guild, channel), &key);
    let state = use_stream_watch_state(key.clone(), guild, channel);
    let user = activity.voice_state.user_id;
    let identity = build_voice_participant_identity(user, &activity.connection);
    let pending = use_pending_voice_connection(guild, channel, with!((identity) move || {
        if untracked(|| users().get_user(user)).is_some() {
            apply_stream_watch_focus(identity.clone(), guild, channel);
        }
        on_connected.run();
    }));
    let watch = with!((state, pending) move |()| {
        if key.is_empty() || untracked(|| users().get_user(user)).is_none() {
            return;
        }
        state.start_watching();
        if is_connected_to(guild, channel) {
            apply_stream_watch_focus(identity.clone(), guild, channel);
        } else {
            pending.mark_pending();
        }
    });
    StreamWatch {
        preview_url: preview.url,
        is_preview_loading: preview.is_loading,
        is_watching: state.is_watching,
        is_pending_join: state.is_pending_join,
        is_submitting: pending.is_pending,
        can_watch: state.can_watch,
        watch: Some(Callback::new(watch)),
    }
}
