// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayCallState.ts

use base::{Id, Str};
use host::relay::RelayError;
use rx::{batch, Obs};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RelayCallPhase {
    #[default]
    Idle,
    Ringing,
    Joining,
    Connecting,
    Connected,
    Paused,
}
/// Whether sound goes through: `Reconnecting` after it once did in this call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelaySound {
    Up,
    Connecting,
    Reconnecting,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RelayLineQuality {
    Good,
    Fair,
    Poor,
    #[default]
    Unknown,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RelayConnectionLine {
    pub headline: Str,
    pub quality: RelayLineQuality,
    pub explanation: Str,
}
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RelayWhisper {
    pub enabled: bool,
    pub key: Str,
    pub targets: Vec<Id>,
    pub ready: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RelayShareDefaults {
    pub application_audio: bool,
    pub layered: bool,
}

#[derive(Default)]
pub struct RelayCallState {
    phase: Obs<RelayCallPhase>,
    /// Sound has gone through since this call began.
    sound_was_up: Obs<bool>,
    muted: Obs<bool>,
    deafened: Obs<bool>,
    camera: Obs<bool>,
    sharing: Obs<bool>,
    encryption_paused: Obs<Option<Str>>,
    connection: Obs<Option<RelayConnectionLine>>,
    whisper: Obs<RelayWhisper>,
    priority: Obs<Vec<Id>>,
    hardware_screen: Obs<bool>,
    share: Obs<RelayShareDefaults>,
    error: Obs<Option<Str>>,
    started: Cell<bool>,
}

fn text(value: &Value, key: &str) -> Str {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned().into()
}
fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}
fn ids(value: &Value, key: &str) -> Vec<Id> {
    let list = value.get(key).and_then(Value::as_array);
    list.into_iter().flatten().filter_map(|id| id.as_str()?.parse().ok()).collect()
}
fn one_of<T: for<'a> Deserialize<'a> + Default>(value: &Value, key: &str) -> T {
    value.get(key).and_then(|value| T::deserialize(value).ok()).unwrap_or_default()
}

impl RelayCallState {
    /// Listens to Relay and asks for the present state once: the page may be new while the call goes on.
    pub fn start(&'static self) {
        if self.started.replace(true) {
            return;
        }
        host::relay::on_topic("call", |event| self.apply(event)).forever();
        crate::engine::own_media::invoke("call.state", json!({}));
    }

    pub fn phase(&self) -> RelayCallPhase {
        self.phase.get()
    }
    pub fn muted(&self) -> bool {
        self.muted.get()
    }
    pub fn deafened(&self) -> bool {
        self.deafened.get()
    }
    pub fn camera(&self) -> bool {
        self.camera.get()
    }
    pub fn sharing(&self) -> bool {
        self.sharing.get()
    }
    /// Why the sound stopped, while the encryption of the call is paused.
    pub fn encryption_paused(&self) -> Option<Str> {
        self.encryption_paused.get()
    }
    pub fn connection(&self) -> Option<RelayConnectionLine> {
        self.connection.get()
    }
    pub fn whisper(&self) -> RelayWhisper {
        self.whisper.get()
    }
    pub fn hardware_screen(&self) -> bool {
        self.hardware_screen.get()
    }
    pub fn share(&self) -> RelayShareDefaults {
        self.share.get()
    }
    pub fn error(&self) -> Option<Str> {
        self.error.get()
    }
    pub fn clear_error(&self) {
        self.error.set(None);
    }
    pub fn in_call(&self) -> bool {
        !matches!(self.phase(), RelayCallPhase::Idle | RelayCallPhase::Ringing)
    }
    /// What the call panel says. Relay pauses a call it repairs, so a pause is a break in the sound.
    pub fn sound(&self) -> RelaySound {
        if !self.in_call() || self.phase() == RelayCallPhase::Connected {
            RelaySound::Up
        } else if self.sound_was_up.get() {
            RelaySound::Reconnecting
        } else {
            RelaySound::Connecting
        }
    }
    pub fn is_priority(&self, user: Id) -> bool {
        self.priority.with(|users| users.contains(&user))
    }
    pub fn is_whisper_target(&self, user: Id) -> bool {
        self.whisper.with(|whisper| whisper.targets.contains(&user))
    }

    pub async fn set_priority(&self, user: Id, on: bool) -> Result<Value, RelayError> {
        host::relay::invoke("call.setPriority", &json!({ "userId": user, "on": on })).await
    }
    /// Whisper to these people while the whisper key is held; to nobody: no whispering.
    pub async fn whisper_to(&self, users: &[Id]) -> Result<Value, RelayError> {
        host::relay::invoke("call.setWhisperTargets", &json!({ "users": users })).await
    }

    #[cfg(test)]
    pub fn tell_phase(&self, phase: &str) {
        self.apply(&json!({ "type": "state", "phase": phase }));
    }
    fn apply(&self, event: &Value) {
        batch(|| match event.get("type").and_then(Value::as_str) {
            Some("state") => {
                let phase = one_of(event, "phase");
                self.phase.set(phase);
                self.muted.set(flag(event, "muted"));
                self.deafened.set(flag(event, "deafened"));
                self.camera.set(flag(event, "camera"));
                self.sharing.set(flag(event, "sharing"));
                self.encryption_paused.set(event.get("paused").and_then(Value::as_str).map(|text| text.to_owned().into()));
                match phase {
                    RelayCallPhase::Connected => self.sound_was_up.set(true),
                    RelayCallPhase::Idle | RelayCallPhase::Ringing => self.sound_was_up.set(false),
                    _ => {}
                }
                if phase == RelayCallPhase::Idle {
                    self.connection.set(None);
                }
            }
            Some("connection") => self.connection.set(Some(RelayConnectionLine {
                headline: text(event, "headline"),
                quality: one_of(event, "quality"),
                explanation: text(event, "explanation"),
            })),
            Some("extras") => {
                let whisper = event.get("whisper").unwrap_or(&Value::Null);
                self.whisper.set(RelayWhisper {
                    enabled: flag(whisper, "enabled"),
                    key: text(whisper, "key"),
                    targets: ids(whisper, "targets"),
                    ready: flag(whisper, "ready"),
                });
                self.priority.set(ids(event, "priority"));
                self.hardware_screen.set(flag(event, "hardwareScreen"));
                let share = event.get("share").unwrap_or(&Value::Null);
                self.share.set(RelayShareDefaults { application_audio: flag(share, "applicationAudio"), layered: flag(share, "layered") });
            }
            Some("error") => self.error.set(Some(text(event, "message")).filter(|text| !text.is_empty())),
            _ => {}
        });
    }
}

rx::store!(pub fn relay_call_state() -> RelayCallState = RelayCallState::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_after_sound_is_reconnecting() {
        let call = RelayCallState::default();
        let phase = |phase: &str| call.apply(&json!({ "type": "state", "phase": phase }));
        assert_eq!(call.sound(), RelaySound::Up);
        phase("connecting");
        assert_eq!(call.sound(), RelaySound::Connecting);
        phase("connected");
        assert_eq!(call.sound(), RelaySound::Up);
        phase("paused");
        assert_eq!(call.sound(), RelaySound::Reconnecting);
        phase("something new");
        assert_eq!((call.phase(), call.sound()), (RelayCallPhase::Idle, RelaySound::Up));
    }

    #[test]
    fn extras_are_read_with_care() {
        let call = RelayCallState::default();
        call.apply(&json!({ "type": "extras", "whisper": { "enabled": true, "key": "V", "targets": ["7", 8, "x"] }, "priority": ["9"] }));
        assert_eq!(call.whisper().targets, vec![Id(7)]);
        assert!(call.is_priority(Id(9)) && !call.whisper().ready);
    }
}
