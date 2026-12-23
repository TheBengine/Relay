// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/MemesPicker.tsx

use super::memes_picker_view::MemesPickerView;
use crate::channel::pickers::shared::gif_video_pool::GifVideoPoolProvider;
use view::prelude::*;

#[component]
pub fn MemesPicker(on_close: Option<Callback>) -> Node {
    jsx! { <GifVideoPoolProvider><MemesPickerView onClose={on_close} /></GifVideoPoolProvider> }
}
