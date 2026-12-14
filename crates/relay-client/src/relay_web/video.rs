//! Camera and screen-share settings for the new UI (`video.settings.*`, R32).
//!
//! Edits the same `CaptureOptions` the egui Video page edits (camera and
//! screen share separately), through the strict merge used for audio, and
//! normalizes them the same way a saved profile is normalized.

use crate::capture::{BandwidthPreset, CaptureOptions};
use relay_fluxer_bridge::relay_host::{merge, ApiError};
use serde_json::{json, Value};

/// `video.settings.get`.
pub(crate) fn get(camera: &CaptureOptions, screen: &CaptureOptions) -> Value {
    let preset = |options: &CaptureOptions| {
        [
            (BandwidthPreset::Automatic, "automatic"),
            (BandwidthPreset::Balanced, "balanced"),
            (BandwidthPreset::Saver, "saver"),
        ]
        .into_iter()
        .find(|(preset, _)| preset.matches(*options))
        .map(|(_, name)| name)
        .unwrap_or("custom")
    };
    json!({
        "camera": camera,
        "screen": screen,
        "camera_preset": preset(camera),
        "screen_preset": preset(screen),
    })
}

/// `video.settings.patch {camera?: {...}, screen?: {...}, camera_preset?, screen_preset?}`.
/// All or nothing: a refused part leaves both untouched.
pub(crate) fn patch(camera: &mut CaptureOptions, screen: &mut CaptureOptions, params: &Value) -> Result<(), ApiError> {
    let Some(object) = params.as_object() else {
        return Err(ApiError::bad_request("Expected an object"));
    };
    let (mut next_camera, mut next_screen) = (*camera, *screen);
    for (key, value) in object {
        match key.as_str() {
            "camera" | "screen" => {
                let target = if key == "camera" { &mut next_camera } else { &mut next_screen };
                let mut current = serde_json::to_value(*target).map_err(|e| ApiError::failed(e.to_string()))?;
                merge::apply(&mut current, value, &[]).map_err(|e| ApiError { field: Some(format!("{key}.{}", e.field.clone().unwrap_or_default())), ..e })?;
                let options: CaptureOptions = serde_json::from_value(current)
                    .map_err(|e| ApiError::field(key.clone(), format!("Not a valid choice: {e}")))?;
                *target = options.normalized();
            }
            "camera_preset" | "screen_preset" => {
                let preset = match value.as_str() {
                    Some("automatic") => BandwidthPreset::Automatic,
                    Some("balanced") => BandwidthPreset::Balanced,
                    Some("saver") => BandwidthPreset::Saver,
                    _ => return Err(ApiError::field(key.clone(), "Unknown preset")),
                };
                preset.apply(if key == "camera_preset" { &mut next_camera } else { &mut next_screen });
            }
            other => return Err(ApiError::field(other, format!("`{other}` cannot be changed here"))),
        }
    }
    *camera = next_camera;
    *screen = next_screen;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_normalizes_and_is_all_or_nothing() {
        let (mut camera, mut screen) = (CaptureOptions::default(), CaptureOptions::default());
        patch(&mut camera, &mut screen, &json!({"camera": {"fps": 27, "quality": "P1080"}})).unwrap();
        assert_eq!(camera.fps, 30);
        let before = (camera, screen);
        let refused = patch(&mut camera, &mut screen, &json!({"screen": {"layered_screen": true}, "camera": {"quality": "P9000"}}));
        assert!(refused.is_err());
        assert_eq!((camera, screen), before);
        patch(&mut camera, &mut screen, &json!({"screen": {"layered_screen": true, "application_audio": true}})).unwrap();
        assert!(screen.layered_screen && screen.application_audio);
    }

    #[test]
    fn screen_adaptation_is_independent_of_camera_and_layering() {
        let (mut camera, mut screen) = (CaptureOptions::default(), CaptureOptions::new_profile());
        let original = camera;
        patch(&mut camera, &mut screen, &json!({"screen":{"adaptive_video":true}})).unwrap();
        assert!(screen.adaptive_video && !screen.layered_screen);
        assert_eq!(camera, original);
        patch(&mut camera, &mut screen, &json!({"screen":{"layered_screen":true}})).unwrap();
        assert!(screen.adaptive_video && screen.layered_screen);
        assert_eq!(get(&camera, &screen)["screen"]["fps"], 60);
    }

    #[test]
    fn presets_apply_and_are_recognised() {
        let (mut camera, mut screen) = (CaptureOptions::default(), CaptureOptions::default());
        patch(&mut camera, &mut screen, &json!({"screen_preset": "saver"})).unwrap();
        let value = get(&camera, &screen);
        assert_eq!(value["screen_preset"], "saver");
        assert_eq!(value["screen"]["quality"], "P480");
    }
}
