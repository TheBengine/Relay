// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserNoteCommands.ts

use crate::app::endpoints;
use base::Id;
use host::http::{self, Error};
use host::log::Logger;
use serde_json::json;

const LOGGER: Logger = Logger::new("Notes");

pub async fn update(user_id: Id, note: Option<&str>) -> Result<(), Error> {
    let result = http::put(endpoints::user_note(user_id)).json(&json!({ "note": note })).done().await;
    match &result {
        Ok(()) => {
            let change = if note.is_some_and(|note| !note.is_empty()) { "new value" } else { "null" };
            LOGGER.debug(format!("Updated note for user {user_id} to {change}"));
        }
        Err(error) => LOGGER.error(format!("Failed to update note for user {user_id}: {error}")),
    }
    result
}
