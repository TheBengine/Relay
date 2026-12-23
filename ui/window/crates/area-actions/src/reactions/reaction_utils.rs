// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ReactionUtils.ts

use base::unicode_emojis::unicode_emojis;
use base::wire::{Field, ReactionEmoji};
use base::{time, tr, Id, Str};
use shared::use_should_animate::{use_should_animate, ShouldAnimateKind};
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::custom_emoji_image_url::build_custom_emoji_url;
use state::expressions::emoji_utils::get_emoji_url;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::messaging::reaction_utils::emoji_equals;
use state::user::locale_utils::get_current_locale;
use state::user::nickname_utils::get_nickname;
use state::{channels, message_reactions, Message};

pub fn get_reaction_tooltip(message: &Message, emoji: &ReactionEmoji) -> Str {
    let guild_id = channels().get_channel(message.channel_id).and_then(|channel| channel.guild_id).or(message.guild_id);
    let known = message_reactions().get_reactions(message.id, emoji);
    let mut parts: Vec<String> = known.iter().take(3).map(|user| get_nickname(user, guild_id, None).to_string()).collect();
    if parts.is_empty() {
        return Str::EMPTY;
    }
    let reactions = message_reactions().get_message_reactions(message.id);
    let count = reactions.iter().find(|reaction| emoji_equals(&reaction.emoji, emoji)).map_or(0, |reaction| reaction.count as usize);
    let reactor_count = count.max(parts.len());
    let others = reactor_count - parts.len();
    if others > 0 {
        parts.push(tr!("{count, plural, one {# other} other {# others}}", count = others).to_string());
    }
    tr!(
        "{reactorCount, plural, one {{emojiName} reacted by {reactors}} other {{emojiName} reacted by {reactors}}}",
        emojiName = get_emoji_name_with_colons(emoji),
        reactors = time::list(parts, &get_current_locale(), r#"{"type":"conjunction","style":"long"}"#),
        reactorCount = reactor_count
    )
}

/// What is sent for an emoji of the picker.
pub fn to_reaction_emoji(emoji: &FlatEmoji) -> ReactionEmoji {
    match emoji.id {
        Some(id) => ReactionEmoji { id: Field::Is(id), name: emoji.unique_name.clone(), animated: Field::Is(emoji.animated), ..Default::default() },
        None => ReactionEmoji { name: get_skin_toned_surrogate(emoji).into(), ..Default::default() },
    }
}

pub fn get_reaction_key(message_id: Id, emoji: &ReactionEmoji) -> Str {
    format!("{message_id}:{}:{}", emoji.name, emoji.id.value().map(Id::to_string).unwrap_or_default()).into()
}

pub fn get_emoji_name(emoji: &ReactionEmoji) -> Str {
    if emoji.id.value().is_some() {
        return format!(":{}:", emoji.name).into();
    }
    let surrogate = unicode_emojis().normalize_name_to_surrogate(&emoji.name);
    unicode_emojis().surrogate_name(&surrogate).map_or_else(|| surrogate.clone().into(), Str::from)
}

pub fn get_emoji_name_with_colons(emoji: &ReactionEmoji) -> Str {
    if emoji.id.value().is_some() {
        return format!(":{}:", emoji.name).into();
    }
    let surrogate = unicode_emojis().normalize_name_to_surrogate(&emoji.name);
    unicode_emojis().surrogate_name(&surrogate).map_or_else(|| surrogate.clone(), |name| format!(":{name}:")).into()
}

pub fn use_emoji_url(emoji: &ReactionEmoji, is_hovering: bool) -> Option<Str> {
    let is_animated = emoji.animated.value() == Some(&true);
    let should_animate = use_should_animate(ShouldAnimateKind::Emoji, is_animated, is_hovering, false);
    match emoji.id.value() {
        None => get_emoji_url(&unicode_emojis().normalize_name_to_surrogate(&emoji.name)),
        Some(id) => Some(build_custom_emoji_url(*id, is_animated && should_animate, None)),
    }
    .filter(|url| !url.is_empty())
}
