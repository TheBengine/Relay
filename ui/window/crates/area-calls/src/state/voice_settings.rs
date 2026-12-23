// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VoiceSettings.ts

// Only how a call is shown. Sound, camera and screen sharing are set in Relay itself (`relay/settings/voice`), the
// rest belongs to the browser's voice engine. What stands stored is left as it is.

use host::storage::app;
use rx::Obs;
use serde_json::{Map, Value};

const KEY: &str = "VoiceSettings";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewSetting {
    ShowMyOwnCamera,
    ShowMyOwnScreenShare,
    ShowScreenSharePreviews,
    ShowNonVideoParticipants,
    MirrorCamera,
    PauseOwnScreenSharePreviewOnUnfocus,
    DisablePictureInPicture,
    PrioritizeSpeakingParticipants,
    ShowVoiceConnectionAvatarStack,
}
impl ViewSetting {
    /// Its stored name, what it is at first, and whether it outlives the window.
    const fn about(self) -> (&'static str, bool, bool) {
        match self {
            Self::ShowMyOwnCamera => ("showMyOwnCamera", true, true),
            Self::ShowMyOwnScreenShare => ("showMyOwnScreenShare", true, true),
            Self::ShowScreenSharePreviews => ("showScreenSharePreviews", true, false),
            Self::ShowNonVideoParticipants => ("showNonVideoParticipants", true, false),
            Self::MirrorCamera => ("mirrorCamera", true, true),
            Self::PauseOwnScreenSharePreviewOnUnfocus => ("pauseOwnScreenSharePreviewOnUnfocusPrefV2", true, true),
            Self::DisablePictureInPicture => ("disablePictureInPicturePopoutScreenShare", false, true),
            Self::ShowVoiceConnectionAvatarStack => ("showVoiceConnectionAvatarStack", true, true),
            Self::PrioritizeSpeakingParticipants => ("prioritizeSpeakingParticipants", false, true),
        }
    }
}

pub struct VoiceSettings(Obs<Map<String, Value>>);

fn stored() -> Map<String, Value> {
    app().get_json(KEY).unwrap_or_default()
}

impl VoiceSettings {
    pub fn is(&self, setting: ViewSetting) -> bool {
        let (name, first, _) = setting.about();
        self.0.with(|all| all.get(name).and_then(Value::as_bool)).unwrap_or(first)
    }
    pub fn set(&self, setting: ViewSetting, value: bool) {
        let (name, _, persists) = setting.about();
        self.0.update(|all| {
            all.insert(name.into(), value.into());
        });
        if persists {
            let mut all = stored();
            all.insert(name.into(), value.into());
            app().set_json(KEY, &all);
        }
    }
}

rx::store!(pub fn voice_settings() -> VoiceSettings = {
    let mut all = stored();
    for setting in [ViewSetting::ShowScreenSharePreviews, ViewSetting::ShowNonVideoParticipants] {
        all.remove(setting.about().0);
    }
    VoiceSettings(Obs::new(all))
};);
