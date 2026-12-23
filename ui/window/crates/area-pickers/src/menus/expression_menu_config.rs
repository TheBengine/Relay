// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/ExpressionMenuConfig.ts

use base::{tr, Id, Str};
use host::http::Error;
use state::emoji::emoji_picker::get_emoji_usage_key;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::expression_metadata::ExpressionMetadataRequestState;
use state::expressions::guild_sticker::GuildSticker;
use state::expressions::{guild_emoji_commands, guild_sticker_commands};
use state::user::avatar_utils::{get_emoji_url, get_sticker_url};
use state::{emoji, emoji_picker, emoji_sticker, expression_metadata, guilds, sticker_picker, Guild};
use std::rc::Rc;
use ui::dialogs::alerts::ExpressionKind;

/// An emoji or a sticker, and everything its menu can do with it.
#[derive(Clone, PartialEq)]
pub enum ExpressionItem {
    Emoji(Rc<FlatEmoji>),
    Sticker(Rc<GuildSticker>),
}

fn is_known(guild_id: Option<Id>) -> bool {
    guild_id.is_some_and(|id| guilds().get_guild(id).is_some())
}

impl ExpressionItem {
    pub fn kind(&self) -> ExpressionKind {
        match self {
            Self::Emoji(_) => ExpressionKind::Emoji,
            Self::Sticker(_) => ExpressionKind::Sticker,
        }
    }
    pub fn id(&self) -> Option<Id> {
        match self {
            Self::Emoji(emoji) => emoji.id,
            Self::Sticker(sticker) => Some(sticker.id),
        }
    }
    /// `None` also for a sticker of a message whose community is not known.
    pub fn guild_id(&self) -> Option<Id> {
        match self {
            Self::Emoji(emoji) => emoji.guild_id,
            Self::Sticker(sticker) => Some(sticker.guild_id),
        }
    }
    pub fn can_favorite(&self) -> bool {
        match self {
            Self::Emoji(emoji) => emoji.id.is_none() || is_known(emoji.guild_id),
            Self::Sticker(sticker) => is_known(Some(sticker.guild_id)),
        }
    }
    pub fn is_favorite(&self) -> bool {
        match self {
            Self::Emoji(emoji) => emoji_picker().is_favorite(emoji),
            Self::Sticker(sticker) => sticker_picker().is_favorite(sticker),
        }
    }
    pub fn toggle_favorite(&self) {
        match self {
            Self::Emoji(emoji) => emoji_picker().toggle_favorite(&get_emoji_usage_key(emoji)),
            Self::Sticker(sticker) => sticker_picker().toggle_favorite(sticker),
        }
    }
    pub fn url(&self) -> Option<Str> {
        let url = match self {
            Self::Emoji(emoji) => match emoji.id {
                Some(id) => get_emoji_url(id, emoji.animated, None),
                None => emoji.url()?,
            },
            Self::Sticker(sticker) => get_sticker_url(sticker.id, sticker.animated, None, Some(320)),
        };
        Some(url).filter(|url| !url.is_empty())
    }
    fn of(&self, emoji: &'static str, sticker: &'static str) -> Str {
        Str::from(if self.kind() == ExpressionKind::Emoji { emoji } else { sticker })
    }
    pub fn favorite_label(&self) -> Str {
        self.of("Favourite emoji", "Favourite sticker")
    }
    pub fn unfavorite_label(&self) -> Str {
        self.of("Unfavourite emoji", "Unfavourite sticker")
    }
    pub fn copy_id_label(&self) -> Str {
        self.of("Copy emoji ID", "Copy sticker ID")
    }
    pub fn copy_url_label(&self) -> Str {
        self.of("Copy emoji URL", "Copy sticker URL")
    }
    pub fn open_label(&self) -> Str {
        self.of("Open emoji in browser", "Open sticker in browser")
    }
    pub fn more_label(&self) -> Str {
        self.of("More emoji actions", "More sticker actions")
    }

    // Cloning
    pub fn clone_label(&self) -> Str {
        self.of("Clone emoji to…", "Clone sticker to…")
    }
    pub fn slots_full_label(&self) -> Str {
        self.of("Emoji slots full", "Sticker slots full")
    }
    pub fn metadata(&self, id: Id) -> ExpressionMetadataRequestState {
        match self {
            Self::Emoji(_) => expression_metadata().get_emoji_metadata(id),
            Self::Sticker(_) => expression_metadata().get_sticker_metadata(id),
        }
    }
    pub async fn fetch_metadata(self, id: Id) {
        match self {
            Self::Emoji(_) => drop(expression_metadata().fetch_emoji_metadata(id).await),
            Self::Sticker(_) => drop(expression_metadata().fetch_sticker_metadata(id).await),
        }
    }
    pub fn cloning_allowed(&self, guild: &Guild) -> bool {
        match self {
            Self::Emoji(_) => guild.clone_emoji_allowed(),
            Self::Sticker(_) => guild.clone_sticker_allowed(),
        }
    }
    pub fn slots_full(&self, guild: &Guild) -> bool {
        match self {
            Self::Emoji(_) => emoji().get_guild_emoji(guild.id).len() as f64 >= guild.max_emojis(),
            Self::Sticker(_) => emoji_sticker().get_guild_stickers(guild.id).len() as f64 >= guild.max_stickers(),
        }
    }
    pub async fn clone_into(&self, guild_id: Id, id: Id) -> Result<(), Error> {
        match self {
            Self::Emoji(_) => guild_emoji_commands::clone(guild_id, id).await,
            Self::Sticker(_) => guild_sticker_commands::clone(guild_id, id).await,
        }
    }
    pub fn cloned_text(&self, target_name: &str) -> Str {
        match self {
            Self::Emoji(emoji) => {
                let source = if emoji.unique_name.is_empty() { &emoji.name } else { &emoji.unique_name };
                tr!("Cloned :{sourceName}: to {targetName}", sourceName = source, targetName = target_name)
            }
            Self::Sticker(sticker) => {
                tr!(
                    "Cloned sticker {stickerName} to {targetName}",
                    stickerName = &sticker.name,
                    targetName = target_name
                )
            }
        }
    }
}
