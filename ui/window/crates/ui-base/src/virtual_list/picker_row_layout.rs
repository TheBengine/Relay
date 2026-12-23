// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/PickerRowLayout.ts

pub const PICKER_CATEGORY_HEADER_HEIGHT: f64 = 32.0;
pub const PICKER_CATEGORY_HEADER_GAP: f64 = 8.0;

/// `row_offsets` has one entry more than there are rows: where the last one ends.
pub fn find_row_for_offset(row_offsets: &[f64], pixel: f64) -> usize {
    let Some(last_row) = row_offsets.len().checked_sub(2) else { return 0 };
    if pixel <= 0.0 {
        return 0;
    }
    if pixel >= row_offsets[last_row + 1] {
        return last_row;
    }
    row_offsets[..=last_row].partition_point(|offset| *offset <= pixel).saturating_sub(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Header,
    Items,
}

pub fn build_row_offsets(
    row_kinds: &[RowKind],
    header_height_px: f64,
    row_height_px: f64,
    section_gap: f64,
) -> Vec<f64> {
    let mut offsets = Vec::with_capacity(row_kinds.len() + 1);
    let mut running = 0.0;
    offsets.push(running);
    for (i, kind) in row_kinds.iter().enumerate() {
        if *kind == RowKind::Header {
            running += header_height_px;
        } else {
            running += row_height_px;
            if row_kinds.get(i + 1) == Some(&RowKind::Header) {
                running += section_gap;
            }
        }
        offsets.push(running);
    }
    offsets
}

/// The rows to make: `for row in window.rows()`. `last_row` counts, and is before `first_row` for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowWindow {
    pub first_row: usize,
    pub last_row: isize,
}

impl RowWindow {
    pub fn rows(self) -> std::ops::Range<usize> {
        self.first_row..usize::try_from(self.last_row + 1).unwrap_or(0).max(self.first_row)
    }
}

pub fn get_row_window(offsets: &[f64], scroll_top: f64, viewport_height: f64, lead_rows: usize) -> RowWindow {
    let total_rows = offsets.len().saturating_sub(1);
    // Not a number is no height either.
    if total_rows == 0 || viewport_height.is_nan() || viewport_height <= 0.0 {
        return RowWindow { first_row: 0, last_row: -1 };
    }
    let scroll_top = if scroll_top.is_finite() { scroll_top.max(0.0) } else { 0.0 };
    RowWindow {
        first_row: find_row_for_offset(offsets, scroll_top).saturating_sub(lead_rows),
        last_row: (total_rows - 1).min(find_row_for_offset(offsets, scroll_top + viewport_height) + lead_rows) as isize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RowKind::{Header, Items};

    #[test]
    fn rows_are_found_by_pixel() {
        let offsets = build_row_offsets(&[Header, Items, Items, Header, Items], 32.0, 40.0, 8.0);
        assert_eq!(offsets, [0.0, 32.0, 72.0, 120.0, 152.0, 192.0]);
        assert_eq!([-1.0, 0.0, 31.9, 32.0, 119.0, 120.0, 191.0, 192.0, 999.0].map(|p| find_row_for_offset(&offsets, p)), [0, 0, 0, 1, 2, 3, 4, 4, 4]);
        assert_eq!(get_row_window(&offsets, 75.0, 50.0, 1), RowWindow { first_row: 1, last_row: 4 });
        assert_eq!(get_row_window(&offsets, 0.0, 0.0, 1).rows(), 0..0);
        assert_eq!((find_row_for_offset(&[], 3.0), find_row_for_offset(&[0.0], 3.0)), (0, 0));
    }
}
