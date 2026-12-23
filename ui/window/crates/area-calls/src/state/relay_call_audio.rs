// SPDX-License-Identifier: AGPL-3.0-or-later
// From ui/fluxer/relay/voice/RelayCallAudio.ts

// The volumes, noise filter, push-to-talk and level in the menus of a call. Relay's sound runs outside the page with saved
// settings of its own: the menus show those, and each change is used and saved at once.

use base::Str;
use host::log::Logger;
use host::relay::{invoke, RelayError};
use rx::Obs;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::cell::{Cell, RefCell};

const LOGGER: Logger = Logger::new("RelayCallAudio");
/// A slider that is being dragged tells Relay this often.
const DRAG_STEP_MS: f64 = 120.0;
const PUSH_TO_TALK: &str = "push_to_talk";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelayVolume {
    Microphone,
    Playback,
}
impl RelayVolume {
    const fn name(self) -> &'static str {
        match self {
            Self::Microphone => "microphone_gain",
            Self::Playback => "playback_volume",
        }
    }
    /// The highest percentage, as on the settings page.
    pub const fn max_percent(self) -> f64 {
        match self {
            Self::Microphone => 400.0,
            Self::Playback => 200.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Saved {
    microphone_gain: f64,
    playback_volume: f64,
    noise_suppression: bool,
    noise_model: Str,
    transmission: Str,
}
#[derive(Deserialize)]
struct Snapshot {
    saved: Saved,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NoiseChoice {
    pub value: Str,
    pub label: Str,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Noise {
    simple: Vec<NoiseChoice>,
    models: Vec<NoiseChoice>,
}
#[derive(Deserialize)]
struct Catalog {
    noise: Noise,
}

pub struct RelayCallAudio {
    saved: Obs<Option<Saved>>,
    noise: Obs<Option<Noise>>,
    waiting: RefCell<Map<String, Value>>,
    sending: Cell<bool>,
    without_push_to_talk: RefCell<Str>,
}
impl Default for RelayCallAudio {
    fn default() -> Self {
        Self {
            saved: Obs::new(None),
            noise: Obs::new(None),
            waiting: RefCell::default(),
            sending: Cell::new(false),
            without_push_to_talk: RefCell::new("voice_activation".into()),
        }
    }
}

impl RelayCallAudio {
    /// Reads what is saved; called whenever a menu opens.
    pub fn refresh(&'static self) {
        let warn = |error: RelayError| LOGGER.warn(format!("Could not read the sound settings: {error}"));
        view::spawn(async move {
            match invoke::<Snapshot>("audio.settings.get", &json!({})).await {
                Ok(snapshot) => self.accept(snapshot),
                Err(error) => warn(error),
            }
        });
        if rx::untracked(|| self.noise.with(Option::is_some)) {
            return;
        }
        view::spawn(async move {
            match invoke::<Catalog>("audio.catalog", &json!({})).await {
                Ok(catalog) => self.noise.set(Some(catalog.noise)),
                Err(error) => warn(error),
            }
        });
    }
    /// An older answer must not pull a slider back while it is dragged.
    fn accept(&self, snapshot: Snapshot) {
        if !self.sending.get() {
            self.show(snapshot.saved);
        }
    }
    fn show(&self, saved: Saved) {
        if saved.transmission != PUSH_TO_TALK {
            *self.without_push_to_talk.borrow_mut() = saved.transmission.clone();
        }
        self.saved.set(Some(saved));
    }

    pub fn percent(&self, volume: RelayVolume) -> f64 {
        let value = self.saved.with(|saved| {
            saved.as_ref().map(|saved| match volume {
                RelayVolume::Microphone => saved.microphone_gain,
                RelayVolume::Playback => saved.playback_volume,
            })
        });
        (value.unwrap_or(1.0) * 100.0).round()
    }
    /// Shows it at once. `true`: somebody has to send it now.
    fn put_volume(&self, volume: RelayVolume, percent: f64) -> bool {
        let percent = percent.round();
        let Some(mut saved) = rx::untracked(|| self.saved.get()) else { return false };
        if percent == rx::untracked(|| self.percent(volume)) {
            return false;
        }
        match volume {
            RelayVolume::Microphone => saved.microphone_gain = percent / 100.0,
            RelayVolume::Playback => saved.playback_volume = percent / 100.0,
        }
        self.saved.set(Some(saved));
        self.waiting.borrow_mut().insert(volume.name().into(), (percent / 100.0).into());
        !self.sending.replace(true)
    }
    pub fn set_volume(&'static self, volume: RelayVolume, percent: f64) {
        if !self.put_volume(volume, percent) {
            return;
        }
        view::spawn(async {
            loop {
                let settings = self.waiting.take();
                if settings.is_empty() {
                    break;
                }
                if let Err(error) = invoke::<Value>("audio.quick.patch", &json!({ "settings": settings })).await {
                    LOGGER.error(format!("Could not change the sound settings: {error}"));
                    break;
                }
                host::timers::sleep(DRAG_STEP_MS).await;
            }
            self.waiting.take();
            self.sending.set(false);
            self.refresh();
        });
    }

    pub fn noise_choice(&self) -> Str {
        self.saved.with(|saved| match saved {
            None => "".into(),
            Some(saved) if saved.noise_suppression => saved.noise_model.clone(),
            Some(_) => "none".into(),
        })
    }
    /// Enhanced and None, and the comparison model of someone who chose one.
    pub fn noise_choices(&self) -> Vec<NoiseChoice> {
        let chosen = self.noise_choice();
        let noise = self.noise.get().unwrap_or_default();
        let is_simple = noise.simple.iter().any(|choice| choice.value == chosen);
        let other = noise.models.into_iter().find(|choice| !is_simple && choice.value == chosen);
        noise.simple.into_iter().chain(other).collect()
    }
    pub fn set_noise(&'static self, noise: &Str) {
        self.change(json!({ "choices": { "noise": noise } }));
    }

    pub fn push_to_talk(&self) -> bool {
        self.saved.with(|saved| saved.as_ref().is_some_and(|saved| saved.transmission == PUSH_TO_TALK))
    }
    /// Off goes back to what was used before, also "Always on".
    pub fn set_push_to_talk(&'static self, on: bool) {
        let transmission = if on { PUSH_TO_TALK.into() } else { self.without_push_to_talk.borrow().clone() };
        self.change(json!({ "settings": { "transmission": transmission } }));
    }

    /// How strong the microphone is in the call (RMS), 0 while muted.
    pub async fn level(&self) -> Result<f64, RelayError> {
        invoke::<Value>("audio.level", &json!({})).await.map(|level| level.as_f64().unwrap_or(0.0))
    }

    fn change(&'static self, change: Value) {
        view::spawn(async move {
            match invoke::<Snapshot>("audio.quick.patch", &change).await {
                Ok(snapshot) => self.accept(snapshot),
                Err(error) => LOGGER.error(format!("Could not change the sound settings: {error}")),
            }
        });
    }
}

rx::store!(pub fn relay_call_audio() -> RelayCallAudio = RelayCallAudio::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn audio(changes: &[(&str, Value)]) -> RelayCallAudio {
        let mut saved = json!({ "microphone_gain": 1.3, "playback_volume": 1, "noise_suppression": true, "noise_model": "enhanced",
            "transmission": "continuous" });
        changes.iter().for_each(|(name, value)| saved[*name] = value.clone());
        let audio = RelayCallAudio::default();
        audio.accept(Snapshot::deserialize(json!({ "saved": saved })).unwrap());
        let choice = |value: &str| json!({ "value": value, "label": value, "extra": 1 });
        let noise = json!({ "simple": [choice("enhanced"), choice("none")], "models": [choice("enhanced"), choice("gtcrn")] });
        audio.noise.set(Some(Noise::deserialize(noise).unwrap()));
        audio
    }

    #[test]
    fn shows_what_relay_has_saved_and_sends_nothing_by_itself() {
        assert!(!RelayCallAudio::default().put_volume(RelayVolume::Microphone, 50.0));
        let audio = audio(&[]);
        assert!(!audio.put_volume(RelayVolume::Microphone, 130.0));
        assert_eq!((audio.percent(RelayVolume::Microphone), audio.percent(RelayVolume::Playback)), (130.0, 100.0));
        assert_eq!((audio.noise_choice().as_str(), audio.push_to_talk()), ("enhanced", false));
        assert_eq!(audio.without_push_to_talk.borrow().as_str(), "continuous");
    }

    #[test]
    fn a_dragged_slider_waits_with_its_last_step() {
        let audio = audio(&[]);
        assert!(audio.put_volume(RelayVolume::Microphone, 120.0));
        assert_eq!(Value::from(audio.waiting.take()), json!({ "microphone_gain": 1.2 }));
        assert!((80..120).rev().all(|percent| !audio.put_volume(RelayVolume::Microphone, f64::from(percent))));
        assert_eq!(Value::from(audio.waiting.take()), json!({ "microphone_gain": 0.8 }));
        audio.accept(Snapshot { saved: Saved { microphone_gain: 1.2, ..rx::untracked(|| audio.saved.get()).unwrap() } });
        assert_eq!(audio.percent(RelayVolume::Microphone), 80.0);
    }

    #[test]
    fn a_comparison_model_stays_in_the_list() {
        let names = |audio: &RelayCallAudio| audio.noise_choices().iter().map(|choice| choice.value.to_string()).collect::<Vec<_>>();
        assert_eq!(names(&audio(&[("noise_model", "gtcrn".into())])), ["enhanced", "none", "gtcrn"]);
        assert_eq!(names(&audio(&[("noise_suppression", false.into())])), ["enhanced", "none"]);
    }
}
