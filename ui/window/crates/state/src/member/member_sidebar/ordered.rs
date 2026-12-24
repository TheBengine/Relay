// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/utils/MemberListOrdered.ts

use super::range_utils::MemberListRange;
use super::rows::MemberListRow;
use base::constants::gateway_constants::{MEMBER_LIST_RANGE_MAX_END, MEMBER_LIST_RANGE_MAX_SPAN};
use base::{Id, Str};
use host::gateway::event::{MemberListGroup, MemberListItem, MemberListOp, MemberListUpdate};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::VecDeque;

pub const MEMBER_LIST_OPS_PROTOCOL: u32 = 1;

const MEMBER_LIST_FRAME_MAX_RANGES: usize = 10;
const FNV_OFFSET_BASIS: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;
const HIDDEN_COUNT_NUDGES: [i64; 4] = [1, -1, 2, -2];

type Counts = FxHashMap<Str, i64>;

/// A row the server has told of; `None` where it says that it does not know who stands there.
#[derive(Clone, Debug)]
pub(super) struct OrderedEntry {
    pub index: u32,
    pub item: Option<MemberListRow>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct OrderedWindow {
    pub version: u64,
    pub ranges: Vec<MemberListRange>,
    pub entries: Vec<OrderedEntry>,
    pub groups: Vec<MemberListGroup>,
}

#[derive(Clone, Debug)]
pub(super) enum OrderedOp {
    Sync(MemberListRange, Vec<Option<MemberListRow>>),
    Insert(u32, Option<MemberListRow>),
    Update(u32, Option<MemberListRow>),
    Delete(u32),
    Invalidate(MemberListRange),
}

pub(super) type OrderedStep = Vec<OrderedOp>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum OrderedFrameFailure {
    Malformed,
    Base,
    Rows,
    Digest,
}
use OrderedFrameFailure::Malformed;
type Parsed<T> = Result<T, OrderedFrameFailure>;

#[derive(Debug)]
pub(super) struct OrderedFrameResult {
    /// The frame changes the window before it, rather than telling all of it.
    pub diff: bool,
    pub window: OrderedWindow,
    pub steps: VecDeque<OrderedStep>,
    /// The last step in which the person themself moves.
    pub last_step_for_user: Option<usize>,
}

fn parse_index(index: Option<u32>) -> Parsed<u32> {
    index.filter(|index| *index <= MEMBER_LIST_RANGE_MAX_END).ok_or(Malformed)
}

fn parse_range(range: Option<MemberListRange>) -> Parsed<MemberListRange> {
    range
        .filter(|(start, end)| *end <= MEMBER_LIST_RANGE_MAX_END && start <= end && end - start <= MEMBER_LIST_RANGE_MAX_SPAN)
        .ok_or(Malformed)
}

fn parse_ranges(ranges: Option<&Vec<MemberListRange>>) -> Parsed<Vec<MemberListRange>> {
    let ranges = ranges.filter(|ranges| ranges.len() <= MEMBER_LIST_FRAME_MAX_RANGES).ok_or(Malformed)?;
    let mut previous = None;
    for range in ranges {
        parse_range(Some(*range))?;
        if previous.is_some_and(|end| range.0 <= end) {
            return Err(Malformed);
        }
        previous = Some(range.1);
    }
    Ok(ranges.clone())
}

fn parse_groups(groups: &[MemberListGroup]) -> Parsed<Vec<MemberListGroup>> {
    let mut seen = FxHashSet::default();
    if groups.iter().any(|group| group.id.is_empty() || !seen.insert(group.id.clone())) {
        return Err(Malformed);
    }
    Ok(groups.to_vec())
}

fn parse_item(item: Option<&MemberListItem>) -> Parsed<Option<MemberListRow>> {
    let item = item.ok_or(Malformed)?;
    if item.group.is_absent() && item.member.is_absent() {
        return Ok(None);
    }
    match (item.group.value(), item.member.value()) {
        (Some(group), None) if !group.id.is_empty() && group.count >= 1 => Ok(MemberListRow::read(item)),
        (None, Some(member)) if member.user.value().is_some() => Ok(MemberListRow::read(item)),
        _ => Err(Malformed),
    }
}

fn parse_op(raw: &MemberListOp) -> Parsed<OrderedOp> {
    Ok(match raw.op.as_str() {
        "SYNC" => {
            let range = parse_range(raw.range)?;
            if raw.items.len() as u32 > range.1 - range.0 + 1 {
                return Err(Malformed);
            }
            OrderedOp::Sync(range, raw.items.iter().map(|item| parse_item(item.as_ref())).collect::<Parsed<_>>()?)
        }
        "INSERT" => OrderedOp::Insert(parse_index(raw.index)?, parse_item(raw.item.as_ref())?),
        "UPDATE" => OrderedOp::Update(parse_index(raw.index)?, parse_item(raw.item.as_ref())?),
        "DELETE" => OrderedOp::Delete(parse_index(raw.index)?),
        "INVALIDATE" => OrderedOp::Invalidate(parse_range(raw.range)?),
        _ => return Err(Malformed),
    })
}

fn split_steps(ops: Vec<OrderedOp>, steps: Option<&Vec<u32>>, diff: bool) -> Parsed<VecDeque<OrderedStep>> {
    let Some(sizes) = steps.filter(|_| diff) else {
        return Ok(if ops.is_empty() { VecDeque::new() } else { VecDeque::from([ops]) });
    };
    let total: u64 = sizes.iter().map(|size| u64::from(*size)).sum();
    if sizes.contains(&0) || total != ops.len() as u64 {
        return Err(Malformed);
    }
    let mut ops = ops.into_iter();
    Ok(sizes.iter().map(|size| ops.by_ref().take(*size as usize).collect()).collect())
}

fn lower_bound(entries: &[OrderedEntry], index: u32) -> usize {
    entries.partition_point(|entry| entry.index < index)
}

fn apply_op(entries: &mut Vec<OrderedEntry>, op: &OrderedOp) {
    match op {
        OrderedOp::Sync((start, end), items) => {
            let (low, high) = (lower_bound(entries, *start), lower_bound(entries, end + 1));
            let written = (*start..).zip(items).map(|(index, item)| OrderedEntry { index, item: item.clone() });
            entries.splice(low..high, written);
        }
        OrderedOp::Invalidate((start, end)) => {
            let (low, high) = (lower_bound(entries, *start), lower_bound(entries, end + 1));
            entries.drain(low..high);
        }
        OrderedOp::Insert(index, item) => {
            let position = lower_bound(entries, *index);
            entries.iter_mut().skip(position).for_each(|entry| entry.index += 1);
            entries.insert(position, OrderedEntry { index: *index, item: item.clone() });
        }
        OrderedOp::Delete(index) => {
            let position = lower_bound(entries, *index);
            if entries.get(position).is_some_and(|entry| entry.index == *index) {
                entries.remove(position);
            }
            entries.iter_mut().skip(position).for_each(|entry| entry.index -= 1);
        }
        OrderedOp::Update(index, item) => {
            let position = lower_bound(entries, *index);
            match entries.get_mut(position).filter(|entry| entry.index == *index) {
                Some(entry) => entry.item = item.clone(),
                None => entries.insert(position, OrderedEntry { index: *index, item: item.clone() }),
            }
        }
    }
}

fn is_in_ranges(index: u32, ranges: &[MemberListRange]) -> bool {
    ranges.iter().any(|(start, end)| (*start..=*end).contains(&index))
}

pub(super) fn apply_ordered_step(entries: &mut Vec<OrderedEntry>, step: &OrderedStep, ranges: &[MemberListRange]) {
    for op in step {
        apply_op(entries, op);
    }
    entries.retain(|entry| is_in_ranges(entry.index, ranges));
}

/// `getMemberListRowCount`
fn row_count(groups: &[MemberListGroup]) -> i64 {
    groups.iter().filter(|group| group.count > 0).map(|group| i64::from(group.count) + 1).sum()
}

fn compute_member_list_digest(entries: &[OrderedEntry]) -> u32 {
    entries.iter().filter_map(|entry| entry.item.as_ref()).fold(FNV_OFFSET_BASIS, |hash, item| {
        let key = match item {
            MemberListRow::Group(group) => format!("g{}:{},", group.id, group.count),
            MemberListRow::Member { item, .. } => format!("m{},", item.user_id),
        };
        key.bytes().fold(hash, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME))
    })
}

