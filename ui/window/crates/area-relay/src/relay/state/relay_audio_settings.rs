// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/RelayAudioSettings.ts

//! Relay's voice settings: the saved profile, the draft being edited and the live readings. All audio runs in the core.

use super::audio_types::{AudioCatalog, AudioLive, AudioLiveEvent, AudioSnapshot, Meter, Route};
use host::relay::{self, RelayError};
use host::timers::Timer;
use host::Subscription;
use rx::Obs;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use view::{dom, Str};

const METER_EVERY_MS: f64 = 80.0;
const METER_FALL: f64 = 0.04;

pub struct RelayAudioSettings {
    snapshot: Obs<Option<Rc<AudioSnapshot>>>,
    catalog: Obs<Option<Rc<AudioCatalog>>>,
    meter: Obs<Option<Meter>>,
    chain_meters: Obs<Rc<BTreeMap<Str, f64>>>,
    listening: Obs<bool>,
    route: Obs<Option<Route>>,
    /// The last refusal, shown under the control that caused it.
    error: Obs<Option<RelayError>>,
    busy: Obs<bool>,
    live: RefCell<Option<Subscription>>,
    watching: RefCell<Option<MeterWatch>>,
}

rx::store! {
    pub fn relay_audio() -> RelayAudioSettings = RelayAudioSettings {
        snapshot: Obs::new(None),
        catalog: Obs::new(None),
        meter: Obs::new(None),
        chain_meters: Obs::new(Rc::default()),
        listening: Obs::new(false),
        route: Obs::new(None),
        error: Obs::new(None),
        busy: Obs::new(false),
        live: RefCell::new(None),
        watching: RefCell::new(None),
    };
}

/// Asks for the levels until it is dropped.
struct MeterWatch {
    _timer: Timer,
    stopped: Rc<Cell<bool>>,
}
impl Drop for MeterWatch {
    fn drop(&mut self) {
        self.stopped.set(true);
    }
}

impl RelayAudioSettings {
    /// When a page that shows them opens. Safe to call again.
    pub fn open(&'static self) {
        self.live.borrow_mut().get_or_insert_with(|| {
            relay::on_topic("audio", |value| {
                if value.is_null() {
                    // Something outside this page changed the settings: read them again.
                    view::spawn(self.run("audio.settings.get", Value::Null));
                    return;
                }
                if let Ok(event) = AudioLiveEvent::deserialize(value) {
                    self.told(event);
                }
            })
        });
        self.watching.borrow_mut().get_or_insert_with(|| self.watch_meter());
        view::spawn(async {
            if let Ok(snapshot) = relay::invoke("audio.settings.get", &()).await {
                self.snapshot.set(Some(snapshot));
            }
        });
        if self.catalog.get_untracked().is_none() {
            view::spawn(async {
                if let Ok(catalog) = relay::invoke("audio.catalog", &()).await {
                    self.catalog.set(Some(catalog));
                }
            });
        }
    }

    /// When it closes: changes that were not saved are dropped.
    pub fn close(&'static self) {
        self.watching.take();
        self.meter.set(None);
        view::spawn(async {
            if self.listening.get_untracked() {
                self.stop_listening().await;
            }
            if self.snapshot.get_untracked().is_some_and(|snapshot| snapshot.dirty) {
                self.run("audio.settings.discard", Value::Null).await;
            }
            self.live.take();
        });
    }

    /// Reads the levels while the page is open and can be seen.
    fn watch_meter(&'static self) -> MeterWatch {
        let stopped = Rc::new(Cell::new(false));
        let asking = Rc::new(Cell::new(false));
        let gone = stopped.clone();
        let timer = Timer::every(METER_EVERY_MS, move || {
            if asking.get() || dom::document().hidden() {
                return;
            }
            asking.set(true);
            let (asking, gone) = (asking.clone(), gone.clone());
            view::spawn(async move {
                let answer = relay::invoke::<AudioLive>("audio.live", &()).await;
                asking.set(false);
                if let (Ok(live), false) = (answer, gone.get()) {
                    self.show_live(live);
                }
            });
        });
        MeterWatch { _timer: timer, stopped }
    }

