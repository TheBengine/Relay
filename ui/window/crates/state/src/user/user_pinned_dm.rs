// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserPinnedDM.ts

use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct UserPinnedDmStore {}

impl UserPinnedDmStore {
    pub fn pinned_dms(&self) -> Rc<[Id]> {
        Rc::default()
    }
}

rx::store!(pub fn user_pinned_dm() -> UserPinnedDmStore = UserPinnedDmStore::default(););
