// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/models/Relationship.ts

use crate::user::user::User;
use crate::users;
use base::wire::{self, When};
use base::{Id, Str};
use std::rc::Rc;

/// A friend, somebody blocked or a request.
#[derive(Clone, Debug, PartialEq)]
pub struct Relationship {
    pub id: Id,
    /// `type`: `constants::user_constants::relationship_types`.
    pub kind: u32,
    pub user_id: Id,
    pub since: Option<f64>,
    pub nickname: Option<Str>,
    pub share_voice_activity: bool,
    pub friend_shares_voice_activity: bool,
}

impl Relationship {
    pub fn new(relationship: &wire::Relationship) -> Self {
        users().cache_users(relationship.user.value());
        Self {
            id: relationship.id,
            kind: relationship.r#type.or(0),
            user_id: relationship.user.value().map_or(relationship.id, |user| user.id),
            since: relationship.since.cloned().map(When::ms),
            nickname: relationship.nickname.cloned(),
            share_voice_activity: relationship.share_voice_activity.or(true),
            friend_shares_voice_activity: relationship.friend_shares_voice_activity.or(true),
        }
    }

    pub fn user(&self) -> Option<Rc<User>> {
        users().get_user(self.user_id)
    }

    pub fn with_updates(&self, relationship: &wire::Relationship) -> Self {
        users().cache_users(relationship.user.value());
        Self {
            id: relationship.id,
            kind: relationship.r#type.or(self.kind),
            user_id: relationship.user.value().map_or(self.user_id, |user| user.id),
            since: relationship.since.cloned().map(When::ms).or(self.since),
            nickname: relationship.nickname.over(self.nickname.clone()),
            share_voice_activity: relationship.share_voice_activity.or(self.share_voice_activity),
            friend_shares_voice_activity: relationship.friend_shares_voice_activity.or(self.friend_shares_voice_activity),
        }
    }
}
