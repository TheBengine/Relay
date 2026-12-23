// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a list holds and how new rows get into it.

use super::hydration::get_hydrated_member_list_ranges_from_normalized;
use super::layout::{build_member_list_layout, get_total_member_count, get_total_rows_from_layout};
use super::range_utils::{is_index_in_member_list_ranges, normalize_member_list_ranges, MemberListRange, NormalizedMemberListRanges};
use super::rows::{are_member_identities_equal, BootStateMemberList, MemberListMember, MemberListRow};
use super::updates::SyncOp;
use super::{MemberSidebarStore, LOGGER};
use crate::member::guild_members::later::soon;
use crate::user::custom_status::{from_gateway_custom_status, CustomStatus};
use crate::user::custom_status_emitter::custom_status_emitter;
use crate::{guild_members, guilds};
use base::constants::status_constants::status_types;
use base::{Id, Str};
use host::gateway::event::MemberListGroup;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How the rows move when they change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemberListMotion {
    pub seq: u32,
    pub animate: bool,
    pub anchor: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MemberListState {
    pub has_received_initial_payload: bool,
    pub member_count: u32,
    pub online_count: u32,
    pub groups: Rc<Vec<MemberListGroup>>,
    pub rows: Rc<BTreeMap<u32, MemberListRow>>,
    /// The people among the rows.
    pub items: Rc<BTreeMap<u32, Rc<MemberListMember>>>,
    pub(super) members_by_user_id: Rc<FxHashMap<Id, Rc<MemberListMember>>>,
    pub requested_ranges: NormalizedMemberListRanges,
    /// The parts of `requested_ranges` that are here.
    pub subscribed_ranges: NormalizedMemberListRanges,
    /// Each one of `StatusTypes`.
    pub presences: Rc<FxHashMap<Id, Str>>,
    pub mobile_user_ids: Rc<FxHashSet<Id>>,
    pub(super) custom_statuses: Rc<FxHashMap<Id, Option<CustomStatus>>>,
    /// Also of people who are out of sight now.
    pub(super) known_custom_statuses: Rc<FxHashMap<Id, Option<CustomStatus>>>,
    pub motion: MemberListMotion,
}

impl MemberListState {
    /// `createEmptyListState`
    pub(super) fn new(requested_ranges: &[MemberListRange]) -> Self {
        Self { requested_ranges: normalize_member_list_ranges(requested_ranges), ..Default::default() }
    }

    pub(super) fn custom_status(&self, user_id: Id) -> Option<Option<CustomStatus>> {
        self.custom_statuses.get(&user_id).or_else(|| self.known_custom_statuses.get(&user_id)).cloned()
    }

    /// `listStateContainsUser`
    pub(super) fn contains_user(&self, user_id: Id) -> bool {
        self.rows.values().any(|row| row.user_id() == Some(user_id))
            || self.presences.contains_key(&user_id)
            || self.custom_statuses.contains_key(&user_id)
            || self.known_custom_statuses.contains_key(&user_id)
    }

    /// `pruneListStateToRanges`
    pub(super) fn pruned_to(&self, requested_ranges: NormalizedMemberListRanges) -> Self {
        let mut next = self.clone();
        Rc::make_mut(&mut next.rows).retain(|index, _| is_index_in_member_list_ranges(*index, &requested_ranges));
        Rc::make_mut(&mut next.items).retain(|index, _| is_index_in_member_list_ranges(*index, &requested_ranges));
        next.members_by_user_id = Rc::new(next.items.values().map(|item| (item.user_id, item.clone())).collect());
        let members = next.members_by_user_id.clone();
        Rc::make_mut(&mut next.presences).retain(|id, _| members.contains_key(id));
        let presences = next.presences.clone();
        Rc::make_mut(&mut next.mobile_user_ids).retain(|id| presences.contains_key(id));
        Rc::make_mut(&mut next.custom_statuses).retain(|id, _| members.contains_key(id));
        next.subscribed_ranges = if self.has_received_initial_payload {
            let items = next.items.clone();
            get_hydrated_member_list_ranges_from_normalized(
                self.member_count,
                &self.groups,
                |row| items.contains_key(&row),
                &requested_ranges,
            )
        } else {
            Vec::new()
        };
        next.requested_ranges = requested_ranges;
        next
    }
}

pub(super) struct MemberListRowsWrite<'a> {
    pub member_count: u32,
    pub online_count: u32,
    pub groups: &'a [MemberListGroup],
    pub ops: &'a [SyncOp],
    /// The operations tell everything that is known (the ordered protocol).
    pub is_whole: bool,
    pub animate: bool,
    pub anchor: bool,
}

/// `normalizeStatus`
pub(super) fn normalize_status(status: &str) -> Str {
    Str::Static(match status.to_lowercase().as_str() {
        "online" => status_types::ONLINE,
        "idle" => status_types::IDLE,
        "dnd" => status_types::DND,
        _ => status_types::OFFLINE,
    })
}

