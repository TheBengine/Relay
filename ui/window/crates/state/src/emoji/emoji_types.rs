// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/types/EmojiTypes.ts

use crate::expressions::custom_emoji_image_url::build_custom_emoji_url;
use crate::expressions::emoji_utils::get_emoji_url;
use base::unicode_emojis::UnicodeEmoji;
use base::{wire, Id, Str};
use std::rc::Rc;

/// An emoji of a community (`id` is there), or one that everybody has (`unicode` is there).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlatEmoji {
    pub id: Option<Id>,
    pub guild_id: Option<Id>,
    /// What people type; `blob~1` for the second emoji with the name `blob`.
    pub name: Str,
    /// What it is called where it is from.
    pub unique_name: Str,
    pub animated: bool,
    pub user: Option<wire::User>,
    pub unicode: Option<Rc<UnicodeEmoji>>,
}

impl FlatEmoji {
    pub fn from_unicode(emoji: Rc<UnicodeEmoji>) -> Self {
        let name = Str::Static(emoji.unique_name);
        Self { name: name.clone(), unique_name: name, unicode: Some(emoji), ..Self::default() }
    }

    /// `new GuildEmoji(guildId, data)`
    pub fn from_guild(guild_id: Id, data: &wire::Emoji) -> Self {
        Self {
            id: Some(data.id),
            guild_id: Some(guild_id),
            name: data.name.clone(),
            unique_name: data.name.clone(),
            animated: data.animated,
            user: data.user.cloned(),
            unicode: None,
        }
    }

    pub fn url(&self) -> Option<Str> {
        match self.id {
            Some(id) => Some(build_custom_emoji_url(id, self.animated, None)),
            None => get_emoji_url(self.surrogates()?),
        }
    }

    pub fn surrogates(&self) -> Option<&'static str> {
        self.unicode.as_ref().map(|emoji| emoji.surrogates)
    }

    pub fn has_skin_tones(&self) -> bool {
        self.unicode.as_ref().is_some_and(|emoji| emoji.has_skin_tones)
    }

    /// Drawn from the big picture that holds them all.
    pub fn use_sprite_sheet(&self) -> bool {
        self.unicode.is_some()
    }

    /// `:smile: :smiling_face:`
    pub fn all_names_string(&self) -> String {
        self.unicode.as_ref().map_or_else(|| format!(":{}:", self.name), |emoji| emoji.all_names())
    }
}
