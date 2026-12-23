// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GUILD_MEMBER_LIST_UPDATE` without the ordered protocol: whole ranges, put in at most once a second.

use super::lists::{normalize_status, MemberListRowsWrite, MemberListState};
use super::range_utils::MemberListRange;
use super::rows::MemberListRow;
use super::subscription::MemberListSubscription;
use super::{member_sidebar, ListKey, MemberSidebarStore};
use crate::member::guild_members::later::after;
use crate::member::guild_members::waits::from_gateway_custom_status;
use base::constants::gateway_constants::{MEMBER_LIST_RANGE_MAX_END, MEMBER_LIST_RANGE_MAX_SPAN};
use base::constants::status_constants::status_types;
use base::wire;
use base::{Id, Str};
use host::gateway::event::{self, MemberListGroup};
use host::session::session;
use std::collections::BTreeMap;
use view::Timer;

const MEMBER_LIST_UPDATE_BATCH_MS: i32 = 1000;

/// `SYNC`: a range and its rows. `None` where the server does not say who stands there.
pub(super) type SyncOp = (MemberListRange, Vec<Option<MemberListRow>>);

/// Which list an update is about.
#[derive(Clone, Debug)]
pub(super) struct MemberListUpdateTarget {
    pub guild_id: Id,
    /// The server's name of the list.
    pub list_id: Str,
    pub channel_id: Option<Id>,
    pub member_count: u32,
    pub online_count: u32,
}

#[derive(Clone, Debug)]
pub(super) struct MemberListUpdateParams {
    pub target: MemberListUpdateTarget,
    pub groups: Vec<MemberListGroup>,
    pub ops: Vec<SyncOp>,
}

/// The subscription an update answers; outdated as soon as another one takes its place.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MemberListUpdateDemand {
    pub generation: u32,
    pub active: MemberListSubscription,
}

pub(super) struct PendingListUpdate {
    _timer: Option<Timer>,
    demand: MemberListUpdateDemand,
    update: MemberListUpdateParams,
}

fn is_valid_range((start, end): MemberListRange) -> bool {
    end >= start && end <= MEMBER_LIST_RANGE_MAX_END && end - start <= MEMBER_LIST_RANGE_MAX_SPAN
}

fn apply_member_list_sync_op_to_rows(rows: &mut BTreeMap<u32, MemberListRow>, ((start, end), items): &SyncOp) {
    rows.retain(|index, _| !(*start..=*end).contains(index));
    let mut next_index = *start;
    for item in items {
        match item {
            Some(row) if row.is_empty_group() => continue,
            Some(row) => rows.insert(next_index, row.clone()),
            None => rows.remove(&next_index),
        };
        next_index += 1;
    }
}

fn merge_member_list_sync_op(existing: &SyncOp, next: &SyncOp) -> SyncOp {
    let (start, end) = (existing.0 .0.min(next.0 .0), existing.0 .1.max(next.0 .1));
    let mut rows = BTreeMap::new();
    apply_member_list_sync_op_to_rows(&mut rows, existing);
    apply_member_list_sync_op_to_rows(&mut rows, next);
    ((start, end), (start..=end).map(|index| rows.remove(&index)).collect())
}

/// One operation in place of those that overlap; what came later counts.
pub(super) fn merge_member_list_sync_ops(ops: impl IntoIterator<Item = SyncOp>) -> Vec<SyncOp> {
    let mut merged: Vec<SyncOp> = Vec::new();
    for mut op in ops {
        let mut index = 0;
        while let Some((range, _)) = merged.get(index) {
            if range.0 <= op.0 .1 && op.0 .0 <= range.1 {
                op = merge_member_list_sync_op(&merged.remove(index), &op);
            } else {
                index += 1;
            }
        }
        merged.push(op);
    }
    merged.sort_by_key(|(range, _)| range.0);
    merged
}

fn member_presence_payload_changed(list: &MemberListState, user_id: Id, presence: Option<&wire::Presence>) -> bool {
    let Some(presence) = presence else { return false };
    if let Some(status) = presence.status.value() {
        let current = list.presences.get(&user_id).map_or(status_types::OFFLINE, |status| status.as_str());
        if normalize_status(status) != current {
            return true;
        }
    }
    presence.custom_status.is_present()
        && list.custom_status(user_id).flatten() != from_gateway_custom_status(presence.custom_status.value())
}

impl MemberSidebarStore {
    pub fn handle_guild_member_list_update(&self, data: &event::MemberListUpdate) {
        let Some(guild_id) = data.guild_id.cloned().filter(|_| !data.id.is_empty()) else { return };
        let target = MemberListUpdateTarget {
            guild_id,
            list_id: data.id.clone(),
            channel_id: data.channel_id.cloned(),
            member_count: data.member_count,
            online_count: data.online_count,
        };
        if data.version.value().is_some() {
            self.handle_ordered_list_update(target, data);
            return;
        }
        let ops: Vec<SyncOp> = data
            .ops
            .iter()
            .filter(|op| op.op == "SYNC")
            .filter_map(|op| {
                let range = op.range.filter(|range| is_valid_range(*range))?;
                Some((range, op.items.iter().map(|item| MemberListRow::read(item.as_ref()?)).collect()))
            })
            .collect();
        if ops.is_empty() && !data.ops.is_empty() {
            return;
        }
        self.handle_list_update(MemberListUpdateParams { target, groups: data.groups.clone(), ops });
    }

