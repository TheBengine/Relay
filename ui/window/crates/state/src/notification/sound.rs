// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Sound.ts and commands/SoundCommands.ts

//! When a sound is due. Relay's core plays it (`relay::relay_sounds`), so the waiting, volumes and files that the source
//! has for a plain browser are left out.

use crate::relay::relay_sounds;
use crate::streamer_mode;
use base::Str;
use host::synced::preferences::SoundSettings;
use host::synced::{field, synced_field};
use indexmap::IndexMap;
use rx::{reaction, untracked, Obs};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// `SoundType`
pub mod sound_type {
    pub const DEAF: &str = "deaf";
    pub const UNDEAF: &str = "undeaf";
    pub const MUTE: &str = "mute";
    pub const UNMUTE: &str = "unmute";
    pub const MESSAGE: &str = "message";
    pub const DIRECT_MESSAGE: &str = "direct-message";
    pub const SAME_CHANNEL_MESSAGE: &str = "same-channel-message";
    pub const INCOMING_RING: &str = "incoming-ring";
    pub const USER_JOIN: &str = "user-join";
    pub const USER_LEAVE: &str = "user-leave";
    pub const USER_MOVE: &str = "user-move";
    pub const VIEWER_JOIN: &str = "viewer-join";
    pub const VIEWER_LEAVE: &str = "viewer-leave";
    pub const VOICE_DISCONNECT: &str = "voice-disconnect";
    pub const CAMERA_ON: &str = "camera-on";
    pub const CAMERA_OFF: &str = "camera-off";
    pub const SCREEN_SHARE_START: &str = "screen-share-start";
    pub const SCREEN_SHARE_STOP: &str = "screen-share-stop";
}
use sound_type::*;

const DEFAULT_MASTER_VOLUME: f64 = 100.0;
const MAX_VOLUME_PERCENT: f64 = 200.0;
const DEAFEN_SUPPRESSED_SOUND_TYPES: &[&str] = &[USER_JOIN, USER_LEAVE, USER_MOVE, VIEWER_JOIN, VIEWER_LEAVE];

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SoundPlayOptions {
    pub bypass_self_deafened: bool,
    pub ignore_group_cooldown: bool,
}

/// Which sounds do not follow each other at once, and for how many milliseconds.
fn one_shot_policy(sound: &str) -> (&str, f64) {
    match sound {
        MESSAGE | DIRECT_MESSAGE | SAME_CHANNEL_MESSAGE => ("message-notification", 900.0),
        USER_JOIN | USER_LEAVE | USER_MOVE => ("voice-presence", 900.0),
        VIEWER_JOIN | VIEWER_LEAVE => ("stream-viewer-presence", 900.0),
        MUTE | UNMUTE | DEAF | UNDEAF => ("voice-control", 250.0),
        CAMERA_ON | CAMERA_OFF | SCREEN_SHARE_START | SCREEN_SHARE_STOP => ("voice-media", 350.0),
        VOICE_DISCONNECT => ("voice-disconnect", 750.0),
        other => (other, 450.0),
    }
}

fn clamp_volume(value: f64) -> f64 {
    value.round().clamp(0.0, MAX_VOLUME_PERCENT)
}

type Resolver = Rc<dyn Fn() -> bool>;

pub struct SoundStore {
    all_sounds_disabled: Obs<bool>,
    disabled_sounds: Obs<Rc<IndexMap<Str, bool>>>,
    master_volume: Obs<f64>,
    sound_overrides: Obs<Rc<IndexMap<Str, f64>>>,
    incoming_call_active: Obs<bool>,
    self_deafened: RefCell<Option<Resolver>>,
    last_played_by_group: RefCell<HashMap<Str, f64>>,
}

