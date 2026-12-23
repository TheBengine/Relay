// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which part of which list this window asks the server for.

use super::lists::MemberListState;
use super::ordered::MEMBER_LIST_OPS_PROTOCOL;
use super::range_utils::{normalize_member_list_ranges, MemberListRange, NormalizedMemberListRanges};
use super::MemberSidebarStore;
use crate::guilds;
use base::{Id, Str};
use host::gateway::connection::{connection, GuildSubscription};
use std::collections::BTreeMap;

/// The list that is on the screen, and what shows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MemberListSubscription {
    pub guild_id: Id,
    pub channel_id: Id,
    pub owner_id: Option<Str>,
}

/// What the server was last told.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SentSubscription {
    pub guild_id: Id,
    pub channel_id: Id,
    pub ranges: NormalizedMemberListRanges,
}

impl SentSubscription {
    pub fn send(&self, sync: bool) {
        let subscription = GuildSubscription {
            active: Some(true),
            sync: sync.then_some(true),
            member_list_channels: Some(BTreeMap::from([(self.channel_id, self.ranges.clone())])),
            member_list_ops: Some(MEMBER_LIST_OPS_PROTOCOL),
            ..Default::default()
        };
        connection().update_subscriptions(BTreeMap::from([(self.guild_id, subscription)]));
    }
}

impl MemberSidebarStore {
    /// Answers whether the server was asked for something new.
    pub fn subscribe_to_channel(&self, guild_id: Id, channel_id: Id, ranges: &[MemberListRange], owner_id: Option<&str>) -> bool {
        if self.is_member_list_updates_disabled(guild_id) {
            return false;
        }
        rx::batch(|| {
            if owner_id.is_none() {
                self.claim_member_list_subscription(guild_id, channel_id, None);
            } else if !self.is_active_member_list_subscription_owner(guild_id, channel_id, owner_id) {
                return false;
            }
            self.apply_channel_subscription(guild_id, channel_id, ranges, false)
        })
    }

    pub fn retry_channel_subscription(
        &self,
        guild_id: Id,
        channel_id: Id,
        ranges: &[MemberListRange],
        owner_id: &str,
        force_resend: bool,
    ) -> bool {
        self.is_active_member_list_subscription_owner(guild_id, channel_id, Some(owner_id))
            && rx::batch(|| self.apply_channel_subscription(guild_id, channel_id, ranges, force_resend))
    }

    pub fn update_channel_subscription_ranges_locally(
        &self,
        guild_id: Id,
        channel_id: Id,
        ranges: &[MemberListRange],
        owner_id: &str,
    ) -> bool {
        if !self.is_active_member_list_subscription_owner(guild_id, channel_id, Some(owner_id)) {
            return false;
        }
        self.apply_local_channel_subscription(guild_id, channel_id, normalize_member_list_ranges(ranges));
        true
    }

    fn apply_channel_subscription(&self, guild_id: Id, channel_id: Id, ranges: &[MemberListRange], force_resend: bool) -> bool {
        if guilds().get_guild(guild_id).is_some_and(|guild| guild.visiting) {
            return false;
        }
        let ranges = normalize_member_list_ranges(ranges);
        let storage_key = self.resolve_storage_key(guild_id, channel_id);
        let next = SentSubscription { guild_id, channel_id, ranges: ranges.clone() };
        let is_new = force_resend
            || self.sent.borrow().as_ref() != Some(&next)
            || self.subscribed_channel(guild_id, &storage_key) != Some(channel_id);
        let delivered = is_new && connection().connected.get_untracked();
        if delivered {
            next.send(self.synced_member_list_guild_ids.borrow_mut().insert(guild_id));
            self.remember_list_channel(guild_id, &storage_key, channel_id);
            self.list_subscribed_channel_ids.borrow_mut().entry(guild_id).or_default().insert(storage_key.clone(), channel_id);
            self.sent.replace(Some(next));
            self.cancel_ordered_resync(&(guild_id, storage_key));
        }
        self.apply_local_channel_subscription(guild_id, channel_id, ranges);
        delivered
    }

    fn subscribed_channel(&self, guild_id: Id, storage_key: &Str) -> Option<Id> {
        self.list_subscribed_channel_ids.borrow().get(&guild_id)?.get(storage_key).copied()
    }