    pub(super) fn handle_list_update(&self, params: MemberListUpdateParams) {
        let guild_id = params.target.guild_id;
        if self.is_member_list_updates_disabled(guild_id) {
            return;
        }
        let Some(demand) = self.get_member_list_update_demand(&params.target) else { return };
        rx::batch(|| {
            let storage_key = self.resolve_storage_key(guild_id, demand.active.channel_id);
            let key = (guild_id, storage_key);
            self.clear_ordered_list(&key, true);
            let existing = self.list(guild_id, &key.1);
            let shows_seeded_rows = self.is_seeded(&key);
            if shows_seeded_rows && !params.ops.is_empty() {
                self.seeded_list_keys.borrow_mut().remove(&key);
            }
            let Some(existing) = existing.filter(|list| list.has_received_initial_payload && !shows_seeded_rows) else {
                self.apply_list_update(&params, &demand);
                return;
            };
            if self.should_bypass_list_update_batch_for_current_user_presence(&params, &existing) {
                self.flush_pending_list_update(&key);
                self.apply_list_update(&params, &demand);
                return;
            }
            self.queue_list_update(key, params, demand);
        });
    }

    fn queue_list_update(&self, key: ListKey, params: MemberListUpdateParams, demand: MemberListUpdateDemand) {
        let pending = self.pending_list_updates.borrow_mut().remove(&key);
        let next = match pending.filter(|pending| pending.demand == demand) {
            Some(mut pending) => {
                pending.update = MemberListUpdateParams {
                    target: MemberListUpdateTarget {
                        channel_id: params.target.channel_id.or(pending.update.target.channel_id),
                        ..params.target
                    },
                    groups: params.groups,
                    ops: merge_member_list_sync_ops(pending.update.ops.into_iter().chain(params.ops)),
                };
                pending
            }
            None => {
                let due = key.clone();
                let timer = after(MEMBER_LIST_UPDATE_BATCH_MS, move || member_sidebar().flush_pending_list_update(&due));
                PendingListUpdate { _timer: timer, demand, update: params }
            }
        };
        self.pending_list_updates.borrow_mut().insert(key, next);
    }

    pub(super) fn flush_pending_list_update(&self, key: &ListKey) {
        let pending = self.pending_list_updates.borrow_mut().remove(key);
        if let Some(pending) = pending {
            self.apply_list_update(&pending.update, &pending.demand);
        }
    }

    pub(super) fn clear_pending_list_updates(&self, guild_id: Option<Id>) {
        self.pending_list_updates.borrow_mut().retain(|(guild, _), _| guild_id.is_some_and(|id| id != *guild));
    }

    /// The own status is shown at once.
    fn should_bypass_list_update_batch_for_current_user_presence(
        &self,
        params: &MemberListUpdateParams,
        list: &MemberListState,
    ) -> bool {
        let Some(user_id) = session().user_id() else { return false };
        if list.requested_ranges.is_empty() || !list.items.values().any(|item| item.user_id == user_id) {
            return false;
        }
        params.ops.iter().flat_map(|(_, items)| items).flatten().any(|row| match row {
            MemberListRow::Member { item, presence } if item.user_id == user_id => {
                member_presence_payload_changed(list, user_id, presence.as_deref())
            }
            _ => false,
        })
    }

    fn apply_list_update(&self, params: &MemberListUpdateParams, demand: &MemberListUpdateDemand) {
        let MemberListUpdateParams { target, groups, ops } = params;
        if !self.is_member_list_update_accepted(demand, target) || self.is_member_list_updates_disabled(target.guild_id) {
            return;
        }
        rx::batch(|| {
            self.register_wire_list_channel(target);
            let storage_key = self.resolve_storage_key(target.guild_id, demand.active.channel_id);
            self.write_list_rows(
                target.guild_id,
                &storage_key,
                &MemberListRowsWrite {
                    member_count: target.member_count,
                    online_count: target.online_count,
                    groups,
                    ops,
                    is_whole: false,
                    animate: false,
                    anchor: false,
                },
            );
        });
    }

    pub(super) fn register_wire_list_channel(&self, target: &MemberListUpdateTarget) {
        if let Some(channel_id) = target.channel_id {
            self.wire_list_channel_ids.borrow_mut().insert((target.guild_id, target.list_id.clone()), channel_id);
        }
    }

    pub(super) fn get_member_list_update_demand(&self, target: &MemberListUpdateTarget) -> Option<MemberListUpdateDemand> {
        let active = self.active.borrow().clone()?;
        let demand = MemberListUpdateDemand { generation: self.member_list_subscription_generation.get_untracked(), active };
        self.is_member_list_update_accepted(&demand, target).then_some(demand)
    }

    pub(super) fn is_member_list_update_demand_current(&self, demand: &MemberListUpdateDemand) -> bool {
        if demand.generation != self.member_list_subscription_generation.get_untracked()
            || self.active.borrow().as_ref() != Some(&demand.active)
        {
            return false;
        }
        let storage_key = self.resolve_storage_key(demand.active.guild_id, demand.active.channel_id);
        self.list(demand.active.guild_id, &storage_key).is_some_and(|list| !list.requested_ranges.is_empty())
    }

    pub(super) fn is_member_list_update_accepted(&self, demand: &MemberListUpdateDemand, target: &MemberListUpdateTarget) -> bool {
        let channel_id = target
            .channel_id
            .or_else(|| self.wire_list_channel_ids.borrow().get(&(target.guild_id, target.list_id.clone())).copied());
        target.guild_id == demand.active.guild_id
            && channel_id == Some(demand.active.channel_id)
            && self.is_member_list_update_demand_current(demand)
    }
}
