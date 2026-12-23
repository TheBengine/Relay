// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/UserAreaState.ts

use base::{tr, Str};
use state::slots::{MuteReason, OwnAudio};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MicrophoneSignals {
    /// `muted` and `deafened` are what others hear and what is heard, whoever decided it.
    pub audio: OwnAudio,
    pub is_push_to_talk_effective: bool,
    pub is_push_to_mute_effective: bool,
    pub is_push_to_mute_held: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MicrophoneState {
    pub effective_muted: bool,
    pub mute_toggle_locked: bool,
}

pub fn select_user_area_microphone_state(signals: &MicrophoneSignals) -> MicrophoneState {
    let audio = &signals.audio;
    let mute_toggle_locked = audio.guild_muted || audio.guild_deafened || audio.permission_muted;
    let hard_muted = audio.deafened
        || mute_toggle_locked
        || matches!(audio.mute_reason, Some(MuteReason::Guild | MuteReason::Permission));
    let effective_muted = if hard_muted {
        true
    } else if signals.is_push_to_talk_effective {
        audio.muted || audio.mute_reason == Some(MuteReason::SelfMuted)
    } else {
        audio.muted
            || audio.mute_reason.is_some()
            || (signals.is_push_to_mute_effective && signals.is_push_to_mute_held)
    };
    MicrophoneState { effective_muted, mute_toggle_locked }
}

/// Both the tooltip and the name of the button. `push_to_talk_key` is asked only when it is shown.
pub fn microphone_label(signals: &MicrophoneSignals, push_to_talk_key: impl FnOnce() -> Option<Str>) -> Str {
    let audio = &signals.audio;
    let is_self_muted = audio.muted || audio.mute_reason == Some(MuteReason::SelfMuted);
    if audio.guild_deafened {
        tr!("You were deafened by moderators")
    } else if audio.guild_muted {
        tr!("Muted by moderators")
    } else if audio.permission_muted || audio.mute_reason == Some(MuteReason::Permission) {
        tr!("You can't speak in this channel")
    } else if signals.is_push_to_talk_effective && !is_self_muted {
        match push_to_talk_key() {
            Some(key) => tr!("Push-to-talk is on. Hold {pushToTalkHint} to speak.", pushToTalkHint = key),
            None => tr!("Push-to-talk is on. Hold your push-to-talk key to speak."),
        }
    } else if select_user_area_microphone_state(signals).effective_muted {
        tr!("Unmute microphone")
    } else {
        tr!("Mute microphone")
    }
}

pub fn speaker_label(audio: &OwnAudio) -> Str {
    if audio.guild_deafened {
        tr!("You were deafened by moderators")
    } else if audio.deafened {
        tr!("Undeafen yourself")
    } else {
        tr!("Deafen yourself")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(audio: OwnAudio) -> MicrophoneSignals {
        MicrophoneSignals { audio, ..Default::default() }
    }
    fn state(signals: &MicrophoneSignals) -> (bool, bool) {
        let state = select_user_area_microphone_state(signals);
        (state.effective_muted, state.mute_toggle_locked)
    }
    fn label(signals: &MicrophoneSignals) -> Str {
        microphone_label(signals, || Some("F8".into()))
    }

    #[test]
    fn open_and_muted() {
        assert_eq!(state(&heard(OwnAudio::default())), (false, false));
        assert_eq!(label(&heard(OwnAudio::default())), "Mute microphone");
        let muted = heard(OwnAudio { muted: true, ..Default::default() });
        assert_eq!((state(&muted), label(&muted)), ((true, false), "Unmute microphone".into()));
        let deafened = heard(OwnAudio { deafened: true, ..Default::default() });
        assert_eq!((state(&deafened), label(&deafened)), ((true, false), "Unmute microphone".into()));
        assert_eq!(speaker_label(&deafened.audio), "Undeafen yourself");
    }

    #[test]
    fn muted_by_others_locks_the_button() {
        let by = |audio: OwnAudio| (state(&heard(audio)), label(&heard(audio)));
        assert_eq!(by(OwnAudio { guild_muted: true, ..Default::default() }), ((true, true), "Muted by moderators".into()));
        assert_eq!(
            by(OwnAudio { guild_deafened: true, guild_muted: true, ..Default::default() }),
            ((true, true), "You were deafened by moderators".into())
        );
        assert_eq!(
            by(OwnAudio { permission_muted: true, mute_reason: Some(MuteReason::Permission), ..Default::default() }),
            ((true, true), "You can't speak in this channel".into())
        );
        assert_eq!(state(&heard(OwnAudio { mute_reason: Some(MuteReason::Guild), ..Default::default() })), (true, false));
    }

    #[test]
    fn push_to_talk_looks_open_until_muted() {
        let mut signals = heard(OwnAudio { mute_reason: Some(MuteReason::PushToTalk), ..Default::default() });
        assert_eq!(state(&signals), (true, false));
        signals.is_push_to_talk_effective = true;
        assert_eq!((state(&signals), label(&signals)), ((false, false), "Push to talk is on. Hold F8 to speak.".into()));
        assert_eq!(microphone_label(&signals, || None), "Push-to-talk is on. Hold your push-to-talk key to speak.");
        signals.audio.mute_reason = Some(MuteReason::SelfMuted);
        assert_eq!((state(&signals), label(&signals)), ((true, false), "Unmute microphone".into()));
    }

    #[test]
    fn push_to_mute_mutes_while_held() {
        let mut signals = MicrophoneSignals { is_push_to_mute_effective: true, ..Default::default() };
        assert_eq!(state(&signals), (false, false));
        signals.is_push_to_mute_held = true;
        assert_eq!(state(&signals), (true, false));
    }
}
