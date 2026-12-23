// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/GuildEmojiCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use base::wire::Emoji;
use base::{Id, Str};
use host::http::{self, Abort, Error};
use host::log::Logger;
use serde::{Deserialize, Serialize};
use serde_json::json;

static LOGGER: Logger = Logger::new("Emojis");

#[derive(Clone, Debug, Default, Serialize)]
pub struct EmojiUploadRequest {
    pub name: Str,
    /// `data:` with the picture in it.
    pub image: Str,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct EmojiUploadFailure {
    pub name: Str,
    pub error: Str,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct EmojiUploadResult {
    pub success: Vec<Emoji>,
    pub failed: Vec<EmojiUploadFailure>,
}

/// What may stand in a name of what is before the first dot, filled up to 2 and cut at `most`.
pub(super) fn sanitize_expression_name(file_name: &str, most: usize) -> Str {
    let first = file_name.split('.').next().unwrap_or_default();
    let name: String =
        first.chars().filter(|letter| letter.is_ascii_alphanumeric() || *letter == '_').take(most).collect();
    format!("{name:_<2}").into()
}

pub fn sanitize_emoji_name(file_name: &str) -> Str {
    sanitize_expression_name(file_name, 32)
}

pub async fn list(guild_id: Id) -> Result<Vec<Emoji>, Error> {
    let request = http::get(endpoints::guild_emojis(guild_id));
    request.send().await.or_log(LOGGER, format!("Failed to list emojis for guild {guild_id}"))
}

pub async fn bulk_upload(
    guild_id: Id,
    emojis: &[EmojiUploadRequest],
    abort: Option<&Abort>,
) -> Result<EmojiUploadResult, Error> {
    let mut request =
        http::post(format!("{}/bulk", endpoints::guild_emojis(guild_id))).json(&json!({ "emojis": emojis }));
    if let Some(abort) = abort {
        request = request.abort(abort);
    }
    request.send().await.or_log(LOGGER, format!("Failed to bulk upload emojis to guild {guild_id}"))
}

pub async fn clone(guild_id: Id, source_emoji_id: Id) -> Result<(), Error> {
    let request =
        http::post(endpoints::guild_emojis_clone(guild_id)).json(&json!({ "source_emoji_id": source_emoji_id }));
    request.done().await.or_log(LOGGER, format!("Failed to clone emoji {source_emoji_id} into guild {guild_id}"))
}

pub async fn update(guild_id: Id, emoji_id: Id, name: &str) -> Result<(), Error> {
    let request = http::patch(endpoints::guild_emoji(guild_id, emoji_id)).json(&json!({ "name": name }));
    request.done().await.or_log(LOGGER, format!("Failed to update emoji {emoji_id} in guild {guild_id}"))
}

pub async fn remove(guild_id: Id, emoji_id: Id, purge: bool) -> Result<(), Error> {
    let request = http::delete(endpoints::guild_emoji(guild_id, emoji_id)).query_if("purge", purge.then_some(true));
    request.done().await.or_log(LOGGER, format!("Failed to remove emoji {emoji_id} from guild {guild_id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(sanitize_emoji_name("my cat-1.png.gif"), "mycat1");
        assert_eq!(sanitize_emoji_name("é.png"), "__");
        assert_eq!(sanitize_emoji_name("a"), "a_");
        assert_eq!(sanitize_emoji_name(&"x".repeat(40)).len(), 32);
    }
}
