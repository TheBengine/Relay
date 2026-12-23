// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/Guilds.ts

use crate::guild::guild::Guild;
use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct GuildsStore {}

impl GuildsStore {
    pub fn get_guild(&self, _id: Id) -> Option<Rc<Guild>> {
        None
    }
}

rx::store!(pub fn guilds() -> GuildsStore = GuildsStore::default(););