impl Default for SoundStore {
    fn default() -> Self {
        Self {
            all_sounds_disabled: Obs::default(),
            disabled_sounds: Obs::default(),
            master_volume: Obs::new(DEFAULT_MASTER_VOLUME),
            sound_overrides: Obs::default(),
            incoming_call_active: Obs::default(),
            self_deafened: RefCell::default(),
            last_played_by_group: RefCell::default(),
        }
    }
}

impl SoundStore {
    pub fn all_sounds_disabled(&self) -> bool {
        self.all_sounds_disabled.get()
    }
    pub fn incoming_call_active(&self) -> bool {
        self.incoming_call_active.get()
    }

    pub fn set_self_deafened_resolver(&self, resolver: impl Fn() -> bool + 'static) {
        self.self_deafened.replace(Some(Rc::new(resolver)));
    }

    /// `SettingsUtils.isSoundDisabled`, as the settings show it.
    pub fn is_sound_disabled(&self, sound: &str) -> bool {
        self.disabled_sounds.with(|disabled| disabled.get(sound).copied()).unwrap_or(sound == SAME_CHANNEL_MESSAGE)
    }

    fn is_due(&self, sound: &str, options: SoundPlayOptions) -> bool {
        untracked(|| {
            if streamer_mode().should_disable_sounds() {
                return false;
            }
            if !options.bypass_self_deafened && DEAFEN_SUPPRESSED_SOUND_TYPES.contains(&sound) {
                let resolver = self.self_deafened.borrow().clone();
                if resolver.is_some_and(|resolver| resolver()) {
                    return false;
                }
            }
            !self.all_sounds_disabled.get() && !self.is_sound_disabled(sound)
        })
    }

    pub fn play_sound(&self, sound: &str, looped: bool, options: SoundPlayOptions) {
        if self.is_due(sound, options) {
            relay_sounds::play(sound, looped);
        }
    }

    /// Whether it was played.
    pub fn play_one_shot_sound_immediately(&self, sound: &str, options: SoundPlayOptions) -> bool {
        if !self.is_due(sound, options) {
            return false;
        }
        let (group, cooldown) = one_shot_policy(sound);
        let now = host::timers::now();
        let last = self.last_played_by_group.borrow().get(group).copied();
        if !options.ignore_group_cooldown && last.is_some_and(|last| now < last + cooldown) {
            return false;
        }
        relay_sounds::play(sound, false);
        self.last_played_by_group.borrow_mut().insert(group.to_owned().into(), now);
        true
    }

    pub fn stop_sound(&self, sound: &str) {
        relay_sounds::stop(Some(sound));
    }

    pub fn stop_all_sounds(&self) {
        relay_sounds::stop(None);
        self.incoming_call_active.set(false);
    }

    pub fn start_incoming_ring(&self) {
        self.incoming_call_active.set(true);
        self.play_sound(INCOMING_RING, true, SoundPlayOptions::default());
    }

    pub fn stop_incoming_ring(&self) {
        self.stop_sound(INCOMING_RING);
        self.incoming_call_active.set(false);
    }

    pub fn set_all_sounds_disabled(&self, disabled: bool) {
        self.all_sounds_disabled.set(disabled);
        if disabled {
            self.stop_all_sounds();
        }
    }

    pub fn set_sound_enabled(&self, sound: &str, enabled: bool) {
        let mut sounds = (*self.disabled_sounds.get_untracked()).clone();
        match (enabled, sound == SAME_CHANNEL_MESSAGE) {
            (true, false) => drop(sounds.shift_remove(sound)),
            _ => drop(sounds.insert(sound.to_owned().into(), !enabled)),
        }
        self.disabled_sounds.set(Rc::new(sounds));
    }

