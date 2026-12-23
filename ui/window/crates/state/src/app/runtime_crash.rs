// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/RuntimeCrash.ts

#[derive(Default)]
pub struct RuntimeCrashStore {}

rx::store!(pub fn runtime_crash() -> RuntimeCrashStore = RuntimeCrashStore::default(););
