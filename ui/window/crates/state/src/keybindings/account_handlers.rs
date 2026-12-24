// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/keybind_manager/handlers/accountHandlers.ts

use super::keybind_manager::KeybindManager;

/// The present window has no account switcher (`RELAY_ACCOUNT_SWITCHER`), so none of its shortcuts do anything.
pub fn register_account_keybind_handlers(_host: &KeybindManager) {}
