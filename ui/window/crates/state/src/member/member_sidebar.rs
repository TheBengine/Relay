// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberSidebar.ts and guild/events/GuildMemberListUpdate.ts

pub mod hydration;
pub mod identity;
pub mod layout;
mod lists;
mod ordered;
mod playback;
pub mod range_utils;
mod rows;
mod subscription;
#[cfg(test)]
mod tests;
mod updates;

pub use host::gateway::event::MemberListGroup;
pub use lists::{MemberListMotion, MemberListState};
pub use rows::{BootStateMemberList, MemberListMember, MemberListRow};

use crate::member::guild_member::GuildMember;
use crate::member::guild_members::later::soon;
use crate::user::custom_status::CustomStatus;
use crate::user::custom_status_emitter::custom_status_emitter;
use crate::{channels, guilds};
use base::constants::guild_constants::guild_operations;
use base::{Id, Str};
use host::log::Logger;
use identity::derive_member_list_identity;
use indexmap::IndexMap;
use playback::{MemberListView, Tracker};
use range_utils::{are_normalized_member_list_ranges_covered, normalize_member_list_ranges, MemberListRange};
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use rx::Obs;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use subscription::{MemberListSubscription, SentSubscription};
use updates::PendingListUpdate;

static LOGGER: Logger = Logger::new("MemberSidebar");

/// A community and one of its lists. Channels that the same people can see share a list.
type ListKey = (Id, Str);
type GuildLists = BTreeMap<Str, Rc<MemberListState>>;

/// The people beside a channel: only the rows that are looked at, kept up to date by the server.
#[derive(Default)]
pub struct MemberSidebarStore {
    lists: Obs<Rc<BTreeMap<Id, GuildLists>>>,
    session_version: Obs<u32>,
    member_list_subscription_generation: Obs<u32>,
    wire_list_channel_ids: RefCell<FxHashMap<ListKey, Id>>,
    list_subscribed_channel_ids: RefCell<BTreeMap<Id, BTreeMap<Str, Id>>>,
    synced_member_list_guild_ids: RefCell<FxHashSet<Id>>,
    sent: RefCell<Option<SentSubscription>>,
    gateway_session_id: RefCell<Option<Str>>,
    active: RefCell<Option<MemberListSubscription>>,
    pending_list_updates: RefCell<FxHashMap<ListKey, PendingListUpdate>>,
    seeded_guild_ids: RefCell<FxHashSet<Id>>,
    seeded_list_keys: RefCell<FxHashSet<ListKey>>,
    /// The channel by which a list was last looked at, the latest at the end.
    list_channels_by_recency: RefCell<IndexMap<ListKey, Id, FxBuildHasher>>,
    ordered_lists: RefCell<FxHashMap<ListKey, Tracker>>,
    member_list_views: RefCell<FxHashMap<ListKey, Rc<MemberListView>>>,
}

rx::store!(pub fn member_sidebar() -> MemberSidebarStore = MemberSidebarStore::default(););

impl MemberSidebarStore {
    pub fn session_version(&self) -> u32 {
        self.session_version.get()
    }

    pub fn member_list_subscription_generation(&self) -> u32 {
        self.member_list_subscription_generation.get()
    }

    pub fn synchronize_gateway_session(&self, session_id: Option<Str>) {
        let previous = self.gateway_session_id.replace(session_id.clone());
        if previous != session_id && (previous.is_some() || session_id.is_none()) {
            self.handle_session_invalidated();
        }
    }

