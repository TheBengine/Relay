// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/system/state/NativePermission.ts

/// The source asks Electron here. Relay's window is a browser page to it, on every system.
#[derive(Default)]
pub struct NativePermissionStore {}

impl NativePermissionStore {
    pub fn is_desktop(&self) -> bool {
        false
    }

    pub fn is_mac_os(&self) -> bool {
        let agent = view::dom::window().navigator().user_agent().unwrap_or_default();
        agent.contains("Mac OS X") && !agent.contains("like Mac OS X")
    }

    pub fn is_linux_wayland_desktop(&self) -> bool {
        false
    }
}

rx::store!(pub fn native_permission() -> NativePermissionStore = NativePermissionStore::default(););