fn is_window_consistent(ranges: &[MemberListRange], entries: &[OrderedEntry], groups: &[MemberListGroup]) -> bool {
    let rows = row_count(groups);
    let mut headers = FxHashMap::default();
    let mut cursor = 0i64;
    for group in groups.iter().filter(|group| group.count > 0) {
        headers.insert(cursor, group);
        cursor += i64::from(group.count) + 1;
    }
    let expected: i64 = ranges.iter().map(|(start, end)| (i64::from(*end).min(rows - 1) - i64::from(*start) + 1).max(0)).sum();
    let mut counted = 0;
    let mut user_ids = FxHashSet::default();
    for entry in entries.iter().filter(|entry| i64::from(entry.index) < rows && is_in_ranges(entry.index, ranges)) {
        counted += 1;
        let fits = match (headers.get(&i64::from(entry.index)), &entry.item) {
            (Some(header), Some(MemberListRow::Group(group))) => *header == group,
            (Some(_), _) | (None, Some(MemberListRow::Group(_))) => false,
            (None, None) => true,
            (None, Some(MemberListRow::Member { item, .. })) => user_ids.insert(item.user_id),
        };
        if !fits {
            return false;
        }
    }
    counted == expected
}

fn op_touches_user(entries: &[OrderedEntry], op: &OrderedOp, user_id: Id) -> bool {
    let is_user = |item: &Option<MemberListRow>| item.as_ref().and_then(|item| item.user_id()) == Some(user_id);
    match op {
        OrderedOp::Insert(_, item) | OrderedOp::Update(_, item) => is_user(item),
        OrderedOp::Sync(_, items) => items.iter().any(is_user),
        OrderedOp::Delete(index) => {
            entries.get(lower_bound(entries, *index)).is_some_and(|entry| entry.index == *index && is_user(&entry.item))
        }
        OrderedOp::Invalidate(_) => false,
    }
}

