// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/GuildStickerCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use crate::expressions::guild_emoji_commands::sanitize_expression_name;
use base::wire::Sticker;
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Serialize;
use serde_json::json;

static LOGGER: Logger = Logger::new("Stickers");

#[derive(Clone, Debug, Default, Serialize)]
pub struct StickerCreateRequest {
    pub name: Str,
    pub description: Str,
    pub tags: Vec<Str>,
    /// `data:` with the picture in it.
    pub image: Str,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct StickerUpdateRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Str>>,
}

pub fn sanitize_sticker_name(file_name: &str) -> Str {
    sanitize_expression_name(file_name, 30)
}

pub async fn list(guild_id: Id) -> Result<Vec<Sticker>, Error> {
    let request = http::get(endpoints::guild_stickers(guild_id));
    request.send().await.or_log(LOGGER, format!("Failed to list stickers for guild {guild_id}"))
}

pub async fn create(guild_id: Id, sticker: &StickerCreateRequest) -> Result<(), Error> {
    let request = http::post(endpoints::guild_stickers(guild_id)).json(sticker);
    request.done().await.or_log(LOGGER, format!("Failed to create sticker {} in guild {guild_id}", sticker.name))
}

pub async fn clone(guild_id: Id, source_sticker_id: Id) -> Result<(), Error> {
    let request =
        http::post(endpoints::guild_stickers_clone(guild_id)).json(&json!({ "source_sticker_id": source_sticker_id }));
    request.done().await.or_log(LOGGER, format!("Failed to clone sticker {source_sticker_id} into guild {guild_id}"))
}

pub async fn update(guild_id: Id, sticker_id: Id, data: &StickerUpdateRequest) -> Result<(), Error> {
    let request = http::patch(endpoints::guild_sticker(guild_id, sticker_id)).json(data);
    request.done().await.or_log(LOGGER, format!("Failed to update sticker {sticker_id} in guild {guild_id}"))
}

pub async fn remove(guild_id: Id, sticker_id: Id, purge: bool) -> Result<(), Error> {
    let request = http::delete(endpoints::guild_sticker(guild_id, sticker_id)).query_if("purge", purge.then_some(true));
    request.done().await.or_log(LOGGER, format!("Failed to remove sticker {sticker_id} from guild {guild_id}"))
}
