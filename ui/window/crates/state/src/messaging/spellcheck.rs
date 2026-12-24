// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/Spellcheck.ts

//! Only the switch, which is all that shows outside Electron. The rest of the message is sent back as it came.

use host::synced::preferences::SpellcheckSettings;
use host::synced::{field, synced_field};
use rx::Obs;

pub struct SpellcheckStore {
    enabled: Obs<bool>,
    rest: Obs<SpellcheckSettings>,
}

rx::store!(pub fn spellcheck() -> SpellcheckStore = SpellcheckStore { enabled: Obs::new(true), rest: Obs::default() };);

impl SpellcheckStore {
    pub fn enabled(&self) -> bool {
        self.enabled.get()
    }
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
    }
}

pub fn start() {
    synced_field(
        field::SPELLCHECK,
        spellcheck(),
        |store| SpellcheckSettings { enabled: Some(store.enabled.get()), ..store.rest.get() },
        |store, message| {
            if let Some(enabled) = message.enabled {
                store.enabled.set(enabled);
            }
            store.rest.set(message.clone());
        },
    )
    .start();
}
