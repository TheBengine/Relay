// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserCommands.ts

use crate::app::endpoints;
use crate::users;
use base::wire::{self, Field, When};
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use host::session::session;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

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

pub type HarvestDataFilter = BulkDeleteMyMessagesFilter;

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
            session().renew(token, self.auth_session_id_hash.cloned());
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

/// Whether the tag is taken.
pub async fn check_fluxer_tag_availability(username: &str, discriminator: &str) -> Result<bool, Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Answer {
        taken: bool,
    }
    let request = http::get(endpoints::USER_CHECK_TAG).query("username", username).query("discriminator", discriminator);
    Ok(request.send::<Answer>().await?.taken)
}

pub async fn start_email_change() -> Result<EmailChangeStartResponse, Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_START).json(&json!({})).send().await
}

pub async fn resend_email_change_original(ticket: &str) -> Result<(), Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_RESEND_ORIGINAL).json(&json!({ "ticket": ticket })).done().await
}

pub async fn verify_email_change_original(ticket: &str, code: &str) -> Result<EmailChangeVerifyOriginalResponse, Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_VERIFY_ORIGINAL).json(&json!({ "ticket": ticket, "code": code })).send().await
}

pub async fn request_email_change_new(
    ticket: &str,
    new_email: &str,
    original_proof: &str,
    new_password: Option<&str>,
) -> Result<EmailChangeRequestNewResponse, Error> {
    let mut body = json!({ "ticket": ticket, "new_email": new_email, "original_proof": original_proof });
    if let (Some(body), Some(password)) = (body.as_object_mut(), new_password) {
        body.insert("new_password".into(), password.into());
    }
    http::post(endpoints::USER_EMAIL_CHANGE_REQUEST_NEW).json(&body).send().await
}

pub async fn resend_email_change_new(ticket: &str) -> Result<(), Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_RESEND_NEW).json(&json!({ "ticket": ticket })).done().await
}

pub async fn verify_email_change_new(ticket: &str, code: &str, original_proof: &str) -> Result<EmailChangeVerifyNewResponse, Error> {
    let body = json!({ "ticket": ticket, "code": code, "original_proof": original_proof });
    http::post(endpoints::USER_EMAIL_CHANGE_VERIFY_NEW).json(&body).send().await
}

pub async fn request_bounced_email_change_new(new_email: &str) -> Result<EmailChangeRequestNewResponse, Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_BOUNCED_REQUEST_NEW).json(&json!({ "new_email": new_email })).send().await
}

pub async fn resend_bounced_email_change_new(ticket: &str) -> Result<(), Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_BOUNCED_RESEND_NEW).json(&json!({ "ticket": ticket })).done().await
}

pub async fn verify_bounced_email_change_new(ticket: &str, code: &str) -> Result<wire::User, Error> {
    http::post(endpoints::USER_EMAIL_CHANGE_BOUNCED_VERIFY_NEW).json(&json!({ "ticket": ticket, "code": code })).send().await
}

pub async fn start_password_change() -> Result<PasswordChangeStartResponse, Error> {
    http::post(endpoints::USER_PASSWORD_CHANGE_START).json(&json!({})).send().await
}

pub async fn resend_password_change_code(ticket: &str) -> Result<(), Error> {
    http::post(endpoints::USER_PASSWORD_CHANGE_RESEND).json(&json!({ "ticket": ticket })).done().await
}

pub async fn verify_password_change_code(ticket: &str, code: &str) -> Result<PasswordChangeVerifyResponse, Error> {
    http::post(endpoints::USER_PASSWORD_CHANGE_VERIFY).json(&json!({ "ticket": ticket, "code": code })).send().await
}

pub async fn complete_password_change(ticket: &str, verification_proof: &str, new_password: &str) -> Result<(), Error> {
    let body = json!({ "ticket": ticket, "verification_proof": verification_proof, "new_password": new_password });
    http::post(endpoints::USER_PASSWORD_CHANGE_COMPLETE).json(&body).send::<NewToken>().await?.take();
    LOGGER.debug("Password changed successfully");
    Ok(())
}

/// Relay asks for the current password in the same call.
pub async fn update_password_with_sudo(new_password: &str, current_password: &str) -> Result<(), Error> {
    let body = json!({ "new_password": new_password, "current_password": current_password });
    http::post(endpoints::USER_PASSWORD).json(&body).send::<NewToken>().await?.take();
    LOGGER.debug("Password changed successfully");
    Ok(())
}