pub(super) fn apply_ordered_frame(
    previous: Option<&OrderedWindow>,
    frame: &MemberListUpdate,
    user_id: Option<Id>,
) -> Result<OrderedFrameResult, OrderedFrameFailure> {
    let ranges = parse_ranges(frame.ranges.as_ref())?;
    let version = frame.version.cloned().filter(|version| *version <= MAX_SAFE_INTEGER).ok_or(Malformed)?;
    let base = frame.base.cloned();
    let digest = frame.digest.cloned();
    if base.is_some_and(|base| base > MAX_SAFE_INTEGER) || digest.is_some_and(|digest| digest > u64::from(u32::MAX)) {
        return Err(Malformed);
    }
    let groups = parse_groups(&frame.groups)?;
    let ops = frame.ops.iter().map(parse_op).collect::<Parsed<Vec<_>>>()?;
    let steps = split_steps(ops, frame.steps.as_ref(), base.is_some())?;
    let mut entries = match (base, previous) {
        (None, _) => Vec::new(),
        (Some(base), Some(previous)) if previous.version == base => previous.entries.clone(),
        _ => return Err(OrderedFrameFailure::Base),
    };
    let mut last_step_for_user = None;
    for (at, step) in steps.iter().enumerate() {
        for op in step {
            if user_id.is_some_and(|user_id| op_touches_user(&entries, op, user_id)) {
                last_step_for_user = Some(at);
            }
            apply_op(&mut entries, op);
        }
        entries.retain(|entry| is_in_ranges(entry.index, &ranges));
    }
    let rows = row_count(&groups);
    entries.retain(|entry| i64::from(entry.index) < rows && is_in_ranges(entry.index, &ranges));
    if !is_window_consistent(&ranges, &entries, &groups) {
        return Err(OrderedFrameFailure::Rows);
    }
    let is_complete = entries.iter().all(|entry| entry.item.is_some());
    if digest.is_some_and(|digest| is_complete && u64::from(compute_member_list_digest(&entries)) != digest) {
        return Err(OrderedFrameFailure::Digest);
    }
    Ok(OrderedFrameResult {
        diff: base.is_some(),
        window: OrderedWindow { version, ranges, entries, groups },
        steps,
        last_step_for_user,
    })
}

