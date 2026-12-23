// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/state/Permission.ts

#[derive(Default)]
pub struct PermissionStore {}

rx::store!(pub fn permission() -> PermissionStore = PermissionStore::default(););
