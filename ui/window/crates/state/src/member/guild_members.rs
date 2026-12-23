// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/GuildMembers.ts

use crate::member::guild_member::GuildMember;
use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct GuildMembersStore {}

impl GuildMembersStore {
    pub fn get_member(&self, _guild: Id, _user: Id) -> Option<Rc<GuildMember>> {
        None
    }
}

rx::store!(pub fn guild_members() -> GuildMembersStore = GuildMembersStore::default(););
