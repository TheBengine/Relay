// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/Emoji.ts

#[derive(Default)]
pub struct EmojiStore {}

rx::store!(pub fn emoji() -> EmojiStore = EmojiStore::default(););
