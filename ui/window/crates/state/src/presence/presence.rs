// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/Presence.ts

use waits::{from_gateway_custom_status, CustomStatus};
use crate::{guild_members, guilds, relationships, transient_presence, users};
use base::constants::status_constants::status_types;
use base::constants::user_constants::relationship_types;
use base::wire;
use base::{Id, Str};
use rustc_hash::{FxHashMap, FxHashSet};
use rx::{Obs, ObsMap, ObsSet};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// `normalizeStatus` of `StatusConstants.ts`: what is no status counts as offline.
pub fn normalize_status(value: &str) -> Str {
    let known = status_types::ENTRIES.iter().find(|(_, status)| *status == value);
    Str::Static(known.map_or(status_types::OFFLINE, |(_, status)| status))
}

/// `isOfflineStatus` of `StatusConstants.ts`.
pub fn is_offline_status(status: &str) -> bool {
    status == status_types::OFFLINE || status == status_types::INVISIBLE
}

const OFFLINE: Str = Str::Static(status_types::OFFLINE);

#[derive(Clone, Debug)]
struct FlattenedPresence {
    status: Str,
    mobile: bool,
    /// Where they are seen; `Id::ME` for friends and group conversations.
    guild_ids: Vec<Id>,
}

/// A presence as it was kept from the last time the window was open.
#[derive(Clone, Debug, Default)]
pub struct SnapshotPresenceRow {
    pub status: Str,
    pub mobile: bool,
    pub custom_status: Option<wire::CustomStatus>,
    pub guild_ids: Vec<Id>,
}

/// The person, their status, whether they are on a phone.
type StatusListener = Rc<dyn Fn(Id, &Str, bool)>;

#[derive(Default)]
pub struct PresenceStore {
    presences: RefCell<FxHashMap<Id, FlattenedPresence>>,
    /// People who are not offline, without the own account.
    remote_presence_counts_by_guild: ObsMap<Id, usize>,
    custom_statuses: ObsMap<Id, Option<CustomStatus>>,
    statuses: ObsMap<Id, Str>,
    mobile_presence_user_ids: ObsSet<Id>,
    presence_version: Obs<u32>,
    suppress_version_bump: Cell<bool>,
    status_listeners: RefCell<FxHashMap<Id, Vec<(u64, StatusListener)>>>,
    next_listener: Cell<u64>,
}

/// The calls stop when this is dropped.
#[must_use = "dropping it stops the calls"]
pub struct StatusSubscription {
    user_id: Id,
    listener: u64,
}

impl Drop for StatusSubscription {
    fn drop(&mut self) {
        let mut all = presence().status_listeners.borrow_mut();
        let gone = all.get_mut(&self.user_id).and_then(|listeners| {
            let at = listeners.iter().position(|(id, _)| *id == self.listener)?;
            Some(listeners.remove(at))
        });
        if all.get(&self.user_id).is_some_and(Vec::is_empty) {
            all.remove(&self.user_id);
        }
        drop(all);
        drop(gone);
    }
}

fn current_user_id() -> Option<Id> {
    rx::untracked(|| users().current_user_id())
}

fn emit_presence_change_soon(user_id: Id) {
    #[cfg(target_arch = "wasm32")]
    view::queue_microtask(move || waits::emit_presence_change(user_id));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = user_id;
}

impl PresenceStore {
    /// Changes with every change of anybody's presence.
    pub fn presence_version(&self) -> u32 {
        self.presence_version.get()
    }

    fn bump_presence_version(&self) {
        if !self.suppress_version_bump.get() {
            self.presence_version.set(self.presence_version.get_untracked().wrapping_add(1));
        }
    }

    fn adjust_remote_presence_count(&self, guild_id: Id, more: bool) {
        let previous = rx::untracked(|| self.remote_presence_counts_by_guild.get(&guild_id)).unwrap_or(0);
        let next = if more { previous + 1 } else { previous.saturating_sub(1) };
        if next == 0 {
            self.remote_presence_counts_by_guild.remove(&guild_id);
        } else {
            self.remote_presence_counts_by_guild.insert(guild_id, next);
        }
    }

