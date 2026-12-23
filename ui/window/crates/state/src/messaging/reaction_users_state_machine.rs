// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ReactionUsersStateMachine.ts

use crate::User;
use base::{wire, Id};
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::rc::Rc;

type Users = IndexMap<Id, Rc<User>, FxBuildHasher>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FetchStatus {
    #[default]
    Idle,
    Pending,
    Success,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchMode {
    Replace,
    Append,
}

#[derive(Clone)]
pub struct ReactionUsersSnapshot {
    pub status: FetchStatus,
    users: Users,
    pub user_snapshot: Rc<[Rc<User>]>,
    pub has_more: bool,
    pub last_user_id: Option<Id>,
    pub initial_fetch_limit: u32,
    pub request_serial: u32,
    newest_settled_request: u32,
    pub active_request_id: Option<u32>,
    pub version: u32,
}

pub struct FetchSuccess<'a> {
    pub mode: FetchMode,
    pub users: &'a [wire::User],
    pub requested_limit: Option<u32>,
    pub response_has_more: Option<bool>,
    pub total_count: Option<u32>,
    pub request_id: Option<u32>,
    /// `Some(None)` when the server says that nobody comes after these.
    pub next_after: Option<Option<Id>>,
}

pub enum ReactionUsersEvent<'a> {
    FetchPending,
    FetchSuccess(FetchSuccess<'a>),
    FetchError { request_id: Option<u32> },
    UserAdd { user: Rc<User> },
    UserRemove { user_id: Id },
}

pub fn create_reaction_users_snapshot(request_serial: u32) -> ReactionUsersSnapshot {
    ReactionUsersSnapshot {
        status: FetchStatus::Idle,
        users: Users::default(),
        user_snapshot: Rc::default(),
        has_more: true,
        last_user_id: None,
        initial_fetch_limit: 0,
        request_serial,
        newest_settled_request: request_serial,
        active_request_id: None,
        version: 0,
    }
}

/// `None` when the event changes nothing.
pub fn transition_reaction_users_snapshot(now: &ReactionUsersSnapshot, event: ReactionUsersEvent) -> Option<ReactionUsersSnapshot> {
    let mut next = match &event {
        ReactionUsersEvent::FetchSuccess(FetchSuccess { request_id, .. }) | ReactionUsersEvent::FetchError { request_id }
            if !now.is_current(*request_id) =>
        {
            return None;
        }
        ReactionUsersEvent::UserAdd { user } if now.users.contains_key(&user.id) => return None,
        ReactionUsersEvent::UserRemove { user_id } if !now.users.contains_key(user_id) => return None,
        _ => now.clone(),
    };
    next.version += 1;
    match event {
        ReactionUsersEvent::FetchPending => {
            next.status = FetchStatus::Pending;
            next.request_serial += 1;
            next.active_request_id = Some(next.request_serial);
        }
        ReactionUsersEvent::FetchSuccess(page) => {
            next.status = FetchStatus::Success;
            next.take_page(&page);
            next.settle(page.request_id);
        }
        ReactionUsersEvent::FetchError { request_id } => {
            next.status = FetchStatus::Error;
            next.settle(request_id);
        }
        ReactionUsersEvent::UserAdd { user } => {
            next.users.insert(user.id, user);
            next.show_all();
        }
        ReactionUsersEvent::UserRemove { user_id } => {
            next.users.shift_remove(&user_id);
            next.show_all();
        }
    }
    Some(next)
}

impl ReactionUsersSnapshot {
    fn is_current(&self, request_id: Option<u32>) -> bool {
        let Some(request) = request_id else { return true };
        request >= self.newest_settled_request && self.active_request_id.is_none_or(|active| active == request)
    }

    fn settle(&mut self, request_id: Option<u32>) {
        let Some(request) = request_id else { return };
        self.newest_settled_request = self.newest_settled_request.max(request);
        self.active_request_id = self.active_request_id.filter(|active| *active != request);
    }

    fn show(&mut self, users: Rc<[Rc<User>]>) {
        self.last_user_id = users.last().map(|user| user.id);
        self.user_snapshot = users;
    }

    fn show_all(&mut self) {
        self.show(self.users.values().cloned().collect());
    }

