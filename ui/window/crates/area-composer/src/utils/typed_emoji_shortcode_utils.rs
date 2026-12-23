// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/TypedEmojiShortcodeUtils.ts and
// createComposerEmojiPayload in lexical/composer/ComposerInsertion.ts

use base::unicode_emojis::unicode_emojis;
use base::Id;
use editor::composer::composer_insert_payload::ComposerInsertPayload;
use editor::composer::markdown_spans::DEFAULT_COMPOSER_MARKDOWN_FLAGS;
use editor::composer::typed_emoji_match::{find_typed_emoji_shortcodes, read_typed_emoji_source};
use editor::core::wide::Wide;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::emoji_utils::get_emoji_url;
use state::expressions::expression_permission_utils::check_emoji_availability_with_guild_fallback;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::{emoji, Channel};
use std::rc::Rc;

/// `/^[a-zA-Z0-9_+~-]{2,}$/`
fn may_be_custom_emoji(name: &str) -> bool {
    name.len() >= 2 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+~-".contains(&b))
}

/// An emoji of a community that may be used here.
pub fn find_usable_custom_emoji(name: &str, channel: Option<&Channel>, guild_id_fallback: Option<Id>) -> Option<Rc<FlatEmoji>> {
    if !may_be_custom_emoji(name) {
        return None;
    }
    let found = emoji().find_custom_emoji_for_shortcode(channel, name, guild_id_fallback)?;
    let is_usable = found.id.is_some()
        && found.guild_id.is_some()
        && check_emoji_availability_with_guild_fallback(&found, channel, guild_id_fallback).can_use;
    is_usable.then_some(found)
}

/// Writes `<:name:id>` for each `:name:` of a community that is still only text.
pub fn resolve_typed_emoji_shortcodes(content: &Wide, channel: Option<&Channel>, guild_id_fallback: Option<Id>) -> Wide {
    if !content.has(":") {
        return content.clone();
    }
    let matches = find_typed_emoji_shortcodes(&read_typed_emoji_source(content, DEFAULT_COMPOSER_MARKDOWN_FLAGS));
    matches.iter().rev().fold(content.clone(), |content, found| {
        let name = found.name.text();
        if unicode_emojis().find_by_shortcode_name(&name).is_some() {
            return content;
        }
        match find_usable_custom_emoji(&name, channel, guild_id_fallback) {
            Some(custom) => content.splice(found.start, found.end - found.start, &emoji().get_emoji_markdown(&custom).into()),
            None => content,
        }
    })
}

/// What stands in the field for a finished `:name:`.
pub fn resolve_typed_emoji_token(name: &str, channel: Option<&Channel>, guild_id_fallback: Option<Id>) -> Option<ComposerInsertPayload> {
    if let Some(found) = unicode_emojis().find_by_shortcode_name(name) {
        return Some(ComposerInsertPayload::StandardEmoji {
            name: found.name.clone(),
            surrogate: found.surrogates.into(),
            url: get_emoji_url(found.surrogates).map(|url| Rc::from(&*url)),
            display: format!(":{}:", found.name).into(),
        });
    }
    let found = find_usable_custom_emoji(name, channel, guild_id_fallback)?;
    Some(ComposerInsertPayload::CustomEmoji {
        emoji_id: found.id?.to_string().into(),
        animated: found.animated,
        display: format!(":{name}:").into(),
        wire: emoji().get_emoji_markdown(&found).into(),
    })
}

/// `createComposerEmojiPayload`
pub fn create_composer_emoji_payload(picked: &FlatEmoji) -> ComposerInsertPayload {
    let wire: Wide = emoji().get_emoji_markdown(picked).into();
    if let Some(id) = picked.id {
        return ComposerInsertPayload::CustomEmoji {
            emoji_id: id.to_string().into(),
            animated: picked.animated,
            display: format!(":{}:", picked.name).into(),
            wire,
        };
    }
    let surrogate = get_skin_toned_surrogate(picked);
    if surrogate.is_empty() {
        return ComposerInsertPayload::Text { text: wire };
    }
    ComposerInsertPayload::StandardEmoji {
        name: Rc::from(&*picked.name),
        surrogate: surrogate.into(),
        url: get_emoji_url(surrogate).map(|url| Rc::from(&*url)),
        display: wire,
    }
}
