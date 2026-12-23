// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantDisplayState.ts

use crate::relay::participants::{participants, CallParticipant};
use base::wire::VoiceState;
use ::state::local_voice_state;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct VoiceParticipantDisplayState {
    pub speaking: bool,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub guild_mute: bool,
    pub guild_deaf: bool,
    pub camera_on: bool,
    pub streaming: bool,
}

/// What this window says of itself, which counts before the server has heard of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct OwnState {
    pub self_mute: bool,
    pub self_deaf: bool,
    pub self_video: bool,
    pub self_stream: bool,
}
impl OwnState {
    pub fn now() -> Self {
        let own = local_voice_state();
        Self {
            self_mute: own.get_self_mute(),
            self_deaf: own.get_self_deaf(),
            self_video: own.get_self_video(),
            self_stream: own.get_self_stream(),
        }
    }
}

fn resolve_self_mute(participant: Option<&CallParticipant>, state: Option<&VoiceState>, own: Option<OwnState>) -> bool {
    match own {
        Some(own) => own.self_mute,
        None => state.and_then(|state| state.self_mute.cloned()).unwrap_or_else(|| participant.is_some_and(|it| it.muted)),
    }
}

/// `is_speaking`: what Relay's engine says. `own` only for this window's own connection.
fn resolve_speaking(
    is_speaking: bool,
    participant: Option<&CallParticipant>,
    state: Option<&VoiceState>,
    own: Option<OwnState>,
    permission_muted: bool,
) -> bool {
    is_speaking
        && !resolve_self_mute(participant, state, own)
        && !permission_muted
        && !state.is_some_and(|state| state.mute.or(false))
}

pub fn is_participant_speaking(participant: Option<&CallParticipant>) -> bool {
    participant.is_some_and(|participant| participants().is_speaking(participant.user))
}

pub fn resolve_voice_participant_speaking(
    participant: Option<&CallParticipant>,
    state: Option<&VoiceState>,
    own: Option<OwnState>,
    permission_muted: bool,
) -> bool {
    resolve_speaking(is_participant_speaking(participant), participant, state, own, permission_muted)
}

pub fn resolve_voice_participant_display_state(
    participant: Option<&CallParticipant>,
    state: Option<&VoiceState>,
    own: Option<OwnState>,
    permission_muted: bool,
) -> VoiceParticipantDisplayState {
    display_state(is_participant_speaking(participant), participant, state, own, permission_muted)
}

fn display_state(
    is_speaking: bool,
    participant: Option<&CallParticipant>,
    state: Option<&VoiceState>,
    own: Option<OwnState>,
    permission_muted: bool,
) -> VoiceParticipantDisplayState {
    let says = |field: fn(&VoiceState) -> Option<bool>| state.and_then(field);
    let camera = says(|state| state.self_video.cloned()).or(participant.map(|it| it.camera)).unwrap_or(false);
    let streaming = says(|state| state.self_stream.cloned()).or(participant.map(|it| it.screen_share)).unwrap_or(false);
    VoiceParticipantDisplayState {
        speaking: resolve_speaking(is_speaking, participant, state, own, permission_muted),
        self_mute: resolve_self_mute(participant, state, own) || permission_muted,
        self_deaf: own.map_or_else(|| says(|state| state.self_deaf.cloned()).unwrap_or(false), |own| own.self_deaf),
        guild_mute: says(|state| state.mute.cloned()).unwrap_or(false),
        guild_deaf: says(|state| state.deaf.cloned()).unwrap_or(false),
        camera_on: camera || own.is_some_and(|own| own.self_video),
        streaming: streaming || own.is_some_and(|own| own.self_stream),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::Field;

    #[test]
    fn who_is_heard() {
        let mut state = VoiceState { self_mute: Field::from(Some(false)), self_video: Field::from(Some(true)), ..Default::default() };
        let of = |state: &VoiceState, own, muted| display_state(true, None, Some(state), own, muted);
        assert!(of(&state, None, false).speaking && of(&state, None, false).camera_on);
        assert!(!of(&state, None, true).speaking && of(&state, None, true).self_mute);
        let own = OwnState { self_mute: true, self_stream: true, ..Default::default() };
        let shown = of(&state, Some(own), false);
        assert_eq!((shown.speaking, shown.self_mute, shown.streaming), (false, true, true));
        state.mute = Field::from(Some(true));
        assert_eq!((of(&state, None, false).speaking, of(&state, None, false).guild_mute), (false, true));
    }
}