    fn adjust_all(&self, presence: &FlattenedPresence, more: bool) {
        for guild_id in &presence.guild_ids {
            self.adjust_remote_presence_count(*guild_id, more);
        }
    }

    /// Adds the community to where they are seen; `false` when nothing is known of them.
    fn add_guild(&self, user_id: Id, guild_id: Id) -> bool {
        let counted = {
            let mut presences = self.presences.borrow_mut();
            let Some(presence) = presences.get_mut(&user_id) else { return false };
            let new = !presence.guild_ids.contains(&guild_id);
            if new {
                presence.guild_ids.push(guild_id);
            }
            new && !is_offline_status(&presence.status)
        };
        if counted {
            self.adjust_remote_presence_count(guild_id, true);
        }
        true
    }

    pub fn get_status(&self, user_id: Id) -> Str {
        self.statuses.get(&user_id).unwrap_or(OFFLINE)
    }

    pub fn is_mobile(&self, user_id: Id) -> bool {
        users().current_user_id() != Some(user_id) && self.mobile_presence_user_ids.contains(&user_id)
    }

    pub fn get_custom_status(&self, user_id: Id) -> Option<CustomStatus> {
        self.custom_statuses.get(&user_id).flatten()
    }

    /// How many of a community are online, the own account among them.
    pub fn get_presence_count(&self, guild_id: Id) -> usize {
        let own = users().current_user_id().is_some_and(|own| guild_members().get_member(guild_id, own).is_some());
        let own = own && !is_offline_status(&local::status());
        usize::from(own) + self.remote_presence_counts_by_guild.get(&guild_id).unwrap_or(0)
    }

    /// Calls `listener` at once and with every news of this person.
    pub fn subscribe_to_user_status(&self, user_id: Id, listener: impl Fn(Id, &Str, bool) + 'static) -> StatusSubscription {
        let listener: StatusListener = Rc::new(listener);
        let id = self.next_listener.replace(self.next_listener.get() + 1);
        self.status_listeners.borrow_mut().entry(user_id).or_default().push((id, listener.clone()));
        listener(user_id, &self.get_status(user_id), self.is_mobile(user_id));
        StatusSubscription { user_id, listener: id }
    }

    pub fn handle_guild_member_add(&self, guild_id: Id, user_id: Id) {
        if Some(user_id) == current_user_id() {
            return;
        }
        rx::batch(|| {
            if self.add_guild(user_id, guild_id) {
                self.bump_presence_version();
            }
        });
    }

    pub fn handle_guild_member_remove(&self, guild_id: Id, user_id: Id) {
        if Some(user_id) == current_user_id() {
            return;
        }
        rx::batch(|| {
            let counted = {
                let mut presences = self.presences.borrow_mut();
                let Some(presence) = presences.get_mut(&user_id) else { return };
                match presence.guild_ids.iter().position(|id| *id == guild_id) {
                    None => Some(false),
                    Some(_) if presence.guild_ids.len() == 1 => None,
                    Some(at) => {
                        presence.guild_ids.remove(at);
                        Some(!is_offline_status(&presence.status))
                    }
                }
            };
            match counted {
                None => self.evict_presence(user_id),
                Some(counted) => {
                    if counted {
                        self.adjust_remote_presence_count(guild_id, false);
                    }
                    self.bump_presence_version();
                }
            }
        });
    }

    pub fn handle_guild_member_update(&self, guild_id: Id, user_id: Id) {
        if rx::untracked(|| guilds().get_guild(guild_id)).is_some() {
            self.handle_guild_member_add(guild_id, user_id);
        }
    }

