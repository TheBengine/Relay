// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ReactionUtils.ts

use crate::emoji::emoji_types::FlatEmoji;
use crate::expressions::skin_tone_utils::get_skin_toned_surrogate;
use base::unicode_emojis::unicode_emojis;
use base::wire::{Field, ReactionEmoji};
use base::Str;

/// The same emoji: by id for a community's own, by character for the others.
pub fn emoji_equals(a: &ReactionEmoji, b: &ReactionEmoji) -> bool {
    match (a.id.value(), b.id.value()) {
        (None, None) => a.name == b.name,
        (a, b) => a == b,
    }
}

/// `toReactionEmoji`: under its own name, with the skin tone that is chosen.
pub fn to_reaction_emoji(emoji: &FlatEmoji) -> ReactionEmoji {
    match emoji.id {
        Some(id) => ReactionEmoji {
            id: Field::Is(id),
            name: emoji.unique_name.clone(),
            animated: Field::Is(emoji.animated),
            ..Default::default()
        },
        None => ReactionEmoji { name: get_skin_toned_surrogate(emoji).into(), ..Default::default() },
    }
}

/// `:tada:`, or the character when it has no name.
pub fn get_emoji_name_with_colons(emoji: &ReactionEmoji) -> Str {
    if emoji.id.value().is_some() {
        return format!(":{}:", emoji.name).into();
    }
    let surrogate = unicode_emojis().normalize_name_to_surrogate(&emoji.name);
    match unicode_emojis().surrogate_name(&surrogate) {
        Some(name) => format!(":{name}:").into(),
        None => surrogate.into(),
    }
}
