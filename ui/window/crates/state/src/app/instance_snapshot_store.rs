// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/InstanceSnapshotStore.ts

#[derive(Default)]
pub struct InstanceSnapshotStoreStore {}

rx::store!(pub fn instance_snapshot_store() -> InstanceSnapshotStoreStore = InstanceSnapshotStoreStore::default(););
