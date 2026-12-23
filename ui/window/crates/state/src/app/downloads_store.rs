// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/DownloadsStore.ts

/// The list of downloads belongs to Fluxer's desktop app; here the browser or Relay's own window keeps it, so it stays empty.
#[derive(Default)]
pub struct DownloadsStore {}

impl DownloadsStore {
    pub fn has_entries(&self) -> bool {
        false
    }
    pub fn active_count(&self) -> usize {
        0
    }
}

rx::store!(pub fn downloads_store() -> DownloadsStore = DownloadsStore::default(););
