// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/state/NativePermission.ts

#[derive(Default)]
pub struct NativePermissionStore {}

rx::store!(pub fn native_permission() -> NativePermissionStore = NativePermissionStore::default(););