    pub fn handle_session_invalidated(&self) {
        rx::batch(|| {
            self.clear_pending_list_updates(None);
            self.clear_ordered_lists(None);
            self.seeded_guild_ids.borrow_mut().clear();
            self.seeded_list_keys.borrow_mut().clear();
            self.list_channels_by_recency.borrow_mut().clear();
            self.lists.set_always(Rc::default());
            self.wire_list_channel_ids.borrow_mut().clear();
            self.list_subscribed_channel_ids.borrow_mut().clear();
            self.synced_member_list_guild_ids.borrow_mut().clear();
            self.sent.take();
            self.set_active_member_list_subscription(None);
            self.session_version.update(|version| *version += 1);
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        rx::batch(|| {
            self.clear_pending_list_updates(Some(guild_id));
            self.clear_ordered_lists(Some(guild_id));
            self.seeded_list_keys.borrow_mut().retain(|(guild, _)| *guild != guild_id);
            self.list_channels_by_recency.borrow_mut().retain(|(guild, _), _| *guild != guild_id);
            if self.lists.with(|lists| lists.contains_key(&guild_id)) {
                self.lists.update(|lists| Rc::make_mut(lists).remove(&guild_id));
            }
            self.wire_list_channel_ids.borrow_mut().retain(|(guild, _), _| *guild != guild_id);
            self.list_subscribed_channel_ids.borrow_mut().remove(&guild_id);
            self.forget_sent(guild_id);
            if self.active.borrow().as_ref().is_some_and(|active| active.guild_id == guild_id) {
                self.set_active_member_list_subscription(None);
            }
        });
    }

    /// The server has to be asked again for this community's lists.
    fn forget_sent(&self, guild_id: Id) {
        self.synced_member_list_guild_ids.borrow_mut().remove(&guild_id);
        self.sent.borrow_mut().take_if(|sent| sent.guild_id == guild_id);
    }

    /// Lists kept from the last start stay until the server tells them.
    pub fn handle_guild_create(&self, guild_id: Id) {
        rx::batch(|| {
            let mut seeded = self.guild_lists(guild_id);
            seeded.retain(|key, _| self.is_seeded(&(guild_id, key.clone())));
            self.handle_guild_delete(guild_id);
            for (storage_key, list) in seeded {
                self.put_list(guild_id, &storage_key, MemberListState { subscribed_ranges: Vec::new(), ..(*list).clone() });
                self.seeded_list_keys.borrow_mut().insert((guild_id, storage_key));
            }
        });
    }

    pub fn handle_gateway_ready(&self) {
        let seeded = self.seeded_guild_ids.take();
        rx::batch(|| {
            for guild_id in seeded.into_iter().filter(|id| guilds().get_guild(*id).is_none()) {
                self.handle_guild_delete(guild_id);
            }
        });
    }

    /// The roles or rules of a community changed: its channels may share lists in another way now.
    pub fn handle_guild_storage_identity_change(&self, guild_id: Id) {
        let Some(subscribed) = self.list_subscribed_channel_ids.borrow().get(&guild_id).cloned() else { return };
        let mut next_subscribed = BTreeMap::new();
        let mut changed_keys: Vec<Str> = Vec::new();
        let mut rekeyed: Vec<(Str, Vec<MemberListRange>)> = Vec::new();
        for (previous_key, channel_id) in subscribed {
            let storage_key = self.resolve_storage_key(guild_id, channel_id);
            next_subscribed.insert(storage_key.clone(), channel_id);
            if storage_key != previous_key {
                let ranges = self.list(guild_id, &previous_key).map(|list| list.requested_ranges.clone()).unwrap_or_default();
                changed_keys.extend([previous_key, storage_key.clone()]);
                rekeyed.push((storage_key, ranges));
            }
        }
        if changed_keys.is_empty() {
            return;
        }
        rx::batch(|| {
            for storage_key in &changed_keys {
                let key = (guild_id, storage_key.clone());
                self.pending_list_updates.borrow_mut().remove(&key);
                self.clear_ordered_list(&key, false);
            }
            self.lists.update(|lists| {
                let guild_lists = Rc::make_mut(lists).entry(guild_id).or_default();
                guild_lists.retain(|key, _| !changed_keys.contains(key));
                for (storage_key, ranges) in rekeyed {
                    guild_lists.insert(storage_key, Rc::new(MemberListState::new(&ranges)));
                }
            });
            self.list_subscribed_channel_ids.borrow_mut().insert(guild_id, next_subscribed);
            self.forget_sent(guild_id);
            self.member_list_subscription_generation.update(|generation| *generation += 1);
        });
    }

    fn guild_lists(&self, guild_id: Id) -> GuildLists {
        self.lists.with(|lists| lists.get(&guild_id).cloned()).unwrap_or_default()
    }

    fn list(&self, guild_id: Id, storage_key: &Str) -> Option<Rc<MemberListState>> {
        self.lists.with(|lists| lists.get(&guild_id)?.get(storage_key).cloned())
    }

    fn put_list(&self, guild_id: Id, storage_key: &Str, list: MemberListState) {
        self.lists.update(|lists| {
            Rc::make_mut(lists).entry(guild_id).or_default().insert(storage_key.clone(), Rc::new(list));
        });
    }

    fn is_seeded(&self, key: &ListKey) -> bool {
        self.seeded_list_keys.borrow().contains(key)
    }

    pub fn get_list(&self, guild_id: Id, channel_id: Id) -> Option<Rc<MemberListState>> {
        self.list(guild_id, &self.resolve_storage_key(guild_id, channel_id))
    }

    pub fn get_list_identity_key(&self, guild_id: Id, channel_id: Id) -> Str {
        format!("{guild_id}:{}", self.resolve_storage_key(guild_id, channel_id)).into()
    }

    pub fn has_hydrated_ranges(&self, guild_id: Id, channel_id: Id, ranges: &[MemberListRange]) -> bool {
        self.get_list(guild_id, channel_id).is_some_and(|list| {
            list.has_received_initial_payload
                && are_normalized_member_list_ranges_covered(&normalize_member_list_ranges(ranges), &list.subscribed_ranges)
        })
    }

    pub fn get_live_online_count(&self, guild_id: Id) -> Option<u32> {
        let lists = self.guild_lists(guild_id);
        lists.values().filter(|list| list.has_received_initial_payload).map(|list| list.online_count).max()
    }

    /// One of `StatusTypes`. `list_id` is a channel here and in the next two.
    pub fn get_presence(&self, guild_id: Id, list_id: Id, user_id: Id) -> Option<Str> {
        self.get_list(guild_id, list_id)?.presences.get(&user_id).cloned()
    }

    pub fn is_mobile(&self, guild_id: Id, list_id: Id, user_id: Id) -> Option<bool> {
        let list = self.get_list(guild_id, list_id)?;
        list.presences.contains_key(&user_id).then(|| list.mobile_user_ids.contains(&user_id))
    }

    /// `None`: not known here. `Some(None)`: they have none.
    pub fn get_custom_status(&self, guild_id: Id, list_id: Id, user_id: Id) -> Option<Option<CustomStatus>> {
        self.get_list(guild_id, list_id)?.custom_status(user_id)
    }

    pub fn materialize_item_member(&self, guild_id: Id, item: Option<&Rc<MemberListMember>>) -> Option<Rc<GuildMember>> {
        item.map(|item| item.materialize(guild_id))
    }

    /// Shows the own status at once, before the server tells it.
    pub fn handle_local_presence_update(&self, user_id: Id, status: &Str, custom_status: Option<&CustomStatus>) {
        let lists = rx::untracked(|| self.lists.get());
        let mut changed: Vec<(Id, Str)> = Vec::new();
        rx::batch(|| {
            for (guild_id, guild_lists) in lists.iter() {
                for (list_id, list) in guild_lists.iter().filter(|(_, list)| list.contains_user(user_id)) {
                    let current = list.custom_status(user_id).flatten();
                    if list.presences.get(&user_id) == Some(status) && current.as_ref() == custom_status {
                        continue;
                    }
                    let mut next = (**list).clone();
                    Rc::make_mut(&mut next.presences).insert(user_id, status.clone());
                    Rc::make_mut(&mut next.custom_statuses).insert(user_id, custom_status.cloned());
                    Rc::make_mut(&mut next.known_custom_statuses).insert(user_id, custom_status.cloned());
                    self.put_list(*guild_id, list_id, next);
                    changed.push((*guild_id, list_id.clone()));
                }
            }
        });
        if !changed.is_empty() {
            soon(move || {
                for (guild_id, list_id) in changed {
                    custom_status_emitter().emit_member_list_change(guild_id, &list_id, user_id);
                }
            });
        }
    }

    fn is_member_list_updates_disabled(&self, guild_id: Id) -> bool {
        guilds().get_guild(guild_id).is_some_and(|guild| guild.disabled_operations & guild_operations::MEMBER_LIST_UPDATES != 0)
    }

    fn resolve_storage_key(&self, guild_id: Id, channel_id: Id) -> Str {
        let channel = channels().get_channel(channel_id);
        if channel.as_ref().is_some_and(|channel| channel.guild_id != Some(guild_id) || channel.is_private()) {
            return channel_id.to_string().into();
        }
        derive_member_list_identity(guilds().get_guild(guild_id).as_deref(), channel.as_deref())
    }
}