    fn show_live(&self, live: AudioLive) {
        // Rises at once and falls slowly, so short words can be seen.
        let before = self.meter.get_untracked().map_or(0.0, |meter| meter.level);
        let meter = live.meter.map(|meter| Meter { level: meter.level.max(before - METER_FALL), ..meter });
        rx::batch(|| {
            self.listening.set(live.listening);
            self.chain_meters.set(Rc::new(live.chain_meters.unwrap_or_default()));
            self.meter.set(meter);
        });
    }

    fn told(&self, event: AudioLiveEvent) {
        rx::batch(|| {
            if let Some(snapshot) = event.snapshot {
                self.snapshot.set(Some(snapshot));
            }
            if let Some(meter) = event.meter {
                self.meter.set(Some(meter));
            }
            if let Some(meters) = event.chain_meters {
                self.chain_meters.set(Rc::new(meters));
            }
            if let Some(route) = event.route {
                self.route.set(route);
            }
            if let Some(listening) = event.listening {
                self.listening.set(listening);
            }
        });
    }

    /// Changes the draft: `{"microphone_gain": 1.5}`.
    pub fn set(&'static self, settings: Value) {
        view::spawn(async move { self.run("audio.settings.patch", json!({"settings": settings})).await });
    }

    /// Chooses for the draft what stands for several settings, see `AudioChoices`.
    pub fn choose(&'static self, choices: Value) {
        view::spawn(async move { self.run("audio.settings.patch", json!({"choices": choices})).await });
    }
    pub fn choose_preset(&'static self, preset: Str) {
        view::spawn(async move { self.run("audio.chain.preset", json!({"preset": preset})).await });
    }
    pub fn discard(&'static self) {
        view::spawn(self.run("audio.settings.discard", Value::Null));
    }
    /// Everything as in a new profile.
    pub fn reset(&'static self) {
        view::spawn(self.run("audio.settings.reset", Value::Null));
    }

    pub async fn save(&self) {
        self.run("audio.settings.save", Value::Null).await;
    }

    pub async fn stop_listening(&self) {
        self.ask("audio.listen.stop", Value::Null).await;
        self.listening.set(false);
    }

    /// Hearing oneself, on or off.
    pub fn toggle_listening(&'static self) {
        view::spawn(async {
            if self.listening.get_untracked() {
                self.stop_listening().await;
            } else {
                self.ask("audio.listen.start", Value::Null).await;
                self.listening.set(true);
            }
        });
    }

    /// Asks, and shows a refusal.
    async fn ask(&self, method: &'static str, params: Value) -> Option<Value> {
        self.busy.set(true);
        let answer = relay::invoke::<Value>(method, &params).await;
        rx::batch(|| {
            self.busy.set(false);
            self.error.set(answer.as_ref().err().cloned());
        });
        answer.ok()
    }

    /// The same for what answers with the settings.
    async fn run(&self, method: &'static str, params: Value) {
        let answer = self.ask(method, params).await;
        if let Some(Ok(snapshot)) = answer.map(serde_json::from_value) {
            self.snapshot.set(Some(snapshot));
        }
    }

    pub fn snapshot(&self) -> Option<Rc<AudioSnapshot>> {
        self.snapshot.get()
    }
    pub fn catalog(&self) -> Option<Rc<AudioCatalog>> {
        self.catalog.get()
    }
    pub fn meter(&self) -> Option<Meter> {
        self.meter.get()
    }
    pub fn chain_meters(&self) -> Rc<BTreeMap<Str, f64>> {
        self.chain_meters.get()
    }
    pub fn route(&self) -> Option<Route> {
        self.route.get()
    }
    pub fn listening(&self) -> bool {
        self.listening.get()
    }
    pub fn error(&self) -> Option<RelayError> {
        self.error.get()
    }
    pub fn busy(&self) -> bool {
        self.busy.get()
    }
}
