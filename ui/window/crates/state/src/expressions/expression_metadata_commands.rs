// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/ExpressionMetadataCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Deserialize;

static LOGGER: Logger = Logger::new("ExpressionMetadataCommands");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpressionKind {
    Emoji,
    Sticker,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ExpressionMetadata {
    pub id: Id,
    pub guild_id: Id,
    pub name: Str,
    pub animated: bool,
    pub allow_cloning: bool,
}

pub async fn fetch_metadata(kind: ExpressionKind, id: Id) -> Result<ExpressionMetadata, Error> {
    let (path, name) = match kind {
        ExpressionKind::Emoji => (endpoints::emoji_metadata(id), "emoji"),
        ExpressionKind::Sticker => (endpoints::sticker_metadata(id), "sticker"),
    };
    http::get(path).send().await.or_log(LOGGER, format!("Failed to fetch {name} metadata for {id}"))
}
