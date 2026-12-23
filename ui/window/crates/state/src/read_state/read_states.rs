// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/ReadStates.ts

#[derive(Default)]
pub struct ReadStatesStore {}

rx::store!(pub fn read_states() -> ReadStatesStore = ReadStatesStore::default(););
