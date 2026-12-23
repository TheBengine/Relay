// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/state/PermissionLayout.ts

#[derive(Default)]
pub struct PermissionLayoutStore {}

rx::store!(pub fn permission_layout() -> PermissionLayoutStore = PermissionLayoutStore::default(););
