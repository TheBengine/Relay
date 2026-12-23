// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayMediaPort.ts and the camera and screen parts of
// fluxer_app/src/features/voice/engine/v2/VoiceEngineV2AppMediaExecutionAdapter.ts

use super::local_audio::{sync_local_voice_state_with_server, VoiceStatePartial};
use crate::state::voice_settings::{voice_settings, DeviceSetting};
use host::log::Logger;
use host::relay::RelayError;
use rx::untracked;
use serde::Serialize;
use serde_json::{json, Value};
use ::state::local_voice_state;
use ::state::notification::sound_commands::{play_sound};
use ::state::notification::sound_utils::SoundType;

const LOGGER: Logger = Logger::new("OwnMedia");

/// What the person picked in the window for sharing the screen, with Relay's extras.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayScreenChoice {
    pub source_id: String,
    /// Share the application's own sound with the screen.
    pub application_audio: bool,
    /// One layered VP9 stream so viewers on slow connections get a smaller layer.
    pub layered: bool,
}

/// Tells Relay's engine; nobody waits for it.
pub fn invoke(method: &'static str, params: Value) {
    if !host::relay::is_connected() {
        return;
    }
    view::spawn(async move {
        if let Err(error) = host::relay::invoke::<Value>(method, &params).await {
            LOGGER.warn(format!("{method}: {error}"));
        }
    });
}

fn apply_camera(enabled: bool, send_update: bool) {
    if untracked(|| local_voice_state().get_self_video()) == enabled {
        return;
    }
    local_voice_state().update_self_video(enabled);
    play_sound(if enabled { SoundType::CameraOn } else { SoundType::CameraOff }, false);
    if send_update {
        sync_local_voice_state_with_server(VoiceStatePartial { self_video: Some(enabled), ..Default::default() });
    }
}

/// Opens the camera chosen in the control bar's menu; `default` when none is, which Relay takes as the first.
pub async fn set_camera_enabled(enabled: bool, send_update: bool) -> Result<(), RelayError> {
    if enabled {
        let camera = untracked(|| voice_settings().device(DeviceSetting::Camera));
        let params = json!({ "deviceId": camera.as_str() });
        host::relay::invoke::<Value>("call.startCamera", &params).await?;
    } else {
        host::relay::invoke::<Value>("call.stopCamera", &()).await?;
    }
    apply_camera(enabled, send_update);
    Ok(())
}

fn apply_screen_share(enabled: bool, send_update: bool, sound: bool) {
    if untracked(|| local_voice_state().get_self_stream()) == enabled {
        return;
    }
    local_voice_state().update_self_stream(enabled);
    if sound {
        play_sound(if enabled { SoundType::ScreenShareStart } else { SoundType::ScreenShareStop }, false);
    }
    if send_update {
        sync_local_voice_state_with_server(VoiceStatePartial { self_stream: Some(enabled), ..Default::default() });
    }
}

pub async fn start_screen_share(choice: RelayScreenChoice) -> Result<(), RelayError> {
    host::relay::invoke::<Value>("call.startScreen", &choice).await?;
    apply_screen_share(true, true, true);
    Ok(())
}
pub async fn stop_screen_share(send_update: bool, sound: bool) -> Result<(), RelayError> {
    host::relay::invoke::<Value>("call.stopScreen", &()).await?;
    apply_screen_share(false, send_update, sound);
    Ok(())
}

/// The call ends: Relay's engine stops both by itself.
pub fn reset_local_media_state() {
    let local = local_voice_state();
    if untracked(|| local.get_self_stream()) {
        invoke("call.stopScreen", json!({}));
        local.update_self_stream(false);
    }
    if untracked(|| local.get_self_video()) {
        local.update_self_video(false);
    }
}
