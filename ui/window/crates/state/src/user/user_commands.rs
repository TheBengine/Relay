// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserCommands.ts

use crate::app::endpoints;
use base::wire::{self, Field, When};
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use host::session::session;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const LOGGER: Logger = Logger::new("User");

/// Which of the own messages to delete, or to pack for a download.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BulkDeleteMyMessagesFilter {
    /// `selected` or `inaccessible_only`.
    pub scope: &'static str,
    pub include_dms: bool,
    pub include_dms_closed: bool,
    pub include_group_dms: bool,
    pub include_guilds: bool,
    /// `exclude` or `include_only`.
    pub guild_filter_mode: &'static str,
    pub excluded_guild_ids: Vec<Id>,
    pub included_guild_ids: Vec<Id>,
    pub start_date: Option<Str>,
    pub end_date: Option<Str>,
}

macro_rules! answers {
    ($($(#[$meta:meta])* $name:ident { $($key:ident: $ty:ty,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, Default, PartialEq, Deserialize)]
        #[serde(default)]
        pub struct $name { $(pub $key: $ty,)* }
    )*};
}
answers! {
    EmailChangeStartResponse {
        ticket: Str,
        require_original: bool,
        original_email: Field<Str>,
        original_proof: Field<Str>,
        original_code_expires_at: Field<When>,
        resend_available_at: Field<When>,
    }
    EmailChangeVerifyOriginalResponse { original_proof: Str, }
    EmailChangeRequestNewResponse { ticket: Str, new_email: Str, new_code_expires_at: Field<When>, resend_available_at: Field<When>, }
    EmailChangeVerifyNewResponse { email_token: Str, }
    PasswordChangeStartResponse { ticket: Str, code_expires_at: Field<When>, resend_available_at: Field<When>, }
    PasswordChangeVerifyResponse { verification_proof: Str, }
    BackupCode { code: Str, consumed: bool, }
    /// `status`: `pending`, `processing`, `completed` or `failed`.
    HarvestStatusResponse {
        harvest_id: Id,
        status: Str,
        created_at: Field<When>,
        started_at: Field<When>,
        completed_at: Field<When>,
        failed_at: Field<When>,
        file_size: Field<Str>,
        progress_percent: f64,
        progress_step: Field<Str>,
        error_message: Field<Str>,
        download_url_expires_at: Field<When>,
        expires_at: Field<When>,
    }
    HarvestDownloadUrlResponse { download_url: Str, expires_at: Field<When>, }
}

/// A new login after a change of the password.
#[derive(Default, Deserialize)]
#[serde(default)]
struct NewToken {
    token: Field<Str>,
    auth_session_id_hash: Field<Str>,
}

impl NewToken {
    fn take(self) {
        if let Some(token) = self.token.cloned().filter(|token| !token.is_empty()) {
            session().set_token(token);
            LOGGER.debug("Authentication token was refreshed");
        }
    }
}

#[derive(Deserialize)]
struct Updated {
    #[serde(flatten)]
    login: NewToken,
    #[serde(flatten)]
    user: wire::User,
}

/// Saves the keys of `user` (`{"bio": "..."}`) and answers the account as it is now. The store hears of it from the server.
pub async fn update(user: &Value) -> Result<wire::User, Error> {
    LOGGER.debug("Updating current user profile");
    let updated: Updated = http::patch(endpoints::USER_ME).json(user).send().await?;
    if let Some(user) = user.as_object() {
        let fields: Vec<&str> = user.keys().map(String::as_str).filter(|key| *key != "new_password").collect();
        LOGGER.debug(format!("Updated fields: {}", fields.join(", ")));
    }
    updated.login.take();
    Ok(updated.user)
}

/// Relay asks for the current password in the same call.
pub async fn update_password_with_sudo(new_password: &str, current_password: &str) -> Result<(), Error> {
    let body = json!({ "new_password": new_password, "current_password": current_password });
    http::post(endpoints::USER_PASSWORD).json(&body).send::<NewToken>().await?.take();
    LOGGER.debug("Password changed successfully");
    Ok(())
}

pub async fn bulk_delete_my_messages(filter: &BulkDeleteMyMessagesFilter) -> Result<(), Error> {
    http::post(endpoints::USER_BULK_DELETE_MY_MESSAGES).json(filter).done().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_with_a_new_login() {
        let read = |text: &str| serde_json::from_str::<Updated>(text).unwrap();
        let updated = read(r#"{"id":"1450000000000000005","username":"a","bio":null,"flags":0,"premium_since":null,"token":"t"}"#);
        assert_eq!((updated.user.id, &updated.user.bio), (Id(1450000000000000005), &Field::Null));
        assert_eq!((updated.login.token.cloned().as_deref(), updated.login.auth_session_id_hash.is_absent()), (Some("t"), true));
        assert!(read(r#"{"id":"5"}"#).login.token.is_absent());
    }
}
