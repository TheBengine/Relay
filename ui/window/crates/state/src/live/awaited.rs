// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stand-ins for the stores of emojis, stickers and saved GIFs, which do not have these methods yet. A method of the
//! store itself with the same name goes before one of these by itself; then its lines here can go.

use crate::emoji::emoji::EmojiStore;
use crate::emoji::emoji_sticker::EmojiStickerStore;
use crate::expressions::favorite_memes::FavoriteMemesStore;
use base::wire::{self, FavoriteMeme, GuildReady};
use base::Id;

pub trait AwaitedEmoji {
    /// The picker shows what is used most first.
    fn record_reaction_emoji_use(&self, _emoji: &wire::ReactionEmoji) {}
    fn handle_gateway_ready(&self, _guilds: &[GuildReady]) {}
    fn handle_guild_update(&self, _guild_id: Id, _emojis: Option<&[wire::Emoji]>) {}
    fn handle_guild_emoji_updated(&self, _guild_id: Id, _emojis: &[wire::Emoji]) {}
    fn handle_guild_delete(&self, _guild_id: Id) {}
}
impl AwaitedEmoji for EmojiStore {}

pub trait AwaitedStickers {
    fn handle_gateway_ready(&self, _guilds: &[GuildReady]) {}
    fn handle_guild_update(&self, _guild_id: Id, _stickers: Option<&[wire::Sticker]>) {}
    fn handle_guild_stickers_update(&self, _guild_id: Id, _stickers: &[wire::Sticker]) {}
    fn handle_guild_delete(&self, _guild_id: Id) {}
}
impl AwaitedStickers for EmojiStickerStore {}

pub trait AwaitedFavoriteMemes {
    fn load_favorite_memes(&self, _memes: &[FavoriteMeme]) {}
    fn create_meme(&self, _meme: &FavoriteMeme) {}
    fn update_meme(&self, _meme: &FavoriteMeme) {}
    fn delete_meme(&self, _meme_id: Id) {}
}
impl AwaitedFavoriteMemes for FavoriteMemesStore {}
