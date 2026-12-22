//! `relay.invoke` methods owned by voice: `call.*` and `devices.*`.
//! The envelope is `relay_host`'s; this only reads `method` and `params`.

use super::controller::ShareRequest;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum HostCall {
    SetMicrophoneEnabled(bool),
    StartCamera(ShareRequest),
    StopCamera,
    StartScreen(ShareRequest),
    StopScreen,
    /// Fluxer user snowflake and a volume from 0 to 2 (1 = unchanged).
    SetUserVolume {
        user: String,
        volume: f32,
    },
    /// The volumes Relay saved for these Fluxer user snowflakes, so Fluxer's
    /// slider starts where the person left it (also in the old app).
    UserVolumes(Vec<String>),
    /// Relay extra: talk only to these people (empty = everyone).
    SetWhisperTargets(Vec<String>),
    /// Relay extra: this person stays loud while others are ducked. Saved per
    /// person like the egui "Priority speaker" tick.
    SetPriority {
        user: String,
        on: bool,
    },
    /// The page finished with a frame slot.
    FrameAck {
        stream: String,
        slot: u32,
    },
    /// The current call state again (the page just loaded).
    State,
    DevicesList,
    DevicesSelect {
        kind: DeviceKind,
        id: Option<String>,
    },
    /// Screens and windows to share, with small pictures when asked.
    DevicesScreens {
        thumbnails: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Input,
    Output,
    Camera,
}

fn text(params: &Value, key: &str) -> Option<String> {
    params.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn flag(params: &Value, key: &str) -> bool {
    params.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn users(params: &Value) -> Result<Vec<String>, String> {
    let list = params
        .get("users")
        .and_then(Value::as_array)
        .ok_or("users must be a list")?;
    if list.len() > 100 {
        return Err("too many users".into());
    }
    Ok(list
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect())
}

fn share(params: &Value) -> ShareRequest {
    ShareRequest {
        source_id: text(params, "sourceId").or_else(|| text(params, "deviceId")),
        application_audio: flag(params, "applicationAudio"),
        layered: flag(params, "layered"),
    }
}

/// `Ok(None)` when the method is not voice's.
pub fn parse(method: &str, params: &Value) -> Result<Option<HostCall>, String> {
    let call = match method {
        "call.setMicrophoneEnabled" => HostCall::SetMicrophoneEnabled(
            params
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or("enabled must be true or false")?,
        ),
        "call.startCamera" => HostCall::StartCamera(share(params)),
        "call.stopCamera" => HostCall::StopCamera,
        "call.startScreen" => {
            let request = share(params);
            if request.source_id.is_none() {
                return Err("sourceId is required".into());
            }
            HostCall::StartScreen(request)
        }
        "call.stopScreen" => HostCall::StopScreen,
        "call.setUserVolume" => {
            let user = text(params, "userId").ok_or("userId is required")?;
            let volume = params
                .get("volume")
                .and_then(Value::as_f64)
                .filter(|volume| volume.is_finite())
                .ok_or("volume must be a number")?;
            HostCall::SetUserVolume {
                user,
                volume: volume.clamp(0.0, 2.0) as f32,
            }
        }
        "call.userVolumes" => HostCall::UserVolumes(users(params)?),
        "call.setWhisperTargets" => HostCall::SetWhisperTargets(users(params)?),
        "call.setPriority" => HostCall::SetPriority {
            user: text(params, "userId").ok_or("userId is required")?,
            on: flag(params, "on"),
        },
        "call.frameAck" => HostCall::FrameAck {
            stream: text(params, "stream").ok_or("stream is required")?,
            slot: params
                .get("slot")
                .and_then(Value::as_u64)
                .and_then(|slot| u32::try_from(slot).ok())
                .ok_or("slot is required")?,
        },
        "call.state" => HostCall::State,
        "devices.list" => HostCall::DevicesList,
        "devices.select" => {
            let kind = match params.get("kind").and_then(Value::as_str) {
                Some("input") => DeviceKind::Input,
                Some("output") => DeviceKind::Output,
                Some("camera") => DeviceKind::Camera,
                _ => return Err("kind must be input, output or camera".into()),
            };
            // `null` or "default" = follow the Windows default device.
            let id = text(params, "id").filter(|id| id != "default");
            HostCall::DevicesSelect { kind, id }
        }
        "devices.screens" => HostCall::DevicesScreens {
            thumbnails: flag(params, "thumbnails"),
        },
        _ => return Ok(None),
    };
    Ok(Some(call))
}

/// A device for Fluxer's `VoiceEngineV2DeviceInventory` and Relay's own menus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// Audio uses a stable endpoint ID and a separate display label.
    pub id: String,
    pub label: String,
    pub is_default: bool,
    /// Bluetooth headset (Relay warns about its delay in the settings tab).
    pub bluetooth: bool,
}

/// `devices.list` answer in Fluxer's `VoiceEngineV2DeviceInventory` shape
/// (`packages/voice_engine_v2/src/protocol/types.ts`): Windows devices as
/// Relay sees them (WASAPI ids), not the browser's.
pub fn device_inventory(
    inputs: &[Device],
    outputs: &[Device],
    cameras: &[Device],
    selected: [Option<&str>; 3],
) -> Value {
    let audio = |devices: &[Device]| -> Vec<Value> {
        devices
            .iter()
            .map(|device| serde_json::json!({"deviceId": device.id, "label": device.label, "isDefault": device.is_default}))
            .collect()
    };
    let cameras: Vec<Value> = cameras
        .iter()
        .map(|device| serde_json::json!({"deviceId": device.id, "label": device.label}))
        .collect();
    // The Relay-only Voice & video tab reads `inputs`/`outputs` as
    // `{name, bluetooth}`; Fluxer's device port reads the other fields.
    let named = |devices: &[Device]| -> Vec<Value> {
        devices
            .iter()
            .map(|device| serde_json::json!({"name": device.id, "label": device.label, "bluetooth": device.bluetooth}))
            .collect()
    };
    serde_json::json!({
        "inputs": named(inputs),
        "outputs": named(outputs),
        "audioInputs": audio(inputs),
        "audioOutputs": audio(outputs),
        "cameras": cameras,
        "selectedAudioInputId": selected[0],
        "selectedAudioOutputId": selected[1],
        "selectedCameraId": selected[2],
    })
}
