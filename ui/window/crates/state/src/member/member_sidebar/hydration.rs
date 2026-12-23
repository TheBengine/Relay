// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/utils/MemberListHydration.ts

use super::layout::{build_member_list_layout, get_group_layout_for_row, get_total_rows_from_layout};
use super::range_utils::{normalize_member_list_ranges, MemberListRange, NormalizedMemberListRanges};
use host::gateway::event::MemberListGroup;

/// The parts of `ranges` whose people are known; headings and rows past the end count as known.
pub fn get_hydrated_member_list_ranges_from_normalized(
    member_count: u32,
    groups: &[MemberListGroup],
    has_item: impl Fn(u32) -> bool,
    ranges: &[MemberListRange],
) -> NormalizedMemberListRanges {
    if ranges.is_empty() {
        return Vec::new();
    }
    let layouts = build_member_list_layout(groups);
    let total_rows = if layouts.is_empty() { member_count } else { get_total_rows_from_layout(&layouts) };
    let Some(last_row) = total_rows.checked_sub(1) else { return ranges.to_vec() };
    let is_hydrated = |row: u32| {
        get_group_layout_for_row(&layouts, row).is_some_and(|layout| layout.header_row_index == row) || has_item(row)
    };
    let mut hydrated = Vec::new();
    for &(start, end) in ranges {
        if start > last_row {
            hydrated.push((start, end));
            continue;
        }
        let inspect_end = end.min(last_row);
        let mut from = None;
        for row in start..=inspect_end {
            if is_hydrated(row) {
                from = from.or(Some(row));
            } else if let Some(from) = from.take() {
                hydrated.push((from, row - 1));
            }
        }
        if let Some(from) = from {
            hydrated.push((from, end));
        } else if inspect_end < end {
            hydrated.push((inspect_end + 1, end));
        }
    }
    normalize_member_list_ranges(&hydrated)
}
