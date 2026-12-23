// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/commands/AuthSessionCommands.ts

use super::auth_session::{auth_sessions, AuthSession};
use crate::app::endpoints;
use base::Str;
use host::http::{self, Error};
use host::log::Logger;
use serde_json::json;

const LOGGER: Logger = Logger::new("AuthSessionsService");

pub async fn fetch() -> Result<(), Error> {
    auth_sessions().fetch_pending();
    match http::get(endpoints::AUTH_SESSIONS).retries(2).send::<Option<Vec<AuthSession>>>().await {
        Ok(sessions) => {
            auth_sessions().fetch_success(sessions.unwrap_or_default());
            Ok(())
        }
        Err(error) => {
            LOGGER.error(format!("Failed to fetch authentication sessions: {error}"));
            auth_sessions().fetch_error();
            Err(error)
        }
    }
}

pub async fn logout(session_id_hashes: &[Str]) -> Result<(), Error> {
    if session_id_hashes.is_empty() {
        LOGGER.warn("Attempted to logout with empty session list");
        return Ok(());
    }
    let body = json!({ "session_id_hashes": session_id_hashes });
    let answer = http::post(endpoints::AUTH_SESSIONS_LOGOUT).json(&body).timeout(10_000).retries(0).send::<()>().await;
    match &answer {
        Ok(()) => auth_sessions().logout_success(session_id_hashes),
        Err(error) => LOGGER.error(format!("Failed to log out sessions: {error}")),
    }
    answer
}
