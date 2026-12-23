// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/DownloadsStore.ts

#[derive(Default)]
pub struct DownloadsStoreStore {}

rx::store!(pub fn downloads_store() -> DownloadsStoreStore = DownloadsStoreStore::default(););
