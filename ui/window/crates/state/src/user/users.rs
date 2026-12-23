// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/Users.ts

use crate::user::user::User;
use base::wire;
use base::Id;
use std::rc::Rc;

#[derive(Default)]
pub struct UsersStore {}

impl UsersStore {
    pub fn get_user(&self, _id: Id) -> Option<Rc<User>> {
        None
    }
    pub fn current_user_id(&self) -> Option<Id> {
        None
    }
    pub fn cache_users<'a>(&self, _users: impl IntoIterator<Item = &'a wire::User>) {}
}

rx::store!(pub fn users() -> UsersStore = UsersStore::default(););
