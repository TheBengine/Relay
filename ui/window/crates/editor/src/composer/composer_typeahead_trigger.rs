// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/composerTypeaheadTrigger.ts

use super::composer_autocomplete_insertion::get_composer_autocomplete_replacement_start;
use super::slash_command_utils::detect_autocomplete_trigger;
use crate::core::wide::Wide;

/// `MenuTextMatch` of @lexical/react.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuTextMatch {
    pub lead_offset: i32,
    pub matching_string: Wide,
    pub replaceable_string: Wide,
}

pub fn build_composer_menu_match(full_text: &Wide, anchor_text: &Wide) -> Option<MenuTextMatch> {
    let trigger = detect_autocomplete_trigger(full_text)?;
    let match_start = get_composer_autocomplete_replacement_start(full_text, &trigger);
    let token_length = full_text.len() - match_start;
    Some(MenuTextMatch {
        lead_offset: (anchor_text.len() - token_length).max(0),
        matching_string: trigger.matched_text,
        replaceable_string: full_text.tail(match_start),
    })
}
