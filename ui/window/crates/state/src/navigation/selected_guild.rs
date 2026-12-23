// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/SelectedGuild.ts

use crate::navigation::navigation::navigation;
use base::{Id, Str};
use rx::Obs;
use std::cell::RefCell;

#[derive(Default)]
pub struct SelectedGuildStore {
    last_selected_guild_id: Obs<Option<Id>>,
    selected_guild_id: Obs<Option<Id>>,
    selection_nonce: Obs<u32>,
    /// The account it was selected in.
    selected_guild_scope: RefCell<Option<Str>>,
}

impl SelectedGuildStore {
    pub fn last_selected_guild_id(&self) -> Option<Id> {
        self.last_selected_guild_id.get()
    }
    pub fn selected_guild_id(&self) -> Option<Id> {
        self.selected_guild_id.get()
    }
    pub fn selection_nonce(&self) -> u32 {
        self.selection_nonce.get()
    }

    fn follow(&self, guild_id: Option<Id>, scope: Str) {
        let guild_id = guild_id.filter(|id| *id != Id::ME && *id != Id::FAVORITES);
        let before = self.selected_guild_id.get_untracked();
        if guild_id == before {
            return;
        }
        rx::batch(|| {
            if self.selected_guild_scope.borrow().as_ref() == Some(&scope) {
                self.last_selected_guild_id.set(before);
            }
            self.selected_guild_id.set(guild_id);
            *self.selected_guild_scope.borrow_mut() = guild_id.map(|_| scope);
            self.selection_nonce.set(self.selection_nonce.get_untracked().wrapping_add(1));
        });
    }
}

rx::store!(pub fn selected_guild() -> SelectedGuildStore = SelectedGuildStore::default(););

pub fn start() {
    let store = selected_guild();
    host::storage::persist("SelectedGuild").field("lastSelectedGuildId", &store.last_selected_guild_id).start();
    let follow = |guild_id| store.follow(guild_id, host::storage::app().scope());
    follow(navigation().guild_id());
    rx::reaction(|| navigation().guild_id(), move |guild_id, _| follow(guild_id)).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_community_before() {
        let store = selected_guild();
        store.follow(Some(Id(5)), "a".into());
        store.follow(Some(Id::ME), "a".into());
        assert_eq!((store.selected_guild_id(), store.last_selected_guild_id(), store.selection_nonce()), (None, Some(Id(5)), 2));
        store.follow(Some(Id(6)), "a".into());
        assert_eq!(store.last_selected_guild_id(), Some(Id(5)));
        // Another account in between: not remembered.
        store.follow(Some(Id(7)), "b".into());
        assert_eq!(store.last_selected_guild_id(), Some(Id(5)));
        store.follow(Some(Id(8)), "b".into());
        assert_eq!(store.last_selected_guild_id(), Some(Id(7)));
    }
}
