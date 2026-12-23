// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeCrash.ts

use base::Str;
use host::log::Logger;
use rx::Obs;

const LOGGER: Logger = Logger::new("RuntimeCrash");

#[derive(Default)]
pub struct RuntimeCrashStore {
    fatal_error: Obs<Option<Str>>,
}

impl RuntimeCrashStore {
    pub fn fatal_error(&self) -> Option<Str> {
        self.fatal_error.get()
    }

    /// The first one stays.
    pub fn trigger_fatal_crash(&self, error: impl Into<Str>) -> Str {
        if let Some(known) = self.fatal_error.get_untracked() {
            return known;
        }
        let error = error.into();
        self.fatal_error.set(Some(error.clone()));
        LOGGER.error(format!("Triggering fatal runtime crash: {error}"));
        error
    }
}

rx::store!(pub fn runtime_crash() -> RuntimeCrashStore = RuntimeCrashStore::default(););
