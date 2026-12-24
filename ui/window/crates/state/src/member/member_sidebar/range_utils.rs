// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/utils/MemberListRangeUtils.ts

use base::constants::gateway_constants::{
    MEMBER_LIST_RANGE_MAX_END, MEMBER_LIST_RANGE_MAX_SPAN, MEMBER_LIST_RANGE_PAGE_SIZE, MEMBER_LIST_RANGE_WINDOW_OVERSCAN_PAGES,
};

const MEMBER_LIST_RANGE_MAX_RANGES: usize = 10;

/// First and last row.
pub type MemberListRange = (u32, u32);
/// Sorted, apart from each other and none longer than the server allows.
pub type NormalizedMemberListRanges = Vec<MemberListRange>;

#[derive(Clone, Copy, Debug, Default)]
pub struct MemberListRangeWindowOptions<'a> {
    pub scroll_top: f64,
    pub client_height: f64,
    pub row_height: f64,
    pub buffer_rows: f64,
    pub total_rows: Option<u32>,
    pub overscan_pages: Option<u32>,
    pub row_offsets: Option<&'a [f64]>,
}

pub fn build_initial_member_list_render_window(viewport_height: f64, minimum_row_height: f64) -> NormalizedMemberListRanges {
    let end = (viewport_height / minimum_row_height).ceil() + 1.0;
    let is_known = end.is_finite() && viewport_height > 0.0 && minimum_row_height > 0.0;
    normalize_member_list_ranges(&[(0, if is_known { end as u32 } else { 64 })])
}

/// `findRowForOffset` of `PickerRowLayout.ts`: the row at a height in pixels. `row_offsets` ends with the height of them all.
pub fn find_row_for_offset(row_offsets: &[f64], pixel: f64) -> usize {
    let Some(last_row) = row_offsets.len().checked_sub(2) else { return 0 };
    if pixel <= 0.0 {
        return 0;
    }
    row_offsets.partition_point(|offset| *offset <= pixel).saturating_sub(1).min(last_row)
}

/// The first row, and the last one without regard to how many there are.
fn resolve_visible_row_bounds(options: &MemberListRangeWindowOptions) -> (f64, f64) {
    let MemberListRangeWindowOptions { scroll_top, client_height, row_height, buffer_rows, .. } = *options;
    let (first, last) = match offsets(options) {
        Some(offsets) => {
            (find_row_for_offset(offsets, scroll_top) as f64, find_row_for_offset(offsets, scroll_top + client_height) as f64)
        }
        None => ((scroll_top / row_height).floor(), ((scroll_top + client_height) / row_height).ceil()),
    };
    let start = (first - buffer_rows).max(0.0);
    (start, (last + buffer_rows).max(start))
}

fn offsets<'a>(options: &MemberListRangeWindowOptions<'a>) -> Option<&'a [f64]> {
    options.row_offsets.filter(|offsets| offsets.len() >= 2)
}

pub fn are_normalized_member_list_ranges_equal(left: &[MemberListRange], right: &[MemberListRange]) -> bool {
    left == right
}

pub fn are_normalized_member_list_ranges_covered(inner: &[MemberListRange], outer: &[MemberListRange]) -> bool {
    let mut outer = outer.iter().peekable();
    inner.iter().all(|(start, end)| {
        while outer.next_if(|(_, outer_end)| outer_end < start).is_some() {}
        outer.peek().is_some_and(|(outer_start, outer_end)| outer_start <= start && outer_end >= end)
    })
}

