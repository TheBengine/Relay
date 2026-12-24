// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/EmojiPickerConstants.ts

use crate::channel::pickers::shared::compute_columns::app_rem_scale;
use base::unicode_emojis::{to_code_points, unicode_emojis, SPRITES_BASE_PER_ROW, SPRITES_SKIN_TONE_PER_ROW};
use css::files;
use state::emoji::emoji_types::FlatEmoji;
use ui_base::theme::rem_from_px;
use view::prelude::*;

pub const EMOJI_CLAP: &str = "\u{1F44F}";
const EMOJI_SPRITE_SIZE: f64 = 32.0;
pub const EMOJI_ROW_HEIGHT: f64 = 48.0;
pub const EMOJIS_PER_ROW: usize = 9;
const EMOJIS_PER_ROW_MIN: usize = 5;
pub const EMOJI_SECTION_GAP: f64 = 12.0;
pub const EMOJI_GRID_TRACK_WIDTH: f64 = EMOJI_ROW_HEIGHT;
pub const EMOJI_GRID_SCROLLER_PADDING_WIDTH: f64 = 8.0;
pub const EMOJI_PICKER_GRID_ID: &str = "emoji-picker-grid";

pub fn get_emoji_picker_cell_id(row: i32, column: i32) -> Str {
    format!("{EMOJI_PICKER_GRID_ID}-{row}-{column}").into()
}

pub fn get_emoji_grid_columns(container_width: f64) -> usize {
    if container_width <= 0.0 {
        return EMOJIS_PER_ROW;
    }
    let columns = (container_width / (EMOJI_GRID_TRACK_WIDTH * app_rem_scale())).floor() as usize;
    columns.max(EMOJIS_PER_ROW_MIN)
}

/// Standard size, and twice as sharp.
fn get_sprite_sheet(skin_tone: &str) -> (&'static str, &'static str) {
    use files::*;
    match to_code_points(skin_tone).as_str() {
        "1f3fb" => (IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FB_PNG, IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FB_2X_PNG),
        "1f3fc" => (IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FC_PNG, IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FC_2X_PNG),
        "1f3fd" => (IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FD_PNG, IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FD_2X_PNG),
        "1f3fe" => (IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FE_PNG, IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FE_2X_PNG),
        "1f3ff" => (IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FF_PNG, IMAGES_EMOJI_SPRITES_SPRITESHEET_1F3FF_2X_PNG),
        _ => (IMAGES_EMOJI_SPRITES_SPRITESHEET_EMOJI_PNG, IMAGES_EMOJI_SPRITES_SPRITESHEET_EMOJI_2X_PNG),
    }
}

/// The emoji cut out of the big picture. `None`: it is not in there.
pub fn get_sprite_style(emoji: &FlatEmoji, skin_tone: &str) -> Option<Style> {
    let unicode = emoji.unicode.as_ref()?;
    let has_tone = unicode.has_skin_tones && !skin_tone.is_empty();
    let all = unicode_emojis();
    let (index, per_row, count) = if has_tone {
        (unicode.skin_tone_index?, SPRITES_SKIN_TONE_PER_ROW, all.skin_tone_sprite_count())
    } else {
        (unicode.index, SPRITES_BASE_PER_ROW, all.base_sprite_count())
    };
    let (standard, retina) = get_sprite_sheet(if has_tone { skin_tone } else { "" });
    let at = |sprites: usize, sign: f64| rem_from_px(sprites as f64 * sign * EMOJI_SPRITE_SIZE);
    Some(style! {
        "background-image" => format!("image-set(url({standard}) 1x, url({retina}) 2x)"),
        "background-position" => format!("{} {}", at(index % per_row, -1.0), at(index / per_row, -1.0)),
        "background-size" => format!("{} {}", at(per_row, 1.0), at(count.div_ceil(per_row), 1.0)),
    })
}
