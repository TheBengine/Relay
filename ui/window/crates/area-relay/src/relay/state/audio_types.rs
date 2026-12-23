// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/AudioTypes.ts

//! The `audio.*` answers. Relay's sound settings stay JSON here: the page passes on what it does not know.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;
use view::Str;

/// A profile, or its `voice_chain`, read by the core's names.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct AudioSettings(Rc<Value>);
impl AudioSettings {
    pub fn number(&self, field: &str) -> f64 {
        self.0.get(field).and_then(Value::as_f64).unwrap_or(0.0)
    }
    /// `None` also when it is `null`.
    pub fn text(&self, field: &str) -> Option<Str> {
        self.0.get(field).and_then(Value::as_str).map(|text| text.to_string().into())
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AudioSnapshot {
    pub draft: AudioSettings,
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogOption {
    pub value: Str,
    pub label: Str,
    #[serde(default)]
    pub description: Option<Str>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AudioCatalog {
    pub transmission: Vec<CatalogOption>,
    /// A new profile's values, for the sliders' reset buttons.
    pub defaults: AudioSettings,
    pub limits: BTreeMap<String, (f64, f64)>,
}
impl AudioCatalog {
    pub fn limits_of(&self, field: &str) -> (f64, f64) {
        self.limits.get(field).copied().unwrap_or((0.0, 1.0))
    }
}

/// The microphone after processing, 0 to 1, and the level the gate opens at.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Meter {
    pub level: f64,
    #[serde(default)]
    pub open_level: Option<f64>,
}

/// Live readings, pushed on topic `audio` while a page or call is open.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AudioLiveEvent {
    pub snapshot: Option<Rc<AudioSnapshot>>,
    pub meter: Option<Meter>,
    pub listening: Option<bool>,
}