    pub fn handle_gateway_ready(&self, user: &wire::User, guilds: &[wire::GuildReady], presences: Option<&[wire::Presence]>) {
        rx::batch(|| {
            transient_presence().clear();
            let (local_status, local_custom_status) = rx::untracked(|| (local::status(), local::custom_status()));
            if rx::untracked(local::is_stale) {
                let incoming: FxHashSet<Id> =
                    presences.unwrap_or_default().iter().filter_map(|presence| presence.user.value()).map(|user| user.id).collect();
                let gone: Vec<Id> = self.presences.borrow().keys().copied().filter(|id| !incoming.contains(id)).collect();
                gone.into_iter().for_each(|id| self.evict_presence(id));
                self.remote_presence_counts_by_guild.clear();
            } else {
                self.clear_all_presence_state();
            }
            self.statuses.insert(user.id, local_status);
            self.custom_statuses.insert(user.id, local_custom_status);
            let me_context = self.build_me_context_user_ids(user.id);
            let mut user_guild_ids: FxHashMap<Id, Vec<Id>> = FxHashMap::default();
            for guild in guilds.iter().filter(|guild| !guild.unavailable.or(false)) {
                for member in guild.members.value().into_iter().flatten().filter_map(|member| member.user.value()) {
                    if member.id != user.id {
                        let seen = user_guild_ids.entry(member.id).or_default();
                        if seen.last() != Some(&guild.id) {
                            seen.push(guild.id);
                        }
                    }
                }
            }
            if let Some(presences) = presences.filter(|presences| !presences.is_empty()) {
                self.suppress_version_bump.set(true);
                for presence in presences {
                    let Some(user) = presence.user.value() else { continue };
                    let guild_ids = user_guild_ids.get(&user.id).cloned().unwrap_or_default();
                    self.handle_ready_presence(presence, user.id, guild_ids, me_context.contains(&user.id));
                }
                self.suppress_version_bump.set(false);
                self.bump_presence_version();
            }
            self.resync_external_status_listeners();
        });
    }

    fn clear_all_presence_state(&self) {
        self.presences.borrow_mut().clear();
        self.remote_presence_counts_by_guild.clear();
        self.statuses.clear();
        self.custom_statuses.clear();
        self.mobile_presence_user_ids.clear();
        self.bump_presence_version();
    }

    fn reset_presences_to_offline(&self) {
        transient_presence().clear();
        let mut previous: Vec<Id> = self.presences.borrow().keys().copied().collect();
        rx::untracked(|| {
            previous.extend(self.statuses.keys());
            previous.extend(self.custom_statuses.keys());
        });
        previous.sort_unstable();
        previous.dedup();
        self.clear_all_presence_state();
        for user_id in previous {
            self.notify_status_listeners(user_id, &OFFLINE, false);
            emit_presence_change_soon(user_id);
        }
    }

    pub fn handle_session_invalidated(&self) {
        rx::batch(|| {
            self.reset_presences_to_offline();
            self.resync_external_status_listeners();
        });
    }

    pub fn hydrate_from_snapshot(&self, presences: &[(Id, SnapshotPresenceRow)], self_user_id: Id) {
        rx::batch(|| {
            let (local_status, local_custom_status) = rx::untracked(|| (local::status(), local::custom_status()));
            self.reset_presences_to_offline();
            self.statuses.insert(self_user_id, local_status);
            self.custom_statuses.insert(self_user_id, local_custom_status);
            for (user_id, row) in presences.iter().filter(|(user_id, _)| *user_id != self_user_id) {
                self.seed_snapshot_presence(*user_id, row);
            }
            self.bump_presence_version();
            self.resync_external_status_listeners();
        });
    }

    pub fn hydrate_snapshot_entry(&self, user_id: Id, row: &SnapshotPresenceRow) {
        rx::batch(|| {
            self.seed_snapshot_presence(user_id, row);
            self.bump_presence_version();
        });
    }

    fn seed_snapshot_presence(&self, user_id: Id, row: &SnapshotPresenceRow) {
        let guild_ids = if row.guild_ids.is_empty() { vec![Id::ME] } else { row.guild_ids.clone() };
        let presence = FlattenedPresence { status: normalize_status(&row.status), mobile: row.mobile, guild_ids };
        self.put(user_id, presence, from_gateway_custom_status(row.custom_status.as_ref()));
    }

