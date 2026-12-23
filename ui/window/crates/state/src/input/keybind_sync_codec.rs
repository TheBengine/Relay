// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/input_keybind/KeybindSyncCodec.ts

use super::input_keybind::{CustomKeybindEntry, TransmitMode};
use base::Str;
use host::synced::preferences::{CustomKeybind, KeybindCombo, KeybindSettings};
use ui::keybind_hint::KeyCombo;

pub const DEFAULT_RELEASE_DELAY_MS: f64 = 20.0;
const MIN_RELEASE_DELAY_MS: f64 = 20.0;
const MAX_RELEASE_DELAY_MS: f64 = 2000.0;

pub fn clamp_release_delay(delay_ms: f64) -> f64 {
    // `Math.round`
    (delay_ms + 0.5).floor().min(MAX_RELEASE_DELAY_MS).max(MIN_RELEASE_DELAY_MS)
}

fn to_synced_key_combo(combo: &KeyCombo) -> KeybindCombo {
    KeybindCombo {
        key: combo.key.clone(),
        code: combo.code.clone().filter(|code| !code.is_empty()),
        ctrl_or_meta: combo.ctrl_or_meta,
        ctrl: combo.ctrl,
        alt: combo.alt,
        shift: combo.shift,
        meta: combo.meta,
        global: combo.global,
        enabled: combo.enabled,
        modifier_only: combo.modifier_only,
        both_sides: combo.both_sides,
        mouse_button: combo.mouse_button.and_then(|button| button.try_into().ok()),
        gamepad_button: combo.gamepad_button,
        ..KeybindCombo::default()
    }
}

fn from_synced_key_combo(combo: Option<&KeybindCombo>) -> KeyCombo {
    let Some(combo) = combo else {
        return KeyCombo { enabled: Some(true), global: Some(true), ..KeyCombo::default() };
    };
    KeyCombo {
        key: combo.key.clone(),
        code: combo.code.clone().filter(|code| !code.is_empty()),
        ctrl_or_meta: combo.ctrl_or_meta,
        ctrl: combo.ctrl,
        alt: combo.alt,
        shift: combo.shift,
        meta: combo.meta,
        global: combo.global,
        enabled: combo.enabled,
        modifier_only: combo.modifier_only,
        both_sides: combo.both_sides,
        mouse_button: combo.mouse_button.and_then(|button| button.try_into().ok()),
        gamepad_button: combo.gamepad_button,
    }
}

fn to_synced_custom_keybind(entry: &CustomKeybindEntry) -> CustomKeybind {
    CustomKeybind {
        id: entry.id.clone(),
        action: entry.action.clone(),
        combo: Some(to_synced_key_combo(&entry.combo)),
        enabled: entry.enabled,
        ..CustomKeybind::default()
    }
}

pub fn from_synced_custom_keybind(entry: &CustomKeybind) -> CustomKeybindEntry {
    CustomKeybindEntry {
        id: if entry.id.is_empty() { generate_custom_keybind_id() } else { entry.id.clone() },
        action: entry.action.clone().filter(|action| !action.is_empty()),
        combo: from_synced_key_combo(entry.combo.as_ref()),
        enabled: entry.enabled,
    }
}

pub fn normalize_transmit_mode(mode: &str) -> TransmitMode {
    match mode {
        "voice_push_to_talk" => TransmitMode::PushToTalk,
        _ => TransmitMode::VoiceActivity,
    }
}

pub fn to_synced_keybind_settings(customs: &[CustomKeybindEntry], mode: TransmitMode, release_delay: f64) -> KeybindSettings {
    KeybindSettings {
        custom_keybinds: customs.iter().map(to_synced_custom_keybind).collect(),
        transmit_mode: mode.as_str().into(),
        push_to_talk_release_delay_ms: (release_delay != DEFAULT_RELEASE_DELAY_MS).then_some(release_delay as u32),
        ..KeybindSettings::default()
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
