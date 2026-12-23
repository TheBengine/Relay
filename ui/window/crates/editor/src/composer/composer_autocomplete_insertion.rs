// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerAutocompleteInsertion.ts

use super::autocomplete_trigger_policy::TriggerType;
use super::slash_command_utils::AutocompleteTrigger;
use crate::core::wide::Wide;

pub fn get_composer_autocomplete_replacement_start(text_up_to_cursor: &Wide, trigger: &AutocompleteTrigger) -> i32 {
    let group_length = |at: usize| trigger.groups.get(at).map_or(0, Wide::len);
    let start = match trigger.trigger_type {
        TriggerType::CommandArgMention => text_up_to_cursor.len() - group_length(3) - 1,
        TriggerType::CommandArg => text_up_to_cursor.len() - group_length(3),
        TriggerType::EmojiReaction => {
            let trimmed = trigger.groups.first().map_or(0, |whole| whole.trim_start().len());
            trigger.index + group_length(0) - trimmed
        }
        _ => trigger.index + group_length(1),
    };
    start.max(0)
}
