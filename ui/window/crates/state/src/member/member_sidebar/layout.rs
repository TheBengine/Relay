// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/utils/MemberListLayout.ts

use base::Str;
use host::gateway::event::MemberListGroup;

#[derive(Clone, Debug, PartialEq)]
pub struct MemberListGroupLayout {
    pub id: Str,
    pub count: u32,
    pub header_row_index: u32,
    pub member_start_index: u32,
    pub member_end_index: u32,
    pub row_end_index: u32,
}

pub fn build_member_list_layout(groups: &[MemberListGroup]) -> Vec<MemberListGroupLayout> {
    let mut row_index = 0u32;
    let mut member_index = 0u32;
    let mut layouts = Vec::with_capacity(groups.len());
    for group in groups.iter().filter(|group| group.count > 0) {
        let row_end_index = row_index.saturating_add(group.count);
        let member_end_index = member_index.saturating_add(group.count - 1);
        layouts.push(MemberListGroupLayout {
            id: group.id.clone(),
            count: group.count,
            header_row_index: row_index,
            member_start_index: member_index,
            member_end_index,
            row_end_index,
        });
        row_index = row_end_index.saturating_add(1);
        member_index = member_end_index.saturating_add(1);
    }
    layouts
}

pub fn get_total_rows_from_layout(layouts: &[MemberListGroupLayout]) -> u32 {
    layouts.last().map_or(0, |last| last.row_end_index.saturating_add(1))
}

/// Where each row begins, in pixels, and at the end where the last one ends.
pub fn build_member_list_row_offsets(
    layouts: &[MemberListGroupLayout],
    total_rows: u32,
    member_height: f64,
    header_height: f64,
) -> Vec<f64> {
    let mut offsets = Vec::with_capacity(total_rows as usize + 1);
    offsets.push(0.0);
    let mut headers = layouts.iter().map(|layout| layout.header_row_index).peekable();
    let mut offset = 0.0;
    for row in 0..total_rows {
        while headers.next_if(|header| *header < row).is_some() {}
        offset += if headers.next_if_eq(&row).is_some() { header_height } else { member_height };
        offsets.push(offset);
    }
    offsets
}

pub fn get_total_member_count(groups: &[MemberListGroup]) -> u32 {
    groups.iter().fold(0, |sum, group| sum.saturating_add(group.count))
}

pub fn get_group_layout_for_row(layouts: &[MemberListGroupLayout], row_index: u32) -> Option<&MemberListGroupLayout> {
    let after = layouts.partition_point(|layout| layout.header_row_index <= row_index);
    layouts.get(after.checked_sub(1)?).filter(|layout| row_index <= layout.row_end_index)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemberListScrollSpan {
    pub top: f64,
    pub height: f64,
}

pub fn quantize_member_list_scroll_span(scroll_top: f64, viewport_height: f64, chunk_px: f64) -> MemberListScrollSpan {
    let chunk = if chunk_px.is_finite() && chunk_px > 0.0 { chunk_px } else { 1.0 };
    let safe = |value: f64| if value.is_finite() { value.max(0.0) } else { 0.0 };
    let (scroll_top, viewport_height) = (safe(scroll_top), safe(viewport_height));
    let first_chunk = (scroll_top / chunk).floor() - 1.0;
    let last_chunk = ((scroll_top + viewport_height) / chunk).ceil() + 1.0;
    let top = (first_chunk * chunk).max(0.0);
    MemberListScrollSpan { top, height: (last_chunk * chunk - top).max(0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_groups() {
        let group = |id: &'static str, count| MemberListGroup { id: id.into(), count };
        let layouts = build_member_list_layout(&[group("online", 2), group("5", 0), group("offline", 1)]);
        assert_eq!(layouts.len(), 2);
        assert_eq!((layouts[1].header_row_index, layouts[1].member_start_index, layouts[1].row_end_index), (3, 2, 4));
        assert_eq!(get_total_rows_from_layout(&layouts), 5);
        assert_eq!(build_member_list_row_offsets(&layouts, 5, 44.0, 40.0), [0.0, 40.0, 84.0, 128.0, 168.0, 212.0]);
        assert_eq!(get_group_layout_for_row(&layouts, 2).unwrap().id, "online");
        assert!(get_group_layout_for_row(&layouts, 5).is_none());
        assert_eq!(quantize_member_list_scroll_span(500.0, 300.0, 200.0), MemberListScrollSpan { top: 200.0, height: 800.0 });
    }
}
