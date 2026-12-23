// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VoiceSettings.ts

// How a call is shown, and what the menus of the control bar set. Sound, camera and screen sharing are set in Relay
// itself (`relay/settings/voice`): what these menus choose is only kept, as in the present window. The rest belongs to
// the browser's voice engine; what stands stored is left as it is.

use base::Str;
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

/// A device, by its id; `default` at first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceSetting {
    Input,
    Output,
    Camera,
}
impl DeviceSetting {
    const fn name(self) -> &'static str {
        match self {
            Self::Input => "inputDeviceId",
            Self::Output => "outputDeviceId",
            Self::Camera => "videoDeviceId",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VolumeSetting {
    Input,
    Output,
}
impl VolumeSetting {
    const fn name(self) -> &'static str {
        match self {
            Self::Input => "inputVolume",
            Self::Output => "outputVolume",
        }
    }
}

pub const VOICE_VOLUME_MAX_PERCENT: f64 = 200.0;
pub fn clamp_voice_volume_percent(value: f64) -> f64 {
    if value.is_finite() { value.clamp(0.0, VOICE_VOLUME_MAX_PERCENT) } else { 100.0 }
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
    pub fn text(&self, name: &str, first: &'static str) -> Str {
        self.0.with(|all| all.get(name).and_then(Value::as_str).map(|text| text.to_owned().into())).unwrap_or(first.into())
    }
    pub fn number(&self, name: &str, first: f64) -> f64 {
        self.0.with(|all| all.get(name).and_then(Value::as_f64)).unwrap_or(first)
    }
    /// `VoiceSettingsCommands.update`
    pub fn update(&self, changes: &[(&'static str, Value)]) {
        let put = |all: &mut Map<String, Value>| all.extend(changes.iter().map(|(name, value)| ((*name).to_owned(), value.clone())));
        self.0.update(put);
        let mut all = stored();
        migrate(&mut all);
        put(&mut all);
        app().set_json(KEY, &all);
    }
    pub fn device(&self, which: DeviceSetting) -> Str {
        self.text(which.name(), "default")
    }
    pub fn set_device(&self, which: DeviceSetting, id: &Str) {
        self.update(&[(which.name(), id.as_str().into())]);
    }
    pub fn volume(&self, which: VolumeSetting) -> f64 {
        clamp_voice_volume_percent(self.number(which.name(), 100.0))
    }
    pub fn set_volume(&self, which: VolumeSetting, percent: f64) {
        self.update(&[(which.name(), clamp_voice_volume_percent(percent).into())]);
    }
    pub fn hide_stream_preview(&self) -> bool {
        self.0.with(|all| all.get("hideStreamPreview").and_then(Value::as_bool)).unwrap_or(false)
    }
    pub fn show_connection_volume_controls(&self) -> bool {
        self.0.with(|all| all.get("showConnectionVolumeControls").and_then(Value::as_bool)).unwrap_or(false)
    }
    /// How a microphone is treated: `voice`, `studio` or `custom`, chosen for each microphone by its label.
    pub fn voice_processing_mode(&self, device_label: Option<&str>) -> Str {
        let known = |mode: &str| matches!(mode, "voice" | "studio" | "custom");
        let by_label = device_label.filter(|label| !label.is_empty()).and_then(|label| {
            self.0.with(|all| all.get("voiceProcessingModeByDeviceLabel")?.get(label)?.as_str().map(str::to_owned))
        });
        match by_label.filter(|mode| known(mode)) {
            Some(mode) => mode.into(),
            None => Some(self.text("voiceProcessingMode", "voice")).filter(|mode| known(mode)).unwrap_or("voice".into()),
        }
    }
    /// The present window forgets the oldest of more than 16 microphones; here all stay.
    pub fn set_voice_processing_mode(&self, device_label: Option<&str>, mode: &str) {
        let Some(label) = device_label.filter(|label| !label.is_empty()) else {
            return self.update(&[("voiceProcessingMode", mode.into())]);
        };
        let mut by_label: Vec<(String, Value)> = self.0.with(|all| {
            let modes = all.get("voiceProcessingModeByDeviceLabel").and_then(Value::as_object);
            modes.into_iter().flatten().filter(|(of, _)| *of != label).map(|(of, mode)| (of.clone(), mode.clone())).collect()
        });
        by_label.push((label.to_owned(), mode.into()));
        self.update(&[("voiceProcessingModeByDeviceLabel", Value::Object(by_label.into_iter().collect()))]);
    }
    pub fn set(&self, setting: ViewSetting, value: bool) {
        let (name, _, persists) = setting.about();
        self.0.update(|all| {
            all.insert(name.into(), value.into());
        });
        if persists {
            let mut all = stored();
            migrate(&mut all);
            all.insert(name.into(), value.into());
            app().set_json(KEY, &all);
        }
    }
}

/// The first time after an update: volumes over 100 % meant something else, and "Gaming" was the first streaming mode.
fn migrate(all: &mut Map<String, Value>) {
    let is = |all: &Map<String, Value>, name: &str| all.get(name).and_then(Value::as_bool) == Some(true);
    if !is(all, "outputVolumeRecalibratedV1") && all.get("outputVolume").and_then(Value::as_f64).is_some_and(|volume| volume > 100.0) {
        all.insert("outputVolume".into(), 100.into());
    }
    if !is(all, "streamingModeDefaultMigratedV1") {
        let mode = all.get("streamingMode").and_then(Value::as_str);
        let resolution = all.get("screenshareResolution").and_then(Value::as_str);
        let rate = all.get("videoFrameRate").and_then(Value::as_f64);
        let is_first = mode.is_none()
            || mode == Some("gaming") && matches!(resolution, None | Some("medium")) && rate.is_none_or(|rate| rate == 30.0);
        if is_first {
            all.insert("streamingMode".into(), "screenshare".into());
        }
    }
    if !is(all, "screenShareFrameRateFloorMigratedV1")
        && all.get("streamingMode").and_then(Value::as_str) == Some("custom")
        && all.get("videoFrameRate").and_then(Value::as_f64) == Some(15.0)
    {
        all.insert("videoFrameRate".into(), 30.into());
    }
    for name in ["outputVolumeRecalibratedV1", "streamingModeDefaultMigratedV1", "screenShareFrameRateFloorMigratedV1"] {
        all.insert(name.into(), true.into());
    }
}

rx::store!(pub fn voice_settings() -> VoiceSettings = {
    let mut all = stored();
    for setting in [ViewSetting::ShowScreenSharePreviews, ViewSetting::ShowNonVideoParticipants] {
        all.remove(setting.about().0);
    }
    migrate(&mut all);
    VoiceSettings(Obs::new(all))
};);
