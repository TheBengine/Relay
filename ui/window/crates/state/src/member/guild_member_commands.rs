// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/commands/GuildMemberCommands.ts

use crate::app::endpoints;
use crate::member::member_pending_edits::MemberEditField;
use crate::slots::{ErrorDialog, ERROR_DIALOG};
use crate::{guild_members, member_pending_edits};
use base::constants::api_error_codes::api_error_codes;
use base::wire::{self, Field, When};
use base::{tr, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Serialize;

static LOGGER: Logger = Logger::new("GuildMembers");

#[derive(Clone, Debug, Default, Serialize)]
pub struct MemberUpdateParams {
    #[serde(flatten)]
    pub member: wire::Member,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub channel_id: Field<Id>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub connection_id: Field<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct GuildProfilePatch {
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub avatar: Field<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub banner: Field<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub bio: Field<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub pronouns: Field<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub accent_color: Field<u32>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub nick: Field<Str>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub profile_flags: Field<u32>,
    #[serde(skip_serializing_if = "Field::is_absent")]
    pub mention_flags: Field<u32>,
}

#[derive(Serialize)]
struct TimeoutPatch {
    communication_disabled_until: Option<When>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout_reason: Option<Str>,
}

async fn request_member_patch(guild_id: Id, target: Id, body: &impl Serialize) -> Result<wire::Member, Error> {
    let updated: wire::Member = http::patch(endpoints::guild_member(guild_id, target)).json(body).send().await?;
    guild_members().handle_member_add(guild_id, &updated);
    Ok(updated)
}

async fn request_role_change(add: bool, guild_id: Id, user_id: Id, role_id: Id) -> Result<(), Error> {
    let endpoint = endpoints::guild_member_role(guild_id, user_id, role_id);
    if add { http::put(endpoint).done().await } else { http::delete(endpoint).done().await }
}

/// Says why something could not be done to a member (`showVoiceMemberModerationFailedModal`).
pub fn show_voice_member_moderation_failed_modal(error: &Error, fallback_title: Str) {
    let (title, message) = match error.code.as_deref() {
        Some(api_error_codes::MISSING_PERMISSIONS) => {
            (tr!("You can't do that"), tr!("You don't have permission to do this to this member."))
        }
        Some(api_error_codes::USER_NOT_IN_VOICE) => {
            (tr!("They left the call"), tr!("This member isn't connected to voice anymore."))
        }
        Some(api_error_codes::UNKNOWN_MEMBER) => {
            (tr!("Member not found"), tr!("This member is no longer in the community. Refresh and try again."))
        }
        _ => (fallback_title, tr!("Something went wrong. Please try again in a moment.")),
    };
    ERROR_DIALOG.call(ErrorDialog { title, message });
}

pub async fn update(guild_id: Id, user_id: Id, params: MemberUpdateParams) -> Result<wire::Member, Error> {
    let result = request_member_patch(guild_id, user_id, &params).await;
    match &result {
        Ok(_) => LOGGER.debug(format!("Updated member {user_id} in guild {guild_id}")),
        Err(error) => LOGGER.error(format!("Failed to update member {user_id} in guild {guild_id}: {}", error.message)),
    }
    result
}

pub fn set_role(guild_id: Id, user_id: Id, role_id: Id, has_role: bool) {
    member_pending_edits().submit(
        guild_id,
        user_id,
        MemberEditField::Role(role_id),
        has_role,
        move |value| request_role_change(value, guild_id, user_id, role_id),
        move |error| {
            LOGGER.error(format!(
                "Failed to set role {role_id} to {has_role} for member {user_id} in guild {guild_id}: {}",
                error.message
            ));
            show_voice_member_moderation_failed_modal(error, tr!("Couldn't update roles"));
        },
    );
}

pub fn set_own_role(guild_id: Id, user_id: Id, role_id: Id, has_role: bool, on_failure: impl Fn(&Error) + 'static) {
    member_pending_edits().submit(
        guild_id,
        user_id,
        MemberEditField::Role(role_id),
        has_role,
        move |value| request_role_change(value, guild_id, Id::ME, role_id),
        move |error| {
            LOGGER.error(format!("Failed to set own role {role_id} to {has_role} in guild {guild_id}: {}", error.message));
            on_failure(error);
        },
    );
}

/// `field` is `Mute` or `Deaf`.
pub fn set_voice_moderation(guild_id: Id, user_id: Id, field: MemberEditField, value: bool) {
    let is_mute = field == MemberEditField::Mute;
    member_pending_edits().submit(
        guild_id,
        user_id,
        field,
        value,
        move |next| async move {
            let body = if is_mute { serde_json::json!({ "mute": next }) } else { serde_json::json!({ "deaf": next }) };
            request_member_patch(guild_id, user_id, &body).await.map(|_| ())
        },
        move |error| {
            LOGGER.error(format!("Failed to set {field:?} to {value} for member {user_id} in guild {guild_id}: {}", error.message));
            show_voice_member_moderation_failed_modal(error, if is_mute { tr!("Community mute") } else { tr!("Community deafen") });
        },
    );
}

pub async fn update_profile(guild_id: Id, params: GuildProfilePatch) -> Result<wire::Member, Error> {
    let result = request_member_patch(guild_id, Id::ME, &params).await;
    match &result {
        Ok(_) => LOGGER.debug(format!("Updated current user's per-guild profile in guild {guild_id}")),
        Err(error) => {
            LOGGER.error(format!("Failed to update current user's per-guild profile in guild {guild_id}: {}", error.message));
        }
    }
    result
}

pub async fn kick(guild_id: Id, user_id: Id, reason: Option<Str>) -> Result<(), Error> {
    let result = http::delete(endpoints::guild_member(guild_id, user_id)).reason(reason).done().await;
    match &result {
        Ok(()) => LOGGER.debug(format!("Kicked member {user_id} from guild {guild_id}")),
        Err(error) => LOGGER.error(format!("Failed to kick member {user_id} from guild {guild_id}: {}", error.message)),
    }
    result
}

/// `communication_disabled_until`: `None` ends the timeout.
pub async fn timeout(
    guild_id: Id,
    user_id: Id,
    communication_disabled_until: Option<f64>,
    timeout_reason: Option<Str>,
) -> Result<(), Error> {
    let body = TimeoutPatch {
        communication_disabled_until: communication_disabled_until.map(When::from_ms),
        timeout_reason: timeout_reason.filter(|reason| !reason.is_empty()),
    };
    let result = request_member_patch(guild_id, user_id, &body).await.map(|_| ());
    match &result {
        Ok(()) => LOGGER.debug(format!("Updated timeout for member {user_id} in guild {guild_id}")),
        Err(error) => LOGGER.error(format!("Failed to update timeout for member {user_id} in guild {guild_id}: {}", error.message)),
    }
    result
}
