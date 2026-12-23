// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/active_now/useActiveFriendVoiceStates.ts

use super::awaiting::all_voice_states;
use base::constants::user_constants::relationship_types;
use base::{Id, Str};
use rustc_hash::FxHashSet;
use state::slots::VoiceActivity;
use state::{relationships, users};

/// Every call with me or a friend who shares it, the fullest first.
pub fn use_active_friend_voice_states() -> Vec<VoiceActivity> {
    let me = users().current_user_id();
    let known = relationships().get_relationships();
    let friends = known.iter().filter(|rel| rel.kind == relationship_types::FRIEND && rel.friend_shares_voice_activity);
    let friends: FxHashSet<Id> = friends.map(|rel| rel.user_id).collect();
    let mut seen_channels = FxHashSet::default();
    let mut activities = Vec::new();
    for (guild, channels) in all_voice_states() {
        let guild = (guild != Id::ME).then_some(guild);
        for (channel, states) in channels {
            let found = states.iter().find(|voice| {
                Some(voice.user_id) == me || (friends.contains(&voice.user_id) && voice.channel_id.value().is_some())
            });
            let Some(voice_state) = found else { continue };
            let connection = voice_state.connection_id.value().cloned().unwrap_or_default();
            if !seen_channels.insert(channel) {
                continue;
            }
            let is_streaming = voice_state.self_stream.value() == Some(&true);
            let stream_key: Option<Str> = is_streaming.then(|| match guild {
                Some(guild) => format!("{guild}:{channel}:{connection}").into(),
                None => format!("dm:{channel}:{connection}").into(),
            });
            let mut seen_users = FxHashSet::default();
            let participants: Vec<Id> =
                states.iter().map(|voice| voice.user_id).filter(|user| seen_users.insert(*user)).collect();
            activities.push(VoiceActivity {
                voice_state: voice_state.clone(),
                connection,
                guild,
                channel,
                is_streaming,
                stream_key,
                participant_users: participants.iter().filter_map(|user| users().get_user(*user)).collect(),
                participants,
            });
        }
    }
    activities.sort_by_key(|activity| std::cmp::Reverse(activity.participant_users.len()));
    activities
}
