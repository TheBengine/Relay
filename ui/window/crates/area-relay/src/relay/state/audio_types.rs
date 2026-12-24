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
    pub fn is_on(&self, field: &str) -> bool {
        self.0.get(field).and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn voice_chain(&self) -> Self {
        Self(Rc::new(self.0.get("voice_chain").cloned().unwrap_or_default()))
    }
    /// `None` also when it is `null`.
    pub fn text(&self, field: &str) -> Option<Str> {
        self.0.get(field).and_then(Value::as_str).map(|text| text.to_string().into())
    }
}

/// What the core makes of the draft, for controls that stand for several settings.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AudioChoices {
    pub loss_recovery: Str,
    pub latency_mode: Str,
    /// Of 48,000 a second.
    pub packet_samples: f64,
    pub automatic_packets: bool,
    pub block_ms: f64,
    pub filter_ms: f64,
    pub automatic_sensitivity: bool,
    pub chain_preset: Str,
    /// A noise model's name, or `none`.
    pub noise: Str,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DelayPart {
    pub name: Str,
    #[serde(default)]
    pub ms: Option<f64>,
    #[serde(default)]
    pub min_ms: Option<f64>,
    #[serde(default)]
    pub max_ms: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DelayEstimate {
    pub label: Str,
    pub parts: Vec<DelayPart>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AudioSnapshot {
    pub draft: AudioSettings,
    pub dirty: bool,
    pub choices: AudioChoices,
    pub delay: DelayEstimate,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CatalogOption<V = Str> {
    pub value: V,
    pub label: Str,
    #[serde(default)]
    pub description: Option<Str>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NoiseModel {
    pub value: Str,
    pub label: Str,
    #[serde(default)]
    pub description: Str,
    pub delay_ms: f64,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NoiseCatalog {
    pub simple: Vec<CatalogOption>,
    pub models: Vec<NoiseModel>,
    pub compare_help: Str,
    pub fairness_help: Str,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LatencyMode {
    #[serde(flatten)]
    pub option: CatalogOption,
    #[serde(default)]
    pub min_ms: Option<f64>,
    #[serde(default)]
    pub max_ms: Option<f64>,
    #[serde(default)]
    pub step_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChainSlider {
    pub field: Str,
    pub label: Str,
    pub description: Str,
    pub min: f64,
    pub max: f64,
    pub unit: Str,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChainStage {
    pub id: Str,
    pub label: Str,
    pub description: Str,
    /// The field that turns it on.
    pub switch: Str,
    pub sliders: Vec<ChainSlider>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AudioCatalog {
    pub transmission: Vec<CatalogOption>,
    pub noise: NoiseCatalog,
    pub noise_strength: Vec<CatalogOption>,
    pub automatic_volume_models: Vec<CatalogOption>,
    pub latency_modes: Vec<LatencyMode>,
    pub latency_help: Str,
    pub packet_lengths: Vec<CatalogOption<f64>>,
    pub packet_help: Str,
    pub loss_recovery: Vec<CatalogOption>,
    pub chain_presets: Vec<CatalogOption>,
    pub chain_stages: Vec<ChainStage>,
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
    #[serde(default)]
    pub speaking: bool,
}

/// The answer to `audio.live`: nothing without a call or Listen to Myself.
#[derive(Clone, Debug, Deserialize)]
pub struct AudioLive {
    pub listening: bool,
    pub meter: Option<Meter>,
    /// How many dB each stage of the voice chain turns down now.
    pub chain_meters: Option<BTreeMap<Str, f64>>,
}

/// The measured voice round trip.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Route {
    pub rtt_ms: f64,
}

/// Live readings, pushed on topic `audio` while a page or call is open.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AudioLiveEvent {
    pub snapshot: Option<Rc<AudioSnapshot>>,
    pub meter: Option<Meter>,
    /// How many dB each stage of the voice chain turns down now.
    pub chain_meters: Option<BTreeMap<Str, f64>>,
    pub listening: Option<bool>,
    /// `None` when it is not told, `Some(None)` when there is none.
    #[serde(deserialize_with = "told")]
    pub route: Option<Option<Route>>,
}

fn told<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(from: D) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
}
