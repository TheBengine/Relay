// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/sticker_picker/StickerPickerInspector.tsx

use css::EmojiPicker as styles;
use shared::use_sticker_animation::use_sticker_animation;
use state::expressions::guild_sticker::GuildSticker;
use state::user::avatar_utils::get_sticker_url;
use std::rc::Rc;
use view::prelude::*;

const INSPECTOR_PREVIEW_SIZE: u32 = 320;

#[component]
pub fn StickerPickerInspector(hovered_sticker: Option<Rc<GuildSticker>>) -> Node {
    let is_animated = hovered_sticker.as_ref().is_some_and(|sticker| sticker.animated);
    let (should_animate, _) = use_sticker_animation(false, None, is_animated);
    let shown = hovered_sticker.map(|sticker| {
        let url = get_sticker_url(sticker.id, should_animate, Some(sticker.animated), Some(INSPECTOR_PREVIEW_SIZE));
        jsx! {
            <>
                <img src={url} alt={sticker.name.clone()} className={styles::inspectorEmoji}
                    data-flx="channel.sticker-picker.sticker-picker-inspector.inspector-emoji" />
                <div className={styles::inspectorTextContainer}
                    data-flx="channel.sticker-picker.sticker-picker-inspector.inspector-text-container">
                    <span className={styles::inspectorText}
                        data-flx="channel.sticker-picker.sticker-picker-inspector.inspector-text">{sticker.name.clone()}</span>
                </div>
            </>
        }
    });
    jsx! {
        <div className={styles::inspector} data-flx="channel.sticker-picker.sticker-picker-inspector.inspector">{shown}</div>
    }
}