/// `convertRow`: with the person of the list where nothing about them changed.
fn convert_row(row: &MemberListRow, retained: &FxHashMap<Id, Rc<MemberListMember>>) -> Option<MemberListRow> {
    match row {
        MemberListRow::Group(group) => (group.count > 0).then(|| row.clone()),
        MemberListRow::Member { item, presence } => {
            let known = retained.get(&item.user_id).filter(|known| are_member_identities_equal(&known.member, &item.member));
            Some(MemberListRow::Member { item: known.unwrap_or(item).clone(), presence: presence.clone() })
        }
    }
}

/// The people of the rows, collected in the order of the rows.
#[derive(Default)]
struct Collected {
    items: BTreeMap<u32, Rc<MemberListMember>>,
    members_by_user_id: FxHashMap<Id, Rc<MemberListMember>>,
    presences: FxHashMap<Id, Str>,
    mobile_user_ids: FxHashSet<Id>,
    custom_statuses: FxHashMap<Id, Option<CustomStatus>>,
    known_custom_statuses: Rc<FxHashMap<Id, Option<CustomStatus>>>,
    changed_custom_statuses: Vec<Id>,
    duplicates: FxHashSet<Id>,
}

impl Collected {
    fn record_custom_status(&mut self, user_id: Id, custom_status: Option<CustomStatus>) {
        self.custom_statuses.insert(user_id, custom_status.clone());
        if self.known_custom_statuses.get(&user_id) != Some(&custom_status) {
            if !self.changed_custom_statuses.contains(&user_id) {
                self.changed_custom_statuses.push(user_id);
            }
            Rc::make_mut(&mut self.known_custom_statuses).insert(user_id, custom_status);
        }
    }

    fn visit(&mut self, index: u32, row: &MemberListRow, group_id: Option<&Str>) {
        let MemberListRow::Member { item, presence } = row else { return };
        let user_id = item.user_id;
        if self.members_by_user_id.insert(user_id, item.clone()).is_some() {
            self.duplicates.insert(user_id);
        }
        self.items.insert(index, item.clone());
        let presence = presence.as_deref();
        let status = presence
            .and_then(|presence| presence.status.value())
            .filter(|status| !status.is_empty())
            .map(|status| normalize_status(status));
        let is_offline = status.as_ref().is_some_and(|status| status == status_types::OFFLINE);
        if let Some(status) = status {
            self.presences.insert(user_id, status);
            if !is_offline && presence.is_some_and(|presence| presence.mobile.or(false)) {
                self.mobile_user_ids.insert(user_id);
            }
        }
        if let Some(presence) = presence.filter(|presence| presence.custom_status.is_present()) {
            self.record_custom_status(user_id, from_gateway_custom_status(presence.custom_status.value()));
        } else if (is_offline || (presence.is_none() && group_id.is_some_and(|id| id == "offline")))
            && self.known_custom_statuses.get(&user_id).is_some_and(|known| known.is_some())
        {
            self.record_custom_status(user_id, None);
        }
    }
}

impl MemberSidebarStore {
    pub(super) fn write_list_rows(&self, guild_id: Id, storage_key: &Str, write: &MemberListRowsWrite) {
        let list = self.list(guild_id, storage_key).map_or_else(MemberListState::default, |list| (*list).clone());
        let mut op_rows: BTreeMap<u32, Option<MemberListRow>> = BTreeMap::new();
        for ((start, end), items) in write.ops {
            op_rows.extend((*start..=*end).map(|index| (index, None)));
            let mut next_index = *start;
            for item in items {
                match item.as_ref().and_then(|row| convert_row(row, &list.members_by_user_id)) {
                    Some(row) => {
                        op_rows.insert(next_index, Some(row));
                    }
                    None if item.as_ref().is_some_and(|row| row.is_empty_group()) => continue,
                    None => {}
                }
                next_index += 1;
            }
        }
        let visible: Vec<MemberListGroup> = write.groups.iter().filter(|group| group.count > 0).cloned().collect();
        let groups = if *list.groups == visible { list.groups.clone() } else { Rc::new(visible) };
        let layouts = build_member_list_layout(&groups);
        let total_members = write.member_count.max(get_total_member_count(&groups));
        let total_rows = if layouts.is_empty() { total_members } else { get_total_rows_from_layout(&layouts) };

        let mut indexes: Vec<u32> = Vec::new();
        if list.requested_ranges.is_empty() {
            indexes.extend(list.rows.keys().chain(op_rows.keys()).copied().filter(|index| *index < total_rows));
            indexes.sort_unstable();
            indexes.dedup();
        } else if let Some(last_row) = total_rows.checked_sub(1) {
            for (start, end) in &list.requested_ranges {
                indexes.extend(*start..=(*end).min(last_row));
            }
        }
        let mut rows = BTreeMap::new();
        let mut collected = Collected { known_custom_statuses: list.known_custom_statuses.clone(), ..Default::default() };
        let mut layout_cursor = layouts.iter().peekable();
        for index in indexes {
            let row = match op_rows.remove(&index) {
                Some(told) => told,
                None if write.is_whole => None,
                None => list.rows.get(&index).cloned(),
            };
            let Some(row) = row else { continue };
            if layouts.is_empty() {
                collected.visit(index, &row, None);
            } else {
                while layout_cursor.next_if(|layout| layout.row_end_index < index).is_some() {}
                if let Some(layout) = layout_cursor.peek().filter(|layout| index > layout.header_row_index) {
                    collected.visit(index, &row, Some(&layout.id));
                }
            }
            rows.insert(index, row);
        }
        for item in collected.items.values() {
            guild_members().hydrate_if_missing(guild_id, &item.member);
        }
        let subscribed_ranges = get_hydrated_member_list_ranges_from_normalized(
            total_members,
            &groups,
            |row| collected.items.contains_key(&row),
            &list.requested_ranges,
        );
        self.put_list(
            guild_id,
            storage_key,
            MemberListState {
                has_received_initial_payload: true,
                member_count: write.member_count,
                online_count: write.online_count,
                groups,
                rows: Rc::new(rows),
                items: Rc::new(collected.items),
                members_by_user_id: Rc::new(collected.members_by_user_id),
                requested_ranges: list.requested_ranges,
                subscribed_ranges,
                presences: Rc::new(collected.presences),
                mobile_user_ids: Rc::new(collected.mobile_user_ids),
                custom_statuses: Rc::new(collected.custom_statuses),
                known_custom_statuses: collected.known_custom_statuses,
                motion: MemberListMotion { seq: list.motion.seq + 1, animate: write.animate, anchor: write.anchor },
            },
        );
        if !collected.duplicates.is_empty() {
            LOGGER.warn(format!(
                "Duplicate member rows received in list update of {guild_id}, {storage_key}: {:?}",
                collected.duplicates.iter().take(25).collect::<Vec<_>>()
            ));
        }
        let changed = collected.changed_custom_statuses;
        if !changed.is_empty() {
            let storage_key = storage_key.clone();
            soon(move || {
                for user_id in changed {
                    custom_status_emitter().emit_member_list_change(guild_id, &storage_key, user_id);
                }
            });
        }
    }