    fn apply_local_channel_subscription(&self, guild_id: Id, channel_id: Id, ranges: NormalizedMemberListRanges) {
        let storage_key = self.resolve_storage_key(guild_id, channel_id);
        let next = match self.list(guild_id, &storage_key) {
            None => MemberListState::new(&ranges),
            Some(list) if self.is_seeded(&(guild_id, storage_key.clone())) => {
                MemberListState { requested_ranges: ranges, ..(*list).clone() }
            }
            Some(list) => list.pruned_to(ranges),
        };
        self.put_list(guild_id, &storage_key, next);
    }

    pub fn release_member_list_subscription(&self, guild_id: Id, channel_id: Id, owner_id: &str) {
        if self.is_active_member_list_subscription_owner(guild_id, channel_id, Some(owner_id)) {
            self.clear_channel_subscription(guild_id, channel_id);
        }
    }

    /// `clearChannelSubscription`. The server is not told: the next subscription takes the place of this one.
    fn clear_channel_subscription(&self, guild_id: Id, channel_id: Id) {
        rx::batch(|| {
            let is_active =
                self.active.borrow().as_ref().is_some_and(|active| active.guild_id == guild_id && active.channel_id == channel_id);
            if is_active {
                self.set_active_member_list_subscription(None);
            }
            let storage_key = self.resolve_storage_key(guild_id, channel_id);
            if self.subscribed_channel(guild_id, &storage_key).is_some_and(|subscribed| subscribed != channel_id) {
                return;
            }
            {
                let mut all = self.list_subscribed_channel_ids.borrow_mut();
                if let Some(subscribed) = all.get_mut(&guild_id) {
                    subscribed.remove(&storage_key);
                    if subscribed.is_empty() {
                        all.remove(&guild_id);
                    }
                }
            }
            let key = (guild_id, storage_key);
            self.pending_list_updates.borrow_mut().remove(&key);
            self.clear_ordered_list(&key, false);
            if let Some(list) = self.list(guild_id, &key.1) {
                let next = MemberListState { requested_ranges: Vec::new(), subscribed_ranges: Vec::new(), ..(*list).clone() };
                self.put_list(guild_id, &key.1, next);
            }
        });
    }

    pub fn claim_member_list_subscription(&self, guild_id: Id, channel_id: Id, owner_id: Option<&str>) {
        if self.is_member_list_updates_disabled(guild_id) {
            return;
        }
        rx::batch(|| {
            let active = self.active.borrow().clone();
            if let Some(active) = active.filter(|active| active.guild_id != guild_id || active.channel_id != channel_id) {
                self.clear_channel_subscription(active.guild_id, active.channel_id);
            }
            self.unsubscribe_known_member_list_subscriptions_except(guild_id, channel_id);
            let owner_id = owner_id.map(|owner| Str::from(owner.to_owned()));
            self.set_active_member_list_subscription(Some(MemberListSubscription { guild_id, channel_id, owner_id }));
        });
    }

    fn unsubscribe_known_member_list_subscriptions_except(&self, guild_id: Id, channel_id: Id) {
        let mut others: Vec<(Id, Id)> = self
            .list_subscribed_channel_ids
            .borrow()
            .iter()
            .flat_map(|(guild, subscribed)| subscribed.values().map(|channel| (*guild, *channel)))
            .filter(|other| *other != (guild_id, channel_id))
            .collect();
        others.dedup();
        for (guild_id, channel_id) in others {
            self.clear_channel_subscription(guild_id, channel_id);
        }
    }

    pub(super) fn set_active_member_list_subscription(&self, subscription: Option<MemberListSubscription>) {
        if *self.active.borrow() == subscription {
            return;
        }
        self.active.replace(subscription);
        self.member_list_subscription_generation.update(|generation| *generation += 1);
    }

    pub fn is_active_member_list_subscription_owner(&self, guild_id: Id, channel_id: Id, owner_id: Option<&str>) -> bool {
        self.active.borrow().as_ref().is_some_and(|active| {
            active.guild_id == guild_id && active.channel_id == channel_id && active.owner_id.as_deref() == owner_id
        })
    }

    pub fn has_active_member_list_subscription(&self) -> bool {
        self.active.borrow().is_some()
    }
}
