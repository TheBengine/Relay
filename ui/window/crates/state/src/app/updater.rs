// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/Updater.ts

/// Updates of Fluxer's desktop app and web page. Relay updates itself, so there is never one here.
#[derive(Default)]
pub struct UpdaterStore {}

impl UpdaterStore {
    pub fn has_update(&self) -> bool {
        false
    }
    pub fn is_checking(&self) -> bool {
        false
    }
}

rx::store!(pub fn updater() -> UpdaterStore = UpdaterStore::default(););
