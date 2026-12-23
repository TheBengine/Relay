// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadRoster.ts

use crate::guild_members;
use crate::user::custom_status::{from_gateway_custom_status, CustomStatus};
use base::constants::status_constants::status_types;
use base::Id;
use host::gateway::event;
use rx::ObsMap;
use std::rc::Rc;

const MAX_MEMBER_LIST_SUBSCRIPTIONS: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct ThreadRosterMember {
    pub user_id: Id,
    pub join_timestamp: Option<f64>,
    /// `status_types`
    pub status: &'static str,
    pub mobile: bool,
    pub custom_status: Option<CustomStatus>,
}

/// Who takes part in the threads on screen.
#[derive(Default)]
pub struct ThreadRosterStore {
    rosters: ObsMap<Id, Rc<[ThreadRosterMember]>>,
    /// Community and how many want to know, by thread.
    subscription_counts: ObsMap<Id, (Id, u32)>,
}

fn normalize_status(status: Option<&str>) -> &'static str {
    let known = status_types::ENTRIES.iter().map(|(_, known)| *known);
    status.and_then(|status| known.into_iter().find(|known| *known == status)).unwrap_or(status_types::OFFLINE)
}

fn soon(run: impl FnOnce() + 'static) {
    #[cfg(target_arch = "wasm32")]
    view::queue_microtask(run);
    #[cfg(not(target_arch = "wasm32"))]
    run();
}

impl ThreadRosterStore {
    pub fn get_members(&self, thread_id: Id) -> Option<Rc<[ThreadRosterMember]>> {
        self.rosters.get(&thread_id)
    }

    pub fn subscribed_thread_ids(&self, guild_id: Id) -> Vec<Id> {
        let mut ids: Vec<(String, Id)> = self.subscription_counts.with_all(|all| {
            all.iter().filter(|(_, (guild, _))| *guild == guild_id).map(|(id, _)| (id.to_string(), *id)).collect()
        });
        ids.sort();
        ids.into_iter().take(MAX_MEMBER_LIST_SUBSCRIPTIONS).map(|(_, id)| id).collect()
    }

    /// The answer ends it; an effect can answer it.
    pub fn subscribe(&'static self, guild_id: Id, thread_id: Id) -> impl FnOnce() + 'static {
        let count = rx::untracked(|| self.subscription_counts.get(&thread_id)).map_or(0, |(_, count)| count);
        self.subscription_counts.insert(thread_id, (guild_id, count + 1));
        move || self.release(thread_id)
    }

    fn release(&'static self, thread_id: Id) {
        let Some((guild_id, count)) = rx::untracked(|| self.subscription_counts.get(&thread_id)) else { return };
        if count > 1 {
            self.subscription_counts.insert(thread_id, (guild_id, count - 1));
            return;
        }
        self.subscription_counts.remove(&thread_id);
        soon(move || {
            if !rx::untracked(|| self.subscription_counts.contains(&thread_id)) {
                self.rosters.remove(&thread_id);
            }
        });
    }

    pub fn handle_list_update(&self, payload: &event::ThreadMemberList) {
        if !rx::untracked(|| self.subscription_counts.contains(&payload.thread_id)) {
            return;
        }
        rx::batch(|| {
            let mut members = Vec::with_capacity(payload.members.len());
            for entry in &payload.members {
                if let Some(member) = entry.member.value() {
                    guild_members().hydrate_or_refresh(payload.guild_id, member);
                }
                let presence = entry.presence.value();
                let status = normalize_status(presence.and_then(|presence| presence.status.value()).map(|status| status.as_str()));
                let online = !matches!(status, status_types::OFFLINE | status_types::INVISIBLE);
                members.push(ThreadRosterMember {
                    user_id: entry.user_id,
                    join_timestamp: entry.join_timestamp.value().map(|at| at.ms()),
                    status,
                    mobile: online && presence.is_some_and(|presence| presence.mobile.or(false)),
                    custom_status: presence
                        .filter(|_| online)
                        .and_then(|presence| from_gateway_custom_status(presence.custom_status.value())),
                });
            }
            self.rosters.insert_always(payload.thread_id, members.into());
        });
    }

    pub fn reset(&self) {
        self.rosters.clear();
    }
}

rx::store!(pub fn thread_roster() -> ThreadRosterStore = ThreadRosterStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_who_looks() {
        let store = thread_roster();
        let first = store.subscribe(Id(1), Id(9));
        let second = store.subscribe(Id(1), Id(9));
        let _other = store.subscribe(Id(1), Id(10));
        // Ordered as texts, like the source.
        assert_eq!(store.subscribed_thread_ids(Id(1)), [Id(10), Id(9)]);
        let list = event::ThreadMemberList { guild_id: Id(1), thread_id: Id(9), members: Vec::new() };
        store.handle_list_update(&list);
        first();
        assert!(store.get_members(Id(9)).is_some());
        second();
        assert!(store.get_members(Id(9)).is_none());
        assert_eq!(store.subscribed_thread_ids(Id(1)), [Id(10)]);
    }
}
