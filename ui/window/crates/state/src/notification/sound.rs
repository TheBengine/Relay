// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Sound.ts

//! When a sound is heard. The source's queue of sounds and its waiting for a first click belong to playing in the
//! browser; Relay's core plays here, so a sound that is due goes there at once.

use crate::relay::relay_sounds;
use crate::streamer_mode;
use base::Str;
use host::storage::persist;
use host::synced::{field, preferences, synced_field};
use indexmap::IndexMap;
use rx::Obs;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;

pub use super::sound_utils::SoundType;

const DEFAULT_MASTER_VOLUME: f64 = 100.0;
const MAX_VOLUME_PERCENT: f64 = 200.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoundSettings {
    pub all_sounds_disabled: bool,
    pub disabled_sounds: IndexMap<Str, bool>,
    /// Per cent, up to 200.
    pub master_volume: f64,
    pub sound_overrides: IndexMap<Str, f64>,
}
impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            all_sounds_disabled: false,
            disabled_sounds: IndexMap::new(),
            master_volume: DEFAULT_MASTER_VOLUME,
            sound_overrides: IndexMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SoundPlayOptions {
    pub bypass_self_deafened: bool,
    pub ignore_group_cooldown: bool,
}

fn is_suppressed_by_deafen(sound: SoundType) -> bool {
    use SoundType::*;
    matches!(sound, UserJoin | UserLeave | UserMove | ViewerJoin | ViewerLeave)
}

/// The sounds that keep each other quiet for a while, and for how many milliseconds.
fn cooldown_of(sound: SoundType) -> (&'static str, f64) {
    use SoundType::*;
    match sound {
        Message | DirectMessage | SameChannelMessage => ("message-notification", 900.0),
        UserJoin | UserLeave | UserMove => ("voice-presence", 900.0),
        ViewerJoin | ViewerLeave => ("stream-viewer-presence", 900.0),
        Mute | Unmute | Deaf | Undeaf => ("voice-control", 250.0),
        CameraOn | CameraOff | ScreenShareStart | ScreenShareStop => ("voice-media", 350.0),
        VoiceDisconnect => ("voice-disconnect", 750.0),
        IncomingRing => (sound.as_str(), 450.0),
    }
}

fn is_default_disabled_sound(sound: SoundType) -> bool {
    sound == SoundType::SameChannelMessage
}

fn clamp_volume(value: f64) -> f64 {
    (value + 0.5).floor().clamp(0.0, MAX_VOLUME_PERCENT)
}

pub struct SoundStore {
    settings: Obs<SoundSettings>,
    sync_across_devices: Obs<bool>,
    incoming_call_active: Obs<bool>,
    self_deafened: RefCell<Option<Box<dyn Fn() -> bool>>>,
    last_played_by_group: RefCell<HashMap<&'static str, f64>>,
}

rx::store!(pub fn sound() -> SoundStore = SoundStore {
    settings: Obs::default(),
    sync_across_devices: Obs::new(true),
    incoming_call_active: Obs::default(),
    self_deafened: RefCell::default(),
    last_played_by_group: RefCell::default(),
};);

impl SoundStore {
    pub fn settings(&self) -> SoundSettings {
        self.settings.get()
    }
    pub fn sync_across_devices(&self) -> bool {
        self.sync_across_devices.get()
    }
    pub fn set_sync_across_devices(&self, value: bool) {
        self.sync_across_devices.set(value);
    }

    pub fn set_self_deafened_resolver(&self, resolver: impl Fn() -> bool + 'static) {
        self.self_deafened.replace(Some(Box::new(resolver)));
    }

    fn may_play(&self, sound: SoundType, options: SoundPlayOptions) -> bool {
        let deafened = || self.self_deafened.borrow().as_ref().is_some_and(|resolver| resolver());
        let suppressed = !options.bypass_self_deafened && is_suppressed_by_deafen(sound) && deafened();
        !suppressed && self.is_sound_type_enabled(sound)
    }

    pub fn play_sound(&self, sound: SoundType, looped: bool, options: SoundPlayOptions) {
        if self.may_play(sound, options) {
            relay_sounds::play(sound.as_str(), looped);
        }
    }

    /// Whether it is heard: not when one of its group was a moment ago.
    pub fn play_one_shot_sound_immediately(&self, sound: SoundType, options: SoundPlayOptions) -> bool {
        if !self.may_play(sound, options) || !self.claim_cooldown(sound, options, base::time::now()) {
            return false;
        }
        relay_sounds::play(sound.as_str(), false);
        true
    }

    fn claim_cooldown(&self, sound: SoundType, options: SoundPlayOptions, now: f64) -> bool {
        let (group, cooldown) = cooldown_of(sound);
        let mut last = self.last_played_by_group.borrow_mut();
        if !options.ignore_group_cooldown && last.get(group).is_some_and(|at| now < at + cooldown) {
            return false;
        }
        last.insert(group, now);
        true
    }

    pub fn stop_sound(&self, sound: SoundType) {
        relay_sounds::stop(Some(sound.as_str()));
    }

    pub fn stop_all_sounds(&self) {
        relay_sounds::stop(None);
        self.incoming_call_active.set(false);
    }

    pub fn start_incoming_ring(&self) {
        self.incoming_call_active.set(true);
        self.play_sound(SoundType::IncomingRing, true, SoundPlayOptions::default());
    }

    pub fn stop_incoming_ring(&self) {
        self.stop_sound(SoundType::IncomingRing);
        self.incoming_call_active.set(false);
    }