pub fn normalize_member_list_ranges(ranges: &[MemberListRange]) -> NormalizedMemberListRanges {
    let mut sanitized: Vec<MemberListRange> = ranges
        .iter()
        .filter(|(start, _)| *start <= MEMBER_LIST_RANGE_MAX_END)
        .map(|(start, end)| (*start, MEMBER_LIST_RANGE_MAX_END.min(*end.max(start))))
        .collect();
    sanitized.sort_by_key(|(start, _)| *start);
    let mut merged: Vec<MemberListRange> = Vec::with_capacity(sanitized.len());
    for (start, end) in sanitized {
        match merged.last_mut() {
            Some(last) if start <= last.1 + 1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    let mut chunks = Vec::with_capacity(merged.len());
    for (start, end) in merged {
        let mut chunk_start = start;
        while chunk_start <= end && chunks.len() < MEMBER_LIST_RANGE_MAX_RANGES {
            let chunk_end = end.min(chunk_start + MEMBER_LIST_RANGE_MAX_SPAN);
            chunks.push((chunk_start, chunk_end));
            chunk_start = chunk_end + 1;
        }
    }
    chunks
}

/// The pages to ask the server for.
pub fn build_member_list_range_window(options: &MemberListRangeWindowOptions) -> NormalizedMemberListRanges {
    if offsets(options).is_none() && options.row_height <= 0.0 {
        return vec![(0, MEMBER_LIST_RANGE_MAX_SPAN)];
    }
    if options.total_rows == Some(0) {
        return Vec::new();
    }
    let overscan = options.overscan_pages.unwrap_or(MEMBER_LIST_RANGE_WINDOW_OVERSCAN_PAGES);
    let (start, unclamped_end) = resolve_visible_row_bounds(options);
    let last_row = options.total_rows.map(|rows| rows - 1);
    let end = last_row.map_or(unclamped_end, |last| unclamped_end.min(f64::from(last)));
    let page_of = |row: f64| row as u32 / MEMBER_LIST_RANGE_PAGE_SIZE;
    let mut first_page = page_of(start).saturating_sub(overscan);
    let mut last_page = page_of(end).saturating_add(overscan).max(first_page);
    if let Some(last) = last_row {
        let max_page = last / MEMBER_LIST_RANGE_PAGE_SIZE;
        first_page = first_page.min(max_page);
        last_page = last_page.min(max_page);
    }
    let mut ranges = Vec::new();
    if first_page > 0 {
        ranges.push((0, MEMBER_LIST_RANGE_MAX_SPAN));
    }
    for page in first_page..=last_page {
        let page_start = page.saturating_mul(MEMBER_LIST_RANGE_PAGE_SIZE);
        if page_start > MEMBER_LIST_RANGE_MAX_END {
            break;
        }
        ranges.push((page_start, page_start + MEMBER_LIST_RANGE_MAX_SPAN));
    }
    normalize_member_list_ranges(&ranges)
}

/// The rows to draw.
pub fn build_member_list_render_window(options: &MemberListRangeWindowOptions) -> NormalizedMemberListRanges {
    if offsets(options).is_none() && options.row_height <= 0.0 {
        return vec![(0, MEMBER_LIST_RANGE_MAX_SPAN)];
    }
    if options.total_rows == Some(0) {
        return Vec::new();
    }
    let (start, unclamped_end) = resolve_visible_row_bounds(options);
    let end = options.total_rows.map_or(unclamped_end, |rows| unclamped_end.min(f64::from(rows - 1)));
    vec![(start as u32, end as u32)]
}

pub fn is_index_in_member_list_ranges(index: u32, ranges: &[MemberListRange]) -> bool {
    ranges.iter().any(|(start, end)| (*start..=*end).contains(&index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(normalize_member_list_ranges(&[(100, 199), (0, 99)]), [(0, 99), (100, 199)]);
        assert_eq!(normalize_member_list_ranges(&[(5, 3), (300, 310), (100_001, 100_002)]), [(5, 5), (300, 310)]);
        assert_eq!(normalize_member_list_ranges(&[(0, 5000)]).len(), 10);
        assert!(are_normalized_member_list_ranges_covered(&[(3, 9), (120, 130)], &[(0, 99), (100, 199)]));
        assert!(!are_normalized_member_list_ranges_covered(&[(90, 110)], &[(0, 99), (100, 199)]));
        assert!(are_normalized_member_list_ranges_covered(&[], &[]) && !are_normalized_member_list_ranges_covered(&[(0, 1)], &[]));

        let mut options = MemberListRangeWindowOptions {
            scroll_top: 44.0 * 450.0,
            client_height: 440.0,
            row_height: 44.0,
            buffer_rows: 10.0,
            total_rows: Some(520),
            ..Default::default()
        };
        assert_eq!(build_member_list_range_window(&options), [(0, 99), (300, 399), (400, 499), (500, 599)]);
        assert_eq!(build_member_list_render_window(&options), [(440, 470)]);
        let offsets = [0.0, 40.0, 84.0, 128.0];
        options = MemberListRangeWindowOptions { row_offsets: Some(&offsets), scroll_top: 41.0, client_height: 43.0, ..Default::default() };
        assert_eq!(build_member_list_render_window(&options), [(1, 2)]);
        assert_eq!(build_initial_member_list_render_window(0.0, 40.0), [(0, 64)]);
    }
}
