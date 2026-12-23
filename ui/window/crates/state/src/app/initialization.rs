// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/Initialization.ts

#[derive(Default)]
pub struct InitializationStore {}

rx::store!(pub fn initialization() -> InitializationStore = InitializationStore::default(););
