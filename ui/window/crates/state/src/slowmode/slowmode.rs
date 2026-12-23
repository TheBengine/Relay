// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/slowmode/state/Slowmode.ts

#[derive(Default)]
pub struct SlowmodeStore {}

rx::store!(pub fn slowmode() -> SlowmodeStore = SlowmodeStore::default(););
