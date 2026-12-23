// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/RecoveryKitStatus.ts

#[derive(Default)]
pub struct RecoveryKitStatusStore {}

rx::store!(pub fn recovery_kit_status() -> RecoveryKitStatusStore = RecoveryKitStatusStore::default(););
