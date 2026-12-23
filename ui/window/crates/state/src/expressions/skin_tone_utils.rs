// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/SkinToneUtils.ts

use crate::emoji::emoji_types::FlatEmoji;
use crate::expressions::emoji_utils::get_emoji_url;
use base::unicode_emojis::{unicode_emojis, UnicodeEmoji};
use base::Str;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct EmojiDisplayData {
    pub surrogates: &'static str,
    pub url: Option<Str>,
}

fn get_skin_toned_emoji(emoji: &FlatEmoji, skin_tone: &str) -> Option<&'static Rc<UnicodeEmoji>> {
    if !emoji.has_skin_tones() || skin_tone.is_empty() || emoji.unique_name.is_empty() {
        return None;
    }
    unicode_emojis().find_with_skin_tone(&emoji.unique_name, skin_tone)
}

pub fn get_emoji_display_data(emoji: &FlatEmoji) -> EmojiDisplayData {
    get_emoji_display_data_with_skin_tone(emoji, &crate::emoji().skin_tone())
}

pub fn get_emoji_display_data_with_skin_tone(emoji: &FlatEmoji, skin_tone: &str) -> EmojiDisplayData {
    let toned = get_skin_toned_emoji(emoji, skin_tone).map(|toned| toned.surrogates);
    EmojiDisplayData {
        surrogates: toned.or(emoji.surrogates()).unwrap_or_default(),
        url: toned.and_then(get_emoji_url).or_else(|| emoji.url()),
    }
}

pub fn get_skin_toned_surrogate(emoji: &FlatEmoji) -> &'static str {
    let toned = get_skin_toned_emoji(emoji, &crate::emoji().skin_tone()).map(|toned| toned.surrogates);
    toned.or(emoji.surrogates()).unwrap_or_default()
}
