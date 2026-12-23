// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ReactionShorthandUtils.ts

use crate::core::wide::{is_space, Wide};

const SKIN_TONE: &str = "::skin-tone-";
const COLON: u16 = b':' as u16;

/// `/^\s*\+:([^\s:]+(?:::skin-tone-[1-5])?):\s*$/u`
pub fn is_reaction_shorthand_text(text: &Wide) -> bool {
    let text = text.trim();
    if !text.starts_with("+:") {
        return false;
    }
    let name = text.tail(2);
    let length = name.units().iter().take_while(|unit| **unit != COLON && !is_space(**unit)).count() as i32;
    let mut rest = name.tail(length);
    if rest.starts_with(SKIN_TONE) {
        rest = rest.tail(SKIN_TONE.len() as i32);
        if !rest.at(0).is_some_and(|tone| (0x31..=0x35).contains(&tone)) {
            return false;
        }
        rest = rest.tail(1);
    }
    length > 0 && rest == ":"
}

/// `/^\s*\+$/` before the caret and nothing behind it.
pub fn is_reaction_shorthand_prefix(text_before: &Wide, text_after: &Wide) -> bool {
    text_before.trim_start() == "+" && text_after.trim().is_empty()
}