/// `PublicKeyCredentialCreationOptionsJSON`, as the browser wants it.
pub async fn get_web_authn_registration_options() -> Result<Value, Error> {
    http::post(endpoints::USER_MFA_WEBAUTHN_REGISTRATION_OPTIONS).json(&json!({})).send().await
}

pub async fn register_web_authn_credential(response: &Value, challenge: &str, name: &str) -> Result<(), Error> {
    let body = json!({ "response": response, "challenge": challenge, "name": name });
    http::post(endpoints::USER_MFA_WEBAUTHN_CREDENTIALS).json(&body).done().await?;
    LOGGER.debug("WebAuthn credential registered");
    session().clear_sudo_token();
    Ok(())
}

/// `PublicKeyCredentialRequestOptionsJSON`, as the browser wants it.
pub async fn get_passkey_check_options() -> Result<Value, Error> {
    http::post(endpoints::SUDO_WEBAUTHN_OPTIONS).send().await
}

/// To turn it on: the challenge and what the passkey answered to it.
pub async fn set_web_authn_two_factor(passkey: Option<(&str, &Value)>) -> Result<Option<Vec<BackupCode>>, Error> {
    #[derive(Deserialize)]
    struct Answer {
        user: wire::User,
        backup_codes: Option<Vec<BackupCode>>,
    }
    let body = match passkey {
        None => json!({ "enabled": false }),
        Some((challenge, response)) => {
            json!({ "enabled": true, "mfa_method": "webauthn", "webauthn_challenge": challenge, "webauthn_response": response })
        }
    };
    let answer: Answer = http::put(endpoints::USER_MFA_WEBAUTHN_TWO_FACTOR).json(&body).send().await?;
    users().handle_user_update(&answer.user, false);
    session().clear_sudo_token();
    Ok(answer.backup_codes)
}

pub async fn rename_web_authn_credential(credential_id: &str, name: &str) -> Result<(), Error> {
    http::patch(endpoints::user_mfa_webauthn_credential(credential_id)).json(&json!({ "name": name })).done().await
}

pub async fn delete_web_authn_credential(credential_id: &str) -> Result<(), Error> {
    http::delete(endpoints::user_mfa_webauthn_credential(credential_id)).json(&json!({})).done().await
}

pub async fn disable_account() -> Result<(), Error> {
    http::post(endpoints::USER_DISABLE).json(&json!({})).done().await
}

pub async fn delete_account() -> Result<(), Error> {
    http::post(endpoints::USER_DELETE).json(&json!({})).done().await
}

pub async fn forget_authorized_ips() -> Result<(), Error> {
    http::delete(endpoints::USER_AUTHORIZED_IPS).json(&json!({})).done().await
}

pub async fn bulk_delete_my_messages(filter: &BulkDeleteMyMessagesFilter) -> Result<(), Error> {
    http::post(endpoints::USER_BULK_DELETE_MY_MESSAGES).json(filter).done().await
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct HarvestRequestResponse {
    harvest_id: Id,
}

pub async fn request_data_harvest() -> Result<Id, Error> {
    Ok(http::post(endpoints::USER_HARVEST).send::<HarvestRequestResponse>().await?.harvest_id)
}

pub async fn request_filtered_data_harvest(filter: &HarvestDataFilter) -> Result<Id, Error> {
    Ok(http::post(endpoints::USER_HARVEST_FILTERED).json(filter).send::<HarvestRequestResponse>().await?.harvest_id)
}

pub async fn get_latest_harvest() -> Result<Option<HarvestStatusResponse>, Error> {
    http::get(endpoints::USER_HARVEST_LATEST).send().await
}

pub async fn get_harvest_download_url(harvest_id: Id) -> Result<HarvestDownloadUrlResponse, Error> {
    http::get(endpoints::user_harvest_download(harvest_id)).send().await
}

/// The newest message of each conversation.
pub async fn preload_dm_messages(channel_ids: &[Id]) -> Result<BTreeMap<Id, wire::Message>, Error> {
    let request = http::post(endpoints::USER_PRELOAD_MESSAGES).json(&json!({ "channels": channel_ids }));
    let messages: BTreeMap<Id, wire::Message> = request.send::<Option<_>>().await?.unwrap_or_default();
    // WAITS crate::messaging_messages().handle_message_preload(&messages);
    Ok(messages)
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
