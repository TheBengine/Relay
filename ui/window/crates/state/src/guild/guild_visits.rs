// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildVisits.ts

//! Looking at a community without joining it. Relay does not offer it, so the part that tells the server which
//! channel of a visited community is looked at is left out.

use base::Id;
use std::cell::RefCell;
use std::collections::HashSet;

#[derive(Default)]
pub struct GuildVisitsStore {
    ended_by_user: RefCell<HashSet<Id>>,
}

impl GuildVisitsStore {
    pub fn mark_ended_by_user(&self, guild_id: Id) {
        self.ended_by_user.borrow_mut().insert(guild_id);
    }

    pub fn consume_ended_by_user(&self, guild_id: Id) -> bool {
        self.ended_by_user.borrow_mut().remove(&guild_id)
    }

    pub fn reset(&self) {
        self.ended_by_user.borrow_mut().clear();
    }
}

rx::store!(pub fn guild_visits() -> GuildVisitsStore = GuildVisitsStore::default(););
