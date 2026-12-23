// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/emoji_picker/EmojiPickerSearchBar.tsx

use super::emoji_picker_constants::{get_emoji_picker_cell_id, EMOJI_PICKER_GRID_ID};
use super::skin_tone_selector::SkinToneSelector;
use crate::channel::shared::picker_search_input::PickerSearchInput;
use crate::channel::shared::use_picker_grid_keyboard::{use_picker_grid_keyboard, PickerGridKeyboard};
use base::tr;
use css::EmojiPickerSearchBar as styles;
use state::emoji::emoji_types::FlatEmoji;
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn EmojiPickerSearchBar(
    search_term: Str,
    set_search_term: Callback<Str>,
    hovered_emoji: Option<Rc<FlatEmoji>>,
    input_ref: Ref<Option<HtmlElement>>,
    keyboard: PickerGridKeyboard,
) -> Node {
    let (row, column) = keyboard.selected;
    let handle_key_down = use_picker_grid_keyboard(keyboard);
    let placeholder = match hovered_emoji {
        Some(emoji) => emoji.all_names_string().into(),
        None => tr!("Find the emoji of your dreams"),
    };
    let active_descendant = (row >= 0 && column >= 0).then(|| get_emoji_picker_cell_id(row, column));
    jsx! {
        <div className={styles::container} data-flx="channel.emoji-picker.emoji-picker-search-bar.container">
            <PickerSearchInput value={search_term} onChange={set_search_term} placeholder={placeholder} inputRef={input_ref}
                onKeyDown={handle_key_down} controlsId={Str::from(EMOJI_PICKER_GRID_ID)} activeDescendantId={active_descendant} />
            <SkinToneSelector />
        </div>
    }
}
