// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/sticker_picker/StickerPickerSearchBar.tsx

use crate::channel::shared::picker_search_input::PickerSearchInput;
use crate::channel::shared::use_picker_grid_keyboard::{use_picker_grid_keyboard, PickerGridKeyboard};
use base::tr;
use state::expressions::guild_sticker::GuildSticker;
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn StickerPickerSearchBar(
    search_term: Str,
    set_search_term: Callback<Str>,
    hovered_sticker: Option<Rc<GuildSticker>>,
    input_ref: Ref<Option<HtmlElement>>,
    keyboard: PickerGridKeyboard,
) -> Node {
    let handle_key_down = use_picker_grid_keyboard(keyboard);
    let placeholder = hovered_sticker.map_or_else(|| tr!("Find the perfect sticker"), |sticker| sticker.name.clone());
    jsx! {
        <PickerSearchInput value={search_term} onChange={set_search_term} placeholder={placeholder} inputRef={input_ref}
            onKeyDown={handle_key_down} />
    }
}