    /// Takes a presence as new.
    fn put(&self, user_id: Id, presence: FlattenedPresence, custom_status: Option<CustomStatus>) {
        self.presences.borrow_mut().insert(user_id, presence.clone());
        if !is_offline_status(&presence.status) {
            self.adjust_all(&presence, true);
        }
        self.custom_statuses.insert(user_id, custom_status);
        self.update_status_from_presence(user_id, &presence);
        emit_presence_change_soon(user_id);
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) {
        let Some(own) = current_user_id().filter(|_| !guild.unavailable.or(false)) else { return };
        rx::batch(|| {
            let mut updated = false;
            for user in guild.members.value().into_iter().flatten().filter_map(|member| member.user.value()) {
                updated |= user.id != own && self.add_guild(user.id, guild.id);
            }
            if updated {
                self.bump_presence_version();
            }
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        rx::batch(|| {
            let (mut to_evict, mut changed, mut counted) = (Vec::new(), false, 0);
            for (user_id, presence) in self.presences.borrow_mut().iter_mut() {
                let Some(at) = presence.guild_ids.iter().position(|id| *id == guild_id) else { continue };
                presence.guild_ids.remove(at);
                changed = true;
                counted += usize::from(!is_offline_status(&presence.status));
                if presence.guild_ids.is_empty() {
                    to_evict.push(*user_id);
                }
            }
            (0..counted).for_each(|_| self.adjust_remote_presence_count(guild_id, false));
            if changed && to_evict.is_empty() {
                self.bump_presence_version();
            }
            to_evict.into_iter().for_each(|user_id| self.evict_presence(user_id));
        });
    }

    pub fn handle_presence_update(&self, presence: &wire::Presence) {
        let Some(user_id) = presence.user.value().map(|user| user.id) else { return };
        if Some(user_id) == current_user_id() {
            return;
        }
        let status = normalize_status(presence.status.value().map_or("", |status| status.as_str()));
        let custom_status = from_gateway_custom_status(presence.custom_status.value());
        let guild_id = presence.guild_id.or(Id::ME);
        rx::batch(|| {
            if status == OFFLINE {
                transient_presence().clear_presence(user_id);
            }
            let known = self.presences.borrow().contains_key(&user_id);
            if !known {
                let new = FlattenedPresence { status, mobile: presence.mobile.or(false), guild_ids: vec![guild_id] };
                self.put(user_id, new, custom_status);
                self.bump_presence_version();
                return;
            }
            self.add_guild(user_id, guild_id);
            let (updated, was_counted) = {
                let mut presences = self.presences.borrow_mut();
                let Some(existing) = presences.get_mut(&user_id) else { return };
                let was_counted = !is_offline_status(&existing.status);
                existing.status = status.clone();
                existing.mobile = presence.mobile.over(Some(existing.mobile)).unwrap_or(false);
                (existing.clone(), was_counted)
            };
            let is_counted = !is_offline_status(&status);
            if was_counted != is_counted {
                self.adjust_all(&updated, is_counted);
            }
            self.custom_statuses.insert(user_id, custom_status);
            if status == OFFLINE && presence.guild_id.value().is_none() {
                let nowhere = self.presences.borrow_mut().get_mut(&user_id).is_some_and(|existing| {
                    existing.guild_ids.retain(|id| *id != Id::ME);
                    existing.guild_ids.is_empty()
                });
                if nowhere {
                    self.evict_presence(user_id);
                    return;
                }
            }
            self.update_status_from_presence(user_id, &updated);
            self.bump_presence_version();
            emit_presence_change_soon(user_id);
        });
    }

    fn handle_ready_presence(&self, presence: &wire::Presence, user_id: Id, mut guild_ids: Vec<Id>, has_me_context: bool) {
        if Some(user_id) == current_user_id() {
            return;
        }
        if has_me_context || guild_ids.is_empty() {
            guild_ids.push(Id::ME);
        }
        let status = normalize_status(presence.status.value().map_or("", |status| status.as_str()));
        let new = FlattenedPresence { status, mobile: presence.mobile.or(false), guild_ids };
        self.put(user_id, new, from_gateway_custom_status(presence.custom_status.value()));
        self.bump_presence_version();
    }

    /// The own status, as this window has set it.
    fn sync_local_presence(&self) {
        let Some(user_id) = current_user_id() else { return };
        rx::batch(|| {
            let (status, custom_status) = rx::untracked(|| (local::status(), local::custom_status()));
            local::tell_member_sidebar(user_id, &status, custom_status.as_ref());
            if rx::untracked(|| self.statuses.get(&user_id)).as_ref() != Some(&status) {
                self.statuses.insert(user_id, status.clone());
                self.notify_status_listeners(user_id, &status, false);
            }
            self.custom_statuses.insert(user_id, custom_status);
            self.bump_presence_version();
        });
        emit_presence_change_soon(user_id);
    }

    /// Whom the server tells about without a community: friends, who asked to be one, and people of group conversations.
    fn build_me_context_user_ids(&self, current_user_id: Id) -> FxHashSet<Id> {
        rx::untracked(|| {
            let mut user_ids: FxHashSet<Id> = relationships()
                .get_relationships()
                .iter()
                .filter(|known| known.kind == relationship_types::FRIEND || known.kind == relationship_types::INCOMING_REQUEST)
                .map(|known| known.id)
                .collect();
            for channel in waits::get_private_channels().iter().filter(|channel| channel.is_group_dm()) {
                user_ids.extend(channel.recipient_ids.iter().copied().filter(|id| *id != current_user_id));
            }
            user_ids
        })
    }

    fn resync_external_status_listeners(&self) {
        let user_ids: Vec<Id> = self.status_listeners.borrow().keys().copied().collect();
        for user_id in user_ids {
            let (status, mobile) = rx::untracked(|| (self.get_status(user_id), self.is_mobile(user_id)));
            self.notify_status_listeners(user_id, &status, mobile);
        }
    }

    fn notify_status_listeners(&self, user_id: Id, status: &Str, is_mobile: bool) {
        let listeners = self.status_listeners.borrow().get(&user_id).cloned().unwrap_or_default();
        for (_, listener) in listeners {
            listener(user_id, status, is_mobile);
        }
    }

    fn update_status_from_presence(&self, user_id: Id, presence: &FlattenedPresence) {
        if rx::untracked(|| self.get_status(user_id)) != presence.status {
            self.statuses.insert(user_id, presence.status.clone());
        }
        if presence.mobile {
            self.mobile_presence_user_ids.insert(user_id);
        } else {
            self.mobile_presence_user_ids.remove(&user_id);
        }
        self.notify_status_listeners(user_id, &presence.status, presence.mobile);
    }

    fn evict_presence(&self, user_id: Id) {
        transient_presence().clear_presence(user_id);
        let presence = self.presences.borrow_mut().remove(&user_id);
        if let Some(presence) = presence.filter(|presence| !is_offline_status(&presence.status)) {
            self.adjust_all(&presence, false);
        }
        self.mobile_presence_user_ids.remove(&user_id);
        self.custom_statuses.remove(&user_id);
        self.bump_presence_version();
        if self.statuses.remove(&user_id).is_some_and(|old| old != OFFLINE) {
            self.notify_status_listeners(user_id, &OFFLINE, false);
        }
    }
}

rx::store!(pub fn presence() -> PresenceStore = PresenceStore::default(););

/// What the source does when its modules have loaded.
pub fn start() {
    rx::reaction(|| (local::status(), local::custom_status()), |_, _| presence().sync_local_presence()).forever();
}

/// WAITS for the stores around it.
mod waits {
    use super::*;
    pub type CustomStatus = wire::CustomStatus;
    pub fn from_gateway_custom_status(payload: Option<&wire::CustomStatus>) -> Option<CustomStatus> {
        payload.cloned()
    }
    #[allow(dead_code)]
    pub fn emit_presence_change(_user_id: Id) {}
    pub fn get_private_channels() -> Vec<Rc<crate::Channel>> {
        Vec::new()
    }
}
mod local {
    use super::*;
    pub fn status() -> Str {
        Str::Static(status_types::ONLINE)
    }
    pub fn custom_status() -> Option<CustomStatus> {
        None
    }
    pub fn is_stale() -> bool {
        false
    }
    pub fn tell_member_sidebar(_user_id: Id, _status: &Str, _custom_status: Option<&CustomStatus>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use host::session::session;

    fn told(text: &str) -> wire::Presence {
        serde_json::from_str(text).unwrap()
    }
    fn count(guild: u64) -> usize {
        presence().remote_presence_counts_by_guild.get(&Id(guild)).unwrap_or(0)
    }

    #[test]
    fn who_is_online_where() {
        session().sign_in_for_test(Id(1));
        let store = presence();
        let user: wire::User = serde_json::from_str(r#"{"id":"1"}"#).unwrap();
        let guilds: Vec<wire::GuildReady> = serde_json::from_str(
            r#"[{"id":"10","members":[{"user":{"id":"1"}},{"user":{"id":"2"}},{"user":{"id":"3"}}]},
            {"id":"11","members":[{"user":{"id":"2"}}]},{"id":"12","unavailable":true,"members":[{"user":{"id":"2"}}]}]"#,
        )
        .unwrap();
        let presences = [
            told(r#"{"user":{"id":"2"},"status":"idle","mobile":true}"#),
            told(r#"{"user":{"id":"3"},"status":"offline"}"#),
            told(r#"{"user":{"id":"4"},"status":"what"}"#),
        ];
        store.handle_gateway_ready(&user, &guilds, Some(&presences));
        assert_eq!((count(10), count(11), count(12)), (1, 1, 0));
        assert_eq!((store.get_status(Id(2)), store.is_mobile(Id(2)), store.get_status(Id(4))), ("idle".into(), true, OFFLINE));

        store.handle_presence_update(&told(r#"{"guild_id":"10","user":{"id":"3"},"status":"dnd"}"#));
        assert_eq!((count(10), store.get_status(Id(3))), (2, "dnd".into()));
        store.handle_presence_update(&told(r#"{"guild_id":"12","user":{"id":"3"},"status":"invisible"}"#));
        assert_eq!((count(10), count(12)), (1, 0), "invisible does not count");
        store.handle_presence_update(&told(r#"{"guild_id":"12","user":{"id":"3"},"status":"online"}"#));
        assert_eq!((count(10), count(12)), (2, 1));

        let heard = Rc::new(RefCell::new(Vec::new()));
        let listener = heard.clone();
        let subscription = store.subscribe_to_user_status(Id(2), move |_, status, mobile| listener.borrow_mut().push((status.clone(), mobile)));
        store.handle_guild_member_remove(Id(10), Id(2));
        assert_eq!((count(10), store.get_status(Id(2))), (1, "idle".into()));
        store.handle_guild_delete(Id(11));
        assert_eq!((count(11), store.get_status(Id(2)), store.is_mobile(Id(2))), (0, OFFLINE, false));
        assert_eq!(*heard.borrow(), [("idle".into(), true), (OFFLINE, false)]);
        drop(subscription);

        store.handle_presence_update(&told(r#"{"user":{"id":"5"},"status":"online"}"#));
        assert_eq!((heard.borrow().len(), count(Id::ME.0)), (2, 1));
        store.handle_presence_update(&told(r#"{"user":{"id":"5"},"status":"offline"}"#));
        assert!(count(Id::ME.0) == 0 && !store.presences.borrow().contains_key(&Id(5)), "a friend who goes is forgotten");
        store.handle_session_invalidated();
        assert_eq!((count(10), store.get_status(Id(3))), (0, OFFLINE));
    }
}