    pub fn is_incoming_call_active(&self) -> bool {
        self.incoming_call_active.get()
    }

    pub fn get_sound_enabled(&self) -> bool {
        self.settings.with(|settings| !settings.all_sounds_disabled)
    }

    pub fn is_sound_type_enabled(&self, sound: SoundType) -> bool {
        !streamer_mode().should_disable_sounds()
            && self.settings.with(|settings| {
                let configured = settings.disabled_sounds.get(sound.as_str()).copied();
                !settings.all_sounds_disabled && !configured.unwrap_or(is_default_disabled_sound(sound))
            })
    }

    pub fn set_all_sounds_disabled(&self, disabled: bool) {
        self.settings.update(|settings| settings.all_sounds_disabled = disabled);
        if disabled {
            self.stop_all_sounds();
        }
    }

    pub fn set_sound_type_enabled(&self, sound: SoundType, enabled: bool) {
        self.settings.update(|settings| {
            let disabled = &mut settings.disabled_sounds;
            if enabled && !is_default_disabled_sound(sound) {
                disabled.shift_remove(sound.as_str());
            } else {
                disabled.insert(sound.as_str().into(), !enabled);
            }
        });
    }

    pub fn get_master_volume(&self) -> f64 {
        self.settings.with(|settings| settings.master_volume)
    }

    pub fn set_master_volume(&self, value: f64) {
        self.settings.update(|settings| settings.master_volume = clamp_volume(value));
    }

    pub fn set_sound_override(&self, sound: SoundType, value: f64) {
        self.settings.update(|settings| {
            settings.sound_overrides.insert(sound.as_str().into(), clamp_volume(value));
        });
    }

    pub fn clear_sound_override(&self, sound: SoundType) {
        self.settings.update(|settings| {
            settings.sound_overrides.shift_remove(sound.as_str());
        });
    }

    pub fn clear_all_sound_overrides(&self) {
        self.settings.update(|settings| settings.sound_overrides.clear());
    }

    fn to_message(&self) -> preferences::SoundSettings {
        let settings = self.settings.get();
        preferences::SoundSettings {
            all_sounds_disabled: settings.all_sounds_disabled,
            master_volume: Some(settings.master_volume).filter(|volume| *volume != DEFAULT_MASTER_VOLUME),
            disabled_sounds: settings.disabled_sounds,
            sound_overrides: settings.sound_overrides,
            ..Default::default()
        }
    }

    fn apply_message(&self, message: &preferences::SoundSettings) {
        self.settings.set(SoundSettings {
            all_sounds_disabled: message.all_sounds_disabled,
            master_volume: message.master_volume.unwrap_or(DEFAULT_MASTER_VOLUME),
            disabled_sounds: message.disabled_sounds.clone(),
            sound_overrides: message.sound_overrides.clone(),
        });
    }
}

pub fn start() {
    let store = sound();
    persist("Sound").field("settings", &store.settings).field("syncAcrossDevices", &store.sync_across_devices).start();
    synced_field(field::SOUND, store, SoundStore::to_message, SoundStore::apply_message)
        .enabled(|| sound().sync_across_devices())
        .start();
    let stop = |disabled: bool, _: bool| {
        if disabled {
            sound().stop_all_sounds()
        }
    };
    std::mem::forget(rx::reaction(|| streamer_mode().should_disable_sounds(), stop));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_switched_off_is_not_heard() {
        let store = sound();
        let all = SoundPlayOptions::default();
        assert!(store.may_play(SoundType::Message, all));
        assert!(!store.may_play(SoundType::SameChannelMessage, all), "off until somebody switches it on");
        store.set_sound_type_enabled(SoundType::SameChannelMessage, true);
        store.set_sound_type_enabled(SoundType::Message, false);
        assert!(store.may_play(SoundType::SameChannelMessage, all) && !store.may_play(SoundType::Message, all));
        store.set_sound_type_enabled(SoundType::Message, true);
        assert_eq!(
            serde_json::to_string(&store.settings().disabled_sounds).unwrap(),
            r#"{"same-channel-message":false}"#
        );

        store.set_self_deafened_resolver(|| true);
        assert!(!store.may_play(SoundType::UserJoin, all) && store.may_play(SoundType::Mute, all));
        assert!(store.may_play(SoundType::UserJoin, SoundPlayOptions { bypass_self_deafened: true, ..all }));
    }

    #[test]
    fn one_of_a_group_at_a_time() {
        let store = sound();
        let play = |sound, ignore, now| {
            store.claim_cooldown(sound, SoundPlayOptions { ignore_group_cooldown: ignore, ..Default::default() }, now)
        };
        assert!(play(SoundType::Mute, false, 1000.0));
        assert!(!play(SoundType::Unmute, false, 1249.0));
        assert!(play(SoundType::UserJoin, false, 1249.0));
        assert!(play(SoundType::Unmute, true, 1249.0));
        assert!(!play(SoundType::Mute, false, 1498.0));
        assert!(play(SoundType::Mute, false, 1499.0));
    }

    #[test]
    fn goes_to_the_account_and_back() {
        let store = sound();
        assert_eq!(store.to_message().master_volume, None);
        store.set_master_volume(250.0);
        store.set_sound_override(SoundType::Deaf, 49.5);
        let sent = store.to_message();
        assert_eq!((sent.master_volume, sent.sound_overrides.get("deaf").copied()), (Some(200.0), Some(50.0)));
        let before = store.settings();
        store.settings.set(SoundSettings::default());
        store.apply_message(&sent);
        assert_eq!(store.settings(), before);
    }
}
