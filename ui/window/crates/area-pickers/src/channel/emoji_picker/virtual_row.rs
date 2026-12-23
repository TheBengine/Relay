// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/VirtualRow.tsx

use super::emoji_picker_constants::{get_emoji_picker_cell_id, EMOJI_GRID_TRACK_WIDTH, EMOJI_ROW_HEIGHT};
use super::emoji_renderer::EmojiRenderer;
use crate::channel::pickers::shared::picker_category_header_row::PickerCategoryHeaderRow;
use crate::channel::pickers::shared::picker_rows::PickerRow;
use crate::channel::pickers::shared::use_virtual_picker_grid::Hovered;
use css::EmojiPicker as styles;
use state::emoji::emoji_types::FlatEmoji;
use state::emoji_picker;
use state::expressions::expression_permission_utils::AvailabilityCheck;
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn VirtualizedRow(
    row: PickerRow<FlatEmoji>,
    handle_hover: Callback<Hovered<FlatEmoji>>,
    handle_select: Callback<(Rc<FlatEmoji>, bool)>,
    skin_tone: Str,
    get_availability: Callback<Rc<FlatEmoji>, AvailabilityCheck>,
    should_animate: bool,
    /// -1 when another row is selected.
    selected_column_in_row: i32,
    emoji_row_index: i32,
    should_scroll_on_selection: bool,
) -> Node {
    let emojis = match row {
        PickerRow::Items { items, .. } => items,
        PickerRow::Header(row) => {
            let category = row.category.clone();
            let is_collapsed = emoji_picker().is_category_collapsed(&row.category);
            let toggle = with!((category) move || emoji_picker().toggle_category(&category));
            let contents = style! { "display" => "contents" };
            return jsx! {
                <div role="row" style={contents.clone()} data-flx="channel.emoji-picker.virtual-row.header-row">
                    <div role="gridcell" style={contents} data-flx="channel.emoji-picker.virtual-row.header-cell">
                        <PickerCategoryHeaderRow row={row} isCollapsed={is_collapsed} onToggle={toggle} />
                    </div>
                </div>
            };
        }
    };
    let cells = emojis.iter().zip(0..).map(|(emoji, column)| {
        let is_selected = column == selected_column_in_row;
        let key = emoji.id.map_or_else(|| emoji.unique_name.clone(), |id| id.to_string().into());
        let hover = with!((handle_hover) move |emoji| handle_hover.call((emoji, Some((emoji_row_index, column)))));
        jsx! {
            <EmojiRenderer key={key} emoji={emoji.clone()} id={get_emoji_picker_cell_id(emoji_row_index, column)}
                handleHover={hover} handleSelect={handle_select.clone()} skinTone={skin_tone.clone()}
                getAvailability={get_availability.clone()} shouldAnimate={should_animate} isHighlighted={is_selected}
                shouldScrollIntoView={is_selected && should_scroll_on_selection}
                data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.emoji-renderer" />
        }
    });
    let columns = format!("repeat(auto-fill, {})", rem_from_px(EMOJI_GRID_TRACK_WIDTH));
    jsx! {
        <div role="row" style={style! { "height" => rem_from_px(EMOJI_ROW_HEIGHT), "position" => "relative" }}
            data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.div--2">
            <div className={cx![styles::emojiGrid, styles::emojiGridFixedTrack]} style={style! { "grid-template-columns" => columns }}
                data-flx="channel.emoji-picker.virtual-row.virtual-row-renderer.emoji-grid">
                {cells.collect::<Vec<_>>()}
            </div>
        </div>
    }
}
