// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildSettingsModal.ts

use base::{Id, Str};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct NavigationHandler {
    pub guild_id: Id,
    /// Takes the name of the tab, as in the source (`overview`, `roles`, ...).
    pub navigate: Rc<dyn Fn(Str)>,
}

/// The open settings of a community, so that others can turn it to a tab.
#[derive(Default)]
pub struct GuildSettingsModalStore {
    active_handler: RefCell<Option<NavigationHandler>>,
}

impl GuildSettingsModalStore {
    pub fn register(&self, handler: NavigationHandler) {
        self.active_handler.replace(Some(handler));
    }

    pub fn unregister(&self, guild_id: Id) {
        let ours = self.active_handler.borrow().as_ref().is_some_and(|handler| handler.guild_id == guild_id);
        if ours {
            self.active_handler.take();
        }
    }

    /// Whether the settings of this community were open.
    pub fn navigate_to_tab(&self, guild_id: Id, tab: Str) -> bool {
        let handler = self.active_handler.borrow().clone().filter(|handler| handler.guild_id == guild_id);
        let Some(handler) = handler else { return false };
        (handler.navigate)(tab);
        true
    }
}

rx::store!(pub fn guild_settings_modal() -> GuildSettingsModalStore = GuildSettingsModalStore::default(););
