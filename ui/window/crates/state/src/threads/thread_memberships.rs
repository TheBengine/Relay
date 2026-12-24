// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadMemberships.ts

use base::{wire, Id};
use rx::ObsMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadMembership {
    pub thread_id: Id,
    pub join_timestamp: f64,
    pub flags: u32,
    pub muted: bool,
    pub mute_end_time: Option<f64>,
}

fn to_membership(thread_id: Id, member: &wire::ThreadMember) -> ThreadMembership {
    ThreadMembership {
        thread_id,
        join_timestamp: member.join_timestamp.ms(),
        flags: member.flags,
        muted: member.muted.or(false),
        mute_end_time: member.mute_config.value().and_then(|config| config.end_time.value()).map(|at| at.ms()),
    }
}

#[derive(Default)]
pub struct ThreadMembershipsStore {
    memberships: ObsMap<Id, ThreadMembership>,
}

impl ThreadMembershipsStore {
    pub fn get(&self, thread_id: Id) -> Option<ThreadMembership> {
        self.memberships.get(&thread_id)
    }
    pub fn is_member(&self, thread_id: Id) -> bool {
        self.memberships.contains(&thread_id)
    }
    pub fn is_muted(&self, thread_id: Id) -> bool {
        let Some(membership) = self.get(thread_id).filter(|membership| membership.muted) else { return false };
        membership.mute_end_time.is_none_or(|end| end > base::time::now())
    }
    pub fn set(&self, thread_id: Id, member: &wire::ThreadMember) {
        self.memberships.insert(thread_id, to_membership(thread_id, member));
    }
    pub fn remove(&self, thread_id: Id) {
        self.memberships.remove(&thread_id);
    }
    pub fn clear(&self) {
        self.memberships.clear();
    }
}

rx::store!(pub fn thread_memberships() -> ThreadMembershipsStore = ThreadMembershipsStore::default(););