    fn take_page(&mut self, page: &FetchSuccess) {
        let count = page.users.len() as u32;
        match page.mode {
            FetchMode::Append => self.append(page.users),
            FetchMode::Replace => {
                let complete = page.response_has_more == Some(false) || page.total_count.is_some_and(|total| count >= total);
                self.merge_initial(page.users, complete);
                self.initial_fetch_limit = self.initial_fetch_limit.max(page.requested_limit.unwrap_or(count));
            }
        }
        if let Some(next_after) = page.next_after {
            self.last_user_id = next_after;
        }
        self.has_more = match (page.response_has_more, page.total_count) {
            (Some(has_more), _) => has_more,
            _ if count == 0 => false,
            (None, Some(total)) => (self.users.len() as u32) < total,
            (None, None) => page.requested_limit.is_some_and(|limit| count >= limit),
        };
    }

    fn merge_initial(&mut self, fetched: &[wire::User], replace_existing: bool) {
        let page: Users = fetched.iter().map(|user| (user.id, Rc::new(User::new(user)))).collect();
        if replace_existing {
            self.users = page;
            return self.show_all();
        }
        if page.is_empty() {
            if self.users.is_empty() {
                self.show(Rc::default());
            }
            return;
        }
        let rest = self.user_snapshot.iter().filter(|user| !page.contains_key(&user.id)).cloned();
        let ordered = page.values().cloned().chain(rest).collect();
        self.users.extend(page);
        self.show(ordered);
    }

    fn append(&mut self, fetched: &[wire::User]) {
        let Some(last) = fetched.last() else { return };
        let known: FxHashSet<Id> = self.users.keys().copied().collect();
        let mut added = FxHashSet::default();
        let mut ordered = self.user_snapshot.to_vec();
        for user in fetched {
            let user = Rc::new(User::new(user));
            if !known.contains(&user.id) && added.insert(user.id) {
                ordered.push(user.clone());
            }
            self.users.insert(user.id, user);
        }
        self.user_snapshot = ordered.into();
        self.last_user_id = Some(last.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(ids: &[u64]) -> Vec<wire::User> {
        ids.iter().map(|id| wire::User { id: Id(*id), ..Default::default() }).collect()
    }
    fn page(mode: FetchMode, users: &[wire::User], request_id: Option<u32>) -> ReactionUsersEvent<'_> {
        ReactionUsersEvent::FetchSuccess(FetchSuccess {
            mode,
            users,
            requested_limit: Some(2),
            response_has_more: None,
            total_count: None,
            request_id,
            next_after: None,
        })
    }
    fn ids(of: &ReactionUsersSnapshot) -> Vec<u64> {
        of.user_snapshot.iter().map(|user| user.id.0).collect()
    }

    #[test]
    fn pages_come_in_order() {
        let next = |now: &ReactionUsersSnapshot, event| transition_reaction_users_snapshot(now, event);
        let start = create_reaction_users_snapshot(0);
        let added = next(&start, ReactionUsersEvent::UserAdd { user: Rc::new(User::new(&people(&[9])[0])) }).unwrap();
        let first = next(&added, ReactionUsersEvent::FetchPending).unwrap();
        let second = next(&first, ReactionUsersEvent::FetchPending).unwrap();
        assert_eq!((second.active_request_id, second.status), (Some(2), FetchStatus::Pending));
        assert!(next(&second, page(FetchMode::Replace, &people(&[1]), Some(1))).is_none(), "an older request");
        let done = next(&second, page(FetchMode::Replace, &people(&[1, 2]), Some(2))).unwrap();
        assert_eq!((ids(&done), done.has_more, done.last_user_id), (vec![1, 2, 9], true, Some(Id(9))));
        let more = next(&done, page(FetchMode::Append, &people(&[9, 3]), None)).unwrap();
        assert_eq!((ids(&more), more.last_user_id), (vec![1, 2, 9, 3], Some(Id(3))));
        let left = next(&more, ReactionUsersEvent::UserRemove { user_id: Id(1) }).unwrap();
        assert_eq!(ids(&left), [9, 2, 3]); // in the order of the map, as in the source
        assert!(next(&left, ReactionUsersEvent::UserRemove { user_id: Id(1) }).is_none());
    }
}