/// How many rows there are, when the last one stands inside a range.
fn known_row_count(entries: &[OrderedEntry], ranges: &[MemberListRange]) -> Option<i64> {
    let last = entries.last()?.index;
    let range = ranges.iter().find(|(start, end)| (*start..=*end).contains(&last))?;
    (last < range.1).then_some(i64::from(last) + 1)
}

fn merge_group_order(sequences: &[Vec<Str>]) -> Option<Vec<Str>> {
    let mut order: Vec<Str> = Vec::new();
    for sequence in sequences {
        // Where the next one of this sequence may stand.
        let mut next = 0;
        for id in sequence {
            match order.iter().position(|known| known == id) {
                None => order.insert(next, id.clone()),
                // The same one twice in a row stays where it is.
                Some(position) if position + 1 < next => return None,
                Some(position) => next = position,
            }
            next += 1;
        }
    }
    Some(order)
}

fn count_of(counts: &Counts, id: &Str) -> i64 {
    counts.get(id).copied().unwrap_or(0)
}

/// Where the row after the hidden groups stands, unless one of their headings would be in sight.
fn hidden_headers_fit(hidden: &[Str], counts: &Counts, start: i64, ranges: &[MemberListRange]) -> Option<i64> {
    let mut position = start;
    for id in hidden {
        if u32::try_from(position).is_ok_and(|position| is_in_ranges(position, ranges)) {
            return None;
        }
        position += count_of(counts, id) + 1;
    }
    Some(position)
}

fn fit_hidden_counts(hidden: &[Str], counts: &mut Counts, start: i64, end: Option<i64>, ranges: &[MemberListRange]) -> bool {
    let fits = |counts: &Counts| {
        hidden_headers_fit(hidden, counts, start, ranges).is_some_and(|position| end.is_none_or(|end| position == end))
    };
    if fits(counts) {
        return true;
    }
    let natural = start + hidden.iter().map(|id| count_of(counts, id) + 1).sum::<i64>();
    let deltas = end.map_or(HIDDEN_COUNT_NUDGES.to_vec(), |end| vec![end - natural]);
    for delta in deltas.into_iter().filter(|delta| *delta != 0) {
        for id in hidden.iter().rev() {
            let original = count_of(counts, id);
            if original + delta < 1 {
                continue;
            }
            counts.insert(id.clone(), original + delta);
            if fits(counts) {
                return true;
            }
            counts.insert(id.clone(), original);
        }
    }
    false
}

