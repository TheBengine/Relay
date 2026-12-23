// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/state/Relationships.ts

use base::Id;

#[derive(Default)]
pub struct RelationshipsStore {}

impl RelationshipsStore {
    pub fn is_blocked(&self, _user: Id) -> bool {
        false
    }
}

rx::store!(pub fn relationships() -> RelationshipsStore = RelationshipsStore::default(););
