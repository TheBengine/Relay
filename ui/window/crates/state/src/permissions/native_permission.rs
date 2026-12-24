// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/state/NativePermission.ts

/// The source asks Electron here. Relay's window is a browser page to it, on every system.
#[derive(Default)]
pub struct NativePermissionStore {}

impl NativePermissionStore {
}

rx::store!(pub fn native_permission() -> NativePermissionStore = NativePermissionStore::default(););
