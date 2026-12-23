// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/Updater.ts

#[derive(Default)]
pub struct UpdaterStore {}

rx::store!(pub fn updater() -> UpdaterStore = UpdaterStore::default(););
