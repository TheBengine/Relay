// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/ComputeColumns.ts

pub use ui_base::utils::app_zoom::app_rem_scale;

pub const MASONRY_TILE_SPACING_PX: f64 = 8.0;

pub fn compute_masonry_columns(container_width: f64, min_columns: usize) -> usize {
    columns_for(container_width, min_columns, app_rem_scale())
}

fn columns_for(container_width: f64, min_columns: usize, scale: f64) -> usize {
    if container_width <= 0.0 {
        return min_columns;
    }
    let columns = (container_width / scale + MASONRY_TILE_SPACING_PX) / (200.0 + MASONRY_TILE_SPACING_PX);
    (columns.floor() as usize).min(8).max(min_columns)
}

#[test]
fn columns() {
    assert_eq!([0.0, 100.0, 407.0, 408.0, 1e5].map(|width| columns_for(width, 1, 1.0)), [1, 1, 1, 2, 8]);
}
