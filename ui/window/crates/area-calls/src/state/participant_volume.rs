// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/{ParticipantVolume.ts, EntranceSoundListenerPrefs.ts}; Relay's own engine plays
// the sound, so what these volumes do to the page's tracks is left out

use super::voice_settings::clamp_voice_volume_percent;
use crate::engine::connection::connection;
use base::{Id, Str};
use host::storage::app;
use rx::{Obs, ObsMap};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stored {
    volumes: BTreeMap<Id, f64>,
    local_mutes: BTreeMap<Id, bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    output_volume_recalibrated_v1: bool,
}

/// How loud somebody is for this person alone, in percent up to 200.
pub struct VolumeOfPeople {
    key: &'static str,
    stored: Obs<Stored>,
}
impl VolumeOfPeople {
    fn new(key: &'static str) -> Self {
        Self { key, stored: Obs::new(app().get_json(key).unwrap_or_default()) }
    }
    fn change(&self, change: impl FnOnce(&mut Stored)) {
        self.stored.update(change);
        rx::untracked(|| self.stored.with(|stored| app().set_json(self.key, stored)));
    }
    /// Runs the reader again on any change.
    pub fn follow(&self) {
        self.stored.with(|_| ());
    }
    pub fn volume(&self, user: Id) -> f64 {
        clamp_voice_volume_percent(self.stored.with(|stored| stored.volumes.get(&user).copied()).unwrap_or(100.0))
    }
    pub fn set_volume(&self, user: Id, percent: f64) {
        self.change(|stored| {
            stored.volumes.insert(user, clamp_voice_volume_percent(percent));
        });
    }
    pub fn is_muted(&self, user: Id) -> bool {
        self.stored.with(|stored| stored.local_mutes.get(&user).copied()).unwrap_or(false)
    }
    pub fn set_muted(&self, user: Id, muted: bool) {
        self.change(|stored| {
            stored.local_mutes.insert(user, muted);
        });
    }
}

rx::store!(pub fn participant_volume() -> VolumeOfPeople = {
    let people = VolumeOfPeople::new("ParticipantVolume");
    if !rx::untracked(|| people.stored.with(|stored| stored.output_volume_recalibrated_v1)) {
        people.change(|stored| {
            stored.volumes.values_mut().filter(|volume| **volume > 100.0).for_each(|volume| *volume = 100.0);
            stored.output_volume_recalibrated_v1 = true;
        });
    }
    people
};);

// Of the sound somebody plays on coming into a call.
rx::store!(pub fn entrance_sound_listener_prefs() -> VolumeOfPeople = VolumeOfPeople::new("EntranceSoundListenerPrefs"););

/// Volumes of single devices, for as long as the call lasts: by this computer's connection and theirs.
#[derive(Default)]
pub struct ConnectionVolumes(ObsMap<(Str, Str), f64>);
impl ConnectionVolumes {
    pub fn get(&self, of: &Str) -> f64 {
        let Some(own) = connection().connection_id() else { return 100.0 };
        self.0.get(&(own, of.clone())).unwrap_or(100.0)
    }
    pub fn set(&self, of: &Str, percent: f64) {
        if let Some(own) = rx::untracked(|| connection().connection_id()) {
            self.0.insert((own, of.clone()), clamp_voice_volume_percent(percent));
        }
    }
}
rx::store!(pub fn connection_volumes() -> ConnectionVolumes = ConnectionVolumes::default(););
