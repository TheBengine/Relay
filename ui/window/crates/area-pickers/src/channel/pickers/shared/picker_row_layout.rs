// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/PickerRowLayout.ts

pub const PICKER_CATEGORY_HEADER_HEIGHT: f64 = 32.0;
pub const PICKER_CATEGORY_HEADER_GAP: f64 = 8.0;

/// The row at `pixel`; `row_offsets` ends with the height of them all.
pub fn find_row_for_offset(row_offsets: &[f64], pixel: f64) -> usize {
    let Some(last_row) = row_offsets.len().checked_sub(2) else { return 0 };
    if pixel <= 0.0 {
        return 0;
    }
    row_offsets.partition_point(|offset| *offset <= pixel).saturating_sub(1).min(last_row)
}

pub struct RowHeights {
    pub header_height_px: f64,
    pub row_height_px: f64,
    pub section_gap: f64,
}

/// `is_header` of every row.
pub fn build_row_offsets(is_header: &[bool], heights: &RowHeights) -> Vec<f64> {
    let mut offsets = Vec::with_capacity(is_header.len() + 1);
    let mut running = 0.0;
    offsets.push(running);
    for (i, header) in is_header.iter().enumerate() {
        if *header {
            running += heights.header_height_px;
        } else {
            running += heights.row_height_px;
            if is_header.get(i + 1) == Some(&true) {
                running += heights.section_gap;
            }
        }
        offsets.push(running);
    }
    offsets
}

/// The rows to draw.
pub fn get_row_window(
    offsets: &[f64],
    scroll_top: f64,
    viewport_height: f64,
    lead_rows: usize,
) -> std::ops::Range<usize> {
    let total_rows = offsets.len().saturating_sub(1);
    if total_rows == 0 || viewport_height.is_nan() || viewport_height <= 0.0 {
        return 0..0;
    }
    let scroll_top = if scroll_top.is_finite() { scroll_top.max(0.0) } else { 0.0 };
    let first = find_row_for_offset(offsets, scroll_top).saturating_sub(lead_rows);
    let last = (find_row_for_offset(offsets, scroll_top + viewport_height) + lead_rows).min(total_rows - 1);
    first..last + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows() {
        let heights = RowHeights { header_height_px: 40.0, row_height_px: 48.0, section_gap: 12.0 };
        let offsets = build_row_offsets(&[true, false, false, true, false], &heights);
        assert_eq!(offsets, [0.0, 40.0, 88.0, 148.0, 188.0, 236.0]);
        let found =
            [-5.0, 0.0, 39.9, 40.0, 147.0, 148.0, 235.0, 236.0, 900.0].map(|y| find_row_for_offset(&offsets, y));
        assert_eq!(found, [0, 0, 0, 1, 2, 3, 4, 4, 4]);
        assert_eq!(find_row_for_offset(&[0.0], 10.0), 0);
        assert_eq!(get_row_window(&offsets, 45.0, 60.0, 0), 1..3);
        assert_eq!(get_row_window(&offsets, 45.0, 60.0, 2), 0..5);
        assert_eq!(get_row_window(&offsets, 45.0, 0.0, 2), 0..0);
        assert_eq!(get_row_window(&[0.0], 0.0, 60.0, 2), 0..0);
    }
}
