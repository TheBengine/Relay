// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/sticker_picker/StickerPickerConstants.ts

use ui_base::utils::app_zoom::app_rem_scale;

const STICKERS_PER_ROW: usize = 4;
pub const STICKER_SECTION_GAP: f64 = 12.0;
pub const STICKER_GRID_TRACK_WIDTH: f64 = 120.0;
const STICKER_GRID_GAP: f64 = 8.0;
const STICKER_GRID_BLOCK_END_PADDING: f64 = 8.0;

pub fn get_sticker_grid_columns(container_width: f64) -> usize {
    if container_width <= 0.0 {
        return STICKERS_PER_ROW;
    }
    let (track, gap) = (STICKER_GRID_TRACK_WIDTH * app_rem_scale(), STICKER_GRID_GAP * app_rem_scale());
    (((container_width + gap) / (track + gap)).floor() as usize).max(1)
}

pub fn get_fixed_sticker_row_height(rem_scale: f64) -> f64 {
    (STICKER_GRID_TRACK_WIDTH + STICKER_GRID_BLOCK_END_PADDING) * rem_scale
}