    pub fn get_master_volume(&self) -> f64 {
        self.master_volume.get()
    }
    pub fn set_master_volume(&self, value: f64) {
        self.master_volume.set(clamp_volume(value));
    }
    pub fn get_sound_override(&self, sound: &str) -> Option<f64> {
        self.sound_overrides.with(|overrides| overrides.get(sound).copied())
    }
    pub fn set_sound_override(&self, sound: &str, value: f64) {
        let mut overrides = (*self.sound_overrides.get_untracked()).clone();
        overrides.insert(sound.to_owned().into(), clamp_volume(value));
        self.sound_overrides.set(Rc::new(overrides));
    }
    pub fn clear_sound_override(&self, sound: &str) {
        let mut overrides = (*self.sound_overrides.get_untracked()).clone();
        if overrides.shift_remove(sound).is_some() {
            self.sound_overrides.set(Rc::new(overrides));
        }
    }
    pub fn clear_all_sound_overrides(&self) {
        self.sound_overrides.set(Rc::default());
    }
}

fn to_message(store: &SoundStore) -> SoundSettings {
    let volume = store.master_volume.get();
    SoundSettings {
        all_sounds_disabled: store.all_sounds_disabled.get(),
        master_volume: (volume != DEFAULT_MASTER_VOLUME).then_some(volume),
        disabled_sounds: (*store.disabled_sounds.get()).clone(),
        sound_overrides: (*store.sound_overrides.get()).clone(),
        ..Default::default()
    }
}

fn apply_message(store: &SoundStore, message: &SoundSettings) {
    store.all_sounds_disabled.set(message.all_sounds_disabled);
    store.master_volume.set(message.master_volume.unwrap_or(DEFAULT_MASTER_VOLUME));
    store.disabled_sounds.set(Rc::new(message.disabled_sounds.clone()));
    store.sound_overrides.set(Rc::new(message.sound_overrides.clone()));
}

pub fn play_sound(sound: &str) {
    crate::sound().play_sound(sound, false, SoundPlayOptions::default());
}

pub fn play_sound_bypassing_self_deafened(sound: &str) {
    crate::sound().play_sound(sound, false, SoundPlayOptions { bypass_self_deafened: true, ..Default::default() });
}

pub fn play_one_shot_sound_immediately_bypassing_self_deafened(sound: &str, ignore_group_cooldown: bool) -> bool {
    crate::sound().play_one_shot_sound_immediately(sound, SoundPlayOptions { bypass_self_deafened: true, ignore_group_cooldown })
}

pub fn start() {
    let store = sound();
    synced_field(field::SOUND, store, to_message, apply_message).start();
    reaction(|| streamer_mode().should_disable_sounds(), |disabled, _| if disabled { sound().stop_all_sounds() }).forever();
}

rx::store!(pub fn sound() -> SoundStore = SoundStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_become_the_message_and_back() {
        let store = SoundStore::default();
        store.set_master_volume(140.4);
        store.set_sound_enabled(SAME_CHANNEL_MESSAGE, true);
        store.set_sound_enabled(MUTE, false);
        store.set_sound_override(MESSAGE, 300.0);
        let message = to_message(&store);
        let other = SoundStore::default();
        assert!(other.is_sound_disabled(SAME_CHANNEL_MESSAGE) && !other.is_sound_disabled(MUTE));
        apply_message(&other, &message);
        assert!(!other.is_sound_disabled(SAME_CHANNEL_MESSAGE) && other.is_sound_disabled(MUTE));
        assert_eq!((other.get_master_volume(), other.get_sound_override(MESSAGE)), (140.0, Some(200.0)));
        other.set_sound_enabled(MUTE, true);
        assert!(!to_message(&other).disabled_sounds.contains_key(MUTE));
    }

    #[test]
    fn deafened_people_do_not_hear_others_come() {
        let store = SoundStore::default();
        store.set_self_deafened_resolver(|| true);
        assert!(!store.play_one_shot_sound_immediately(USER_JOIN, SoundPlayOptions::default()));
        let bypass = SoundPlayOptions { bypass_self_deafened: true, ..Default::default() };
        assert!(store.play_one_shot_sound_immediately(USER_JOIN, bypass));
        assert!(!store.play_one_shot_sound_immediately(USER_LEAVE, bypass), "too soon after the other");
    }
}