    /// Shows the lists of the last start until the server tells its own.
    pub fn seed_from_boot_state(&self, lists: &[BootStateMemberList]) {
        rx::batch(|| {
            for list in lists {
                if guilds().get_guild(list.guild_id).is_none() || list.rows.is_empty() {
                    continue;
                }
                let mut sorted: Vec<&(u32, MemberListRow)> = list.rows.iter().collect();
                sorted.sort_by_key(|(index, _)| *index);
                let mut runs: Vec<SyncOp> = Vec::new();
                for (index, row) in sorted {
                    match runs.last_mut() {
                        Some(((_, end), items)) if *end + 1 == *index => {
                            *end = *index;
                            items.push(Some(row.clone()));
                        }
                        _ => runs.push(((*index, *index), vec![Some(row.clone())])),
                    }
                }
                let storage_key = self.resolve_storage_key(list.guild_id, list.channel_id);
                self.seeded_guild_ids.borrow_mut().insert(list.guild_id);
                self.seeded_list_keys.borrow_mut().insert((list.guild_id, storage_key.clone()));
                let ranges: Vec<MemberListRange> = runs.iter().map(|(range, _)| *range).collect();
                self.put_list(list.guild_id, &storage_key, MemberListState::new(&ranges));
                self.write_list_rows(
                    list.guild_id,
                    &storage_key,
                    &MemberListRowsWrite {
                        member_count: list.member_count,
                        online_count: list.online_count,
                        groups: &list.groups,
                        ops: &runs,
                        is_whole: false,
                        animate: false,
                        anchor: false,
                    },
                );
            }
            for list in lists.iter().rev() {
                let storage_key = self.resolve_storage_key(list.guild_id, list.channel_id);
                self.remember_list_channel(list.guild_id, &storage_key, list.channel_id);
            }
        });
    }

    /// The lists last looked at, the present one first.
    pub fn capture_recent_lists(&self, max_rows: usize) -> Vec<BootStateMemberList> {
        let recent: Vec<_> =
            self.list_channels_by_recency.borrow().iter().rev().map(|(key, channel_id)| (key.clone(), *channel_id)).collect();
        let mut lists: Vec<BootStateMemberList> = Vec::new();
        for ((guild_id, list_id), channel_id) in recent {
            let Some(list) = self.list(guild_id, &list_id).filter(|list| list.has_received_initial_payload) else { continue };
            lists.push(BootStateMemberList {
                guild_id,
                channel_id,
                list_id,
                groups: (*list.groups).clone(),
                rows: list.rows.iter().take(max_rows).map(|(index, row)| (*index, row.clone())).collect(),
                member_count: list.member_count,
                online_count: list.online_count,
            });
        }
        let active = self.active.borrow().as_ref().map(|active| (active.guild_id, active.channel_id));
        lists.sort_by_key(|list| Some((list.guild_id, list.channel_id)) != active);
        lists
    }

    pub(super) fn remember_list_channel(&self, guild_id: Id, list_id: &Str, channel_id: Id) {
        let mut recent = self.list_channels_by_recency.borrow_mut();
        let key = (guild_id, list_id.clone());
        recent.shift_remove(&key);
        recent.insert(key, channel_id);
    }
}
