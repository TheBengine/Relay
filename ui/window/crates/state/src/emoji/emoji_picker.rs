// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/EmojiPicker.ts

#[derive(Default)]
pub struct EmojiPickerStore {}

rx::store!(pub fn emoji_picker() -> EmojiPickerStore = EmojiPickerStore::default(););
