// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/GlobalShortcuts.ts

//! Shortcuts that work while another program is in front. The source has them from Electron's `window.electron`,
//! which Relay's window never has, so there everything answers what stands here; Relay's own key for talking is in
//! its core (Settings > Voice & video). A screen that shows their state gets "nothing there".

#[derive(Default)]
pub struct GlobalShortcutsStore {}

rx::store!(pub fn global_shortcuts() -> GlobalShortcutsStore = GlobalShortcutsStore::default(););

impl GlobalShortcutsStore {
    /// `getGlobalShortcutsApi() !== null`
    pub fn is_available(&self) -> bool {
        false
    }
    pub fn hooks_active(&self) -> bool {
        false
    }
    pub fn is_portal_backend(&self) -> bool {
        false
    }
    /// The key's name as the Linux desktop writes it.
    pub fn portal_trigger(&self, _action: super::keybind_commands::KeybindCommand) -> Option<base::Str> {
        None
    }
    pub fn is_portal_action_assigned(&self, _action: super::keybind_commands::KeybindCommand) -> bool {
        false
    }
}