fn fit_hidden_groups(
    hidden: &[Str],
    counts: &mut Counts,
    final_counts: &Counts,
    start: i64,
    end: Option<i64>,
    ranges: &[MemberListRange],
) -> bool {
    let original: Vec<i64> = hidden.iter().map(|id| count_of(counts, id)).collect();
    let moved: Vec<&Str> = hidden
        .iter()
        .zip(&original)
        .filter(|(id, original)| count_of(final_counts, id) > 0 && count_of(final_counts, id) != **original)
        .map(|(id, _)| id)
        .collect();
    let mut variants = vec![Vec::new()];
    if !moved.is_empty() {
        variants.push(moved.clone());
    }
    if moved.len() > 1 {
        variants.extend(moved.iter().rev().map(|id| vec![*id]));
    }
    for variant in variants {
        for (id, original) in hidden.iter().zip(&original) {
            let count = if variant.contains(&id) { count_of(final_counts, id) } else { *original };
            counts.insert(id.clone(), count);
        }
        if fit_hidden_counts(hidden, counts, start, end, ranges) {
            return true;
        }
    }
    false
}

/// The groups between two steps: the server tells only those at the end, so the counts of the groups
/// out of sight are worked out from the headings in sight. `None` when nothing fits.
pub(super) fn derive_step_groups(
    previous: &[MemberListGroup],
    last: &[MemberListGroup],
    entries: &[OrderedEntry],
    ranges: &[MemberListRange],
) -> Option<Vec<MemberListGroup>> {
    let mut visible: Vec<(Str, i64, i64)> = Vec::new();
    for entry in entries {
        if let Some(MemberListRow::Group(group)) = &entry.item {
            if visible.iter().any(|(id, ..)| *id == group.id) {
                return None;
            }
            visible.push((group.id.clone(), i64::from(entry.index), i64::from(group.count)));
        }
    }
    let ids = |groups: &[MemberListGroup]| groups.iter().map(|group| group.id.clone()).collect::<Vec<_>>();
    let order = merge_group_order(&[ids(last), ids(previous), visible.iter().map(|(id, ..)| id.clone()).collect()])?;
    let counts_of = |groups: &[MemberListGroup]| -> Counts {
        groups.iter().map(|group| (group.id.clone(), i64::from(group.count))).collect()
    };
    let mut counts = counts_of(previous);
    let final_counts = counts_of(last);
    counts.extend(visible.iter().map(|(id, _, count)| (id.clone(), *count)));
    let mut position = 0;
    let mut hidden: Vec<Str> = Vec::new();
    for id in &order {
        let Some((_, index, count)) = visible.iter().find(|(known, ..)| known == id) else {
            if count_of(&counts, id) > 0 {
                hidden.push(id.clone());
            }
            continue;
        };
        if !fit_hidden_groups(&hidden, &mut counts, &final_counts, position, Some(*index), ranges) {
            return None;
        }
        hidden.clear();
        position = index + count + 1;
    }
    if !fit_hidden_groups(&hidden, &mut counts, &final_counts, position, known_row_count(entries, ranges), ranges) {
        return None;
    }
    let groups: Vec<MemberListGroup> = order
        .into_iter()
        .filter_map(|id| {
            let count = u32::try_from(count_of(&counts, &id)).ok().filter(|count| *count > 0)?;
            Some(MemberListGroup { id, count })
        })
        .collect();
    is_window_consistent(ranges, entries, &groups).then_some(groups)
}

/// The window as `SYNC` operations: a range and its rows.
pub(super) fn build_ordered_sync_ops(
    ranges: &[MemberListRange],
    entries: &[OrderedEntry],
    groups: &[MemberListGroup],
) -> Vec<(MemberListRange, Vec<Option<MemberListRow>>)> {
    let rows = row_count(groups);
    let by_index: FxHashMap<u32, &Option<MemberListRow>> = entries.iter().map(|entry| (entry.index, &entry.item)).collect();
    ranges
        .iter()
        .map(|&(start, end)| {
            let items = (start..=end)
                .take_while(|index| i64::from(*index) < rows)
                .map(|index| by_index.get(&index).and_then(|item| (*item).clone()))
                .collect();
            ((start, end), items)
        })
        .collect()
}

#[cfg(test)]
#[path = "ordered_tests.rs"]
mod tests;
