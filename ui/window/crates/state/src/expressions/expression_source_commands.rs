// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/commands/ExpressionSourceCommands.ts

use crate::app::endpoints;
use crate::expressions::expression_metadata_commands::ExpressionKind;
use base::constants::api_error_codes::api_error_codes;
use base::{Id, Str};
use host::http::{self, Error};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ExpressionSourceGuild {
    pub id: Id,
    pub name: Str,
    #[serde(default)]
    pub icon: Option<Str>,
    pub features: Vec<Str>,
}

/// `None`: it cannot be shown whose it is.
pub async fn fetch_expression_source(kind: ExpressionKind, id: Id) -> Result<Option<ExpressionSourceGuild>, Error> {
    let path = match kind {
        ExpressionKind::Emoji => endpoints::emoji_source(id),
        ExpressionKind::Sticker => endpoints::sticker_source(id),
    };
    match http::get(path).send().await {
        Ok(guild) => Ok(Some(guild)),
        Err(error) if error.has_code(api_error_codes::UNKNOWN_GUILD) => Ok(None),
        Err(error) => Err(error),
    }
}
