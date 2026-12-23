// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/input_keybind/KeybindSyncCodec.ts

use super::input_keybind::{CustomKeybindEntry, TransmitMode};
use base::Str;
use ui::keybind_hint::KeyCombo;

pub const DEFAULT_RELEASE_DELAY_MS: f64 = 20.0;
const MIN_RELEASE_DELAY_MS: f64 = 20.0;
const MAX_RELEASE_DELAY_MS: f64 = 2000.0;

pub fn clamp_release_delay(delay_ms: f64) -> f64 {
    // `Math.round`
    (delay_ms + 0.5).floor().min(MAX_RELEASE_DELAY_MS).max(MIN_RELEASE_DELAY_MS)
}

/// `KeybindSettings` of the synced preferences.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct KeybindSettings {
    pub custom_keybinds: Vec<CustomKeybindEntry>,
    pub transmit_mode: Option<Str>,
    pub push_to_talk_release_delay_ms: Option<f64>,
}

pub fn from_synced_custom_keybind(entry: CustomKeybindEntry) -> CustomKeybindEntry {
    CustomKeybindEntry {
        id: if entry.id.is_empty() { generate_custom_keybind_id() } else { entry.id },
        action: entry.action.filter(|action| !action.is_empty()),
        combo: KeyCombo { code: entry.combo.code.filter(|code| !code.is_empty()), ..entry.combo },
        enabled: entry.enabled,
    }
}

pub fn normalize_transmit_mode(mode: Option<&str>) -> TransmitMode {
    match mode {
        Some("voice_push_to_talk") => TransmitMode::PushToTalk,
        _ => TransmitMode::VoiceActivity,
    }
}

pub fn to_synced_keybind_settings(customs: &[CustomKeybindEntry], mode: TransmitMode, release_delay: f64) -> KeybindSettings {
    KeybindSettings {
        custom_keybinds: customs.to_vec(),
        transmit_mode: Some(mode.as_str().into()),
        push_to_talk_release_delay_ms: Some(release_delay).filter(|delay| *delay != DEFAULT_RELEASE_DELAY_MS),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn generate_custom_keybind_id() -> Str {
    view::dom::window().crypto().map(|crypto| crypto.random_uuid()).unwrap_or_default().into()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn generate_custom_keybind_id() -> Str {
    thread_local! { static LAST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    LAST.set(LAST.get() + 1);
    format!("test-{}", LAST.get()).into()
}
