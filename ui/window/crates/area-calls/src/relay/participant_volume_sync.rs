// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayParticipantVolume.ts

use crate::engine::connection::connection;
use crate::state::participant_volume::participant_volume;
use base::Id;
use host::relay::invoke;
use rx::untracked;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use ::state::{users, voice_states};

#[derive(Deserialize)]
struct Saved {
    #[serde(default)]
    volumes: BTreeMap<Id, Value>,
}

/// Carries the volume of each person to Relay's engine, and starts the slider from what Relay saved.
#[derive(Default)]
pub struct ParticipantVolumeSync {
    /// What Relay holds for the people it was asked about.
    relay: RefCell<BTreeMap<Id, f64>>,
    asked: RefCell<BTreeSet<Id>>,
    applying: Cell<bool>,
}

/// Relay's volume, 0 to 2, for a percent of the slider.
fn relay_volume(percent: f64, muted: bool) -> f64 {
    if muted { 0.0 } else { (percent / 100.0).clamp(0.0, 2.0) }
}

impl ParticipantVolumeSync {
    /// Asks for the saved volume of anybody new in the call.
    fn learn(&'static self, people: Vec<Id>) {
        let fresh: Vec<Id> = people.into_iter().filter(|user| self.asked.borrow_mut().insert(*user)).collect();
        if fresh.is_empty() {
            return;
        }
        view::spawn(async move {
            let Ok(saved) = invoke::<Saved>("call.userVolumes", &json!({ "users": &fresh })).await else {
                fresh.iter().for_each(|user| {
                    self.asked.borrow_mut().remove(user);
                });
                return;
            };
            self.applying.set(true);
            for user in fresh {
                let volume = saved.volumes.get(&user).and_then(Value::as_f64).map_or(1.0, |volume| volume.clamp(0.0, 2.0));
                self.relay.borrow_mut().insert(user, volume);
                // Muting somebody only here stays as it is.
                let percent = (volume * 100.0).round();
                if percent != untracked(|| participant_volume().volume(user)).round() {
                    participant_volume().set_volume(user, percent);
                }
            }
            self.applying.set(false);
            untracked(|| self.push());
        });
    }

    fn push(&'static self) {
        // Every change counts, also when nobody was known yet.
        participant_volume().follow();
        let known: Vec<(Id, f64)> = self.relay.borrow().iter().map(|(user, volume)| (*user, *volume)).collect();
        for (user, at_relay) in known {
            let volumes = participant_volume();
            let want = relay_volume(volumes.volume(user), volumes.is_muted(user));
            if self.applying.get() || (at_relay - want).abs() < 0.005 {
                continue;
            }
            self.relay.borrow_mut().insert(user, want);
            view::spawn(async move {
                if invoke::<Value>("call.setUserVolume", &json!({ "userId": user, "volume": want })).await.is_err() {
                    // They left the server: asked about again the next time.
                    self.relay.borrow_mut().remove(&user);
                    self.asked.borrow_mut().remove(&user);
                }
            });
        }
    }
}

rx::store!(fn participant_volume_sync() -> ParticipantVolumeSync = ParticipantVolumeSync::default(););

pub fn start() {
    if !host::relay::is_connected() {
        return;
    }
    rx::autorun(|| {
        let call = connection().state();
        let Some(channel) = call.channel.filter(|_| call.connected) else { return };
        let own = users().current_user_id();
        let people = voice_states().get_all_voice_states_in_channel(call.guild, channel);
        let people: BTreeSet<Id> = people.iter().map(|state| state.user_id).filter(|user| Some(*user) != own).collect();
        participant_volume_sync().learn(people.into_iter().collect());
    })
    .forever();
    rx::autorun(|| participant_volume_sync().push()).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_muted_person_is_at_nothing() {
        assert_eq!(relay_volume(150.0, false), 1.5);
        assert_eq!(relay_volume(900.0, false), 2.0);
        assert_eq!(relay_volume(150.0, true), 0.0);
    }
}
