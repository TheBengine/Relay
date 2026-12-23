// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ReactionShorthandUtils.ts; whether a text is one is in `editor`

use super::typed_emoji_shortcode_utils::find_usable_custom_emoji;
use base::unicode_emojis::unicode_emojis;
use base::wire::{Field, ReactionEmoji};
use base::{Id, Str};
use editor::composer::reaction_shorthand_utils::is_reaction_shorthand_text;
use editor::core::wide::Wide;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::{message_reply, messaging_messages, Channel};

pub fn get_reaction_shortcode_name(emoji: &FlatEmoji) -> Str {
    if emoji.id.is_some() {
        return emoji.name.clone();
    }
    unicode_emojis().surrogate_name(get_skin_toned_surrogate(emoji)).map_or_else(|| emoji.name.clone(), Str::Static)
}

/// `blob~1` is the second `blob`: the number goes.
fn without_number(name: &str) -> &str {
    match name.rsplit_once('~') {
        Some((name, number)) if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => name,
    }
}

/// `+:name:` alone in a message is a reaction to the one before.
pub fn parse_reaction_shorthand(content: &Wide, channel: Option<&Channel>, guild_id: Option<Id>) -> Option<ReactionEmoji> {
    if !is_reaction_shorthand_text(content) {
        return None;
    }
    let text = content.trim().text();
    let name = text.strip_prefix("+:")?.strip_suffix(':')?;
    if let Some(found) = unicode_emojis().find_by_shortcode_name(name) {
        return Some(ReactionEmoji { name: Str::Static(found.surrogates), ..Default::default() });
    }
    let found = find_usable_custom_emoji(name, channel, guild_id)?;
    Some(ReactionEmoji {
        id: Field::Is(found.id?),
        name: without_number(name).to_string().into(),
        animated: Field::Is(found.animated),
        ..Default::default()
    })
}

pub fn get_reaction_shorthand_target_id(channel_id: Id) -> Option<Id> {
    match message_reply().get_replying_message(channel_id) {
        Some(reply) => Some(reply.message_id),
        None => messaging_messages().get_messages(channel_id).messages().last().map(|message| message.id),
    }
}

#[cfg(test)]
mod tests {
    use super::without_number;

    #[test]
    fn numbers_go() {
        assert_eq!(["blob~1", "blob~12", "blob", "a~b", "a~"].map(without_number), ["blob", "blob", "blob", "a~b", "a~"]);
    }
}
