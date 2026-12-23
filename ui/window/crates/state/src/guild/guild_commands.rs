// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/commands/GuildCommands.ts

//! Vanity addresses and discovery are left out: Relay has neither.

#[allow(unused_imports)]
use crate::guild::pending::*;
use crate::guild::guild_role_order_utils::{create_role_hoist_order_payload, create_role_order_payload};
use base::wire::{self, Field, When};
use base::{Id, Permissions, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

static LOGGER: Logger = Logger::new("GuildCommands");

/// Notes how it went; the answer stays the same.
fn noted<T>(result: Result<T, Error>, done: impl FnOnce() -> String, failed: impl FnOnce() -> String) -> Result<T, Error> {
    match &result {
        Ok(_) => LOGGER.debug(done()),
        Err(error) => LOGGER.error(format!("{}: {error:?}", failed())),
    }
    result
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct GuildBanUser {
    pub id: Id,
    pub username: Str,
    #[serde(default)]
    pub global_name: Option<Str>,
    #[serde(default)]
    pub tag: Str,
    #[serde(default)]
    pub discriminator: Str,
    #[serde(default)]
    pub avatar: Option<Str>,
    #[serde(default)]
    pub bot: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct GuildBan {
    pub user: GuildBanUser,
    #[serde(default)]
    pub reason: Option<Str>,
    #[serde(default)]
    pub moderator_id: Option<Id>,
    pub banned_at: When,
    #[serde(default)]
    pub expires_at: Option<When>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct AuditLogChange {
    pub key: Str,
    #[serde(default)]
    pub old_value: Option<Value>,
    #[serde(default)]
    pub new_value: Option<Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct GuildAuditLogEntryResponse {
    pub id: Id,
    pub action_type: u32,
    #[serde(default)]
    pub user_id: Option<Id>,
    #[serde(default)]
    pub target_id: Option<Str>,
    #[serde(default)]
    pub reason: Option<Str>,
    #[serde(default)]
    pub options: Option<Value>,
    #[serde(default)]
    pub changes: Vec<AuditLogChange>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct AuditLogWebhookResponse {
    pub id: Id,
    #[serde(default)]
    pub guild_id: Option<Id>,
    #[serde(default)]
    pub channel_id: Option<Id>,
    #[serde(default)]
    pub name: Str,
    #[serde(default)]
    pub avatar_hash: Option<Str>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct GuildAuditLogFetchResponse {
    pub audit_log_entries: Vec<GuildAuditLogEntryResponse>,
    pub users: Vec<wire::User>,
    pub webhooks: Vec<AuditLogWebhookResponse>,
    pub threads: Vec<wire::Channel>,
}

/// From `ChannelMoveOperation.ts`; the area of the channel list works it out.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelMoveOperation {
    pub channel_id: Id,
    pub new_parent_id: Option<Id>,
    pub preceding_sibling_id: Option<Id>,
    pub position: i32,
}

/// `icon` is a data address.
pub async fn create(name: &str, icon: Option<&str>) -> Result<wire::Guild, Error> {
    let answer = http::post("/guilds").json(&json!({"icon": icon, "name": name})).send().await;
    noted(answer, || format!("Created new guild: {name}"), || "Failed to create guild".into())
}

pub async fn create_from_template(name: &str, icon: Option<&str>, template: &Value) -> Result<wire::Guild, Error> {
    let answer = http::post("/guilds").json(&json!({"name": name, "icon": icon, "template": template})).send().await;
    noted(answer, || format!("Created new guild from template: {name}"), || "Failed to create guild from template".into())
}

macro_rules! payload {
    ($(#[$meta:meta])* pub struct $name:ident { $($key:ident: $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, Default, PartialEq, Serialize)]
        pub struct $name { $(#[serde(skip_serializing_if = "Field::is_absent")] pub $key: Field<$ty>,)* }
    };
}
payload! {
    /// Only what changes is `Is` or `Null`.
    pub struct GuildUpdatePayload {
        name: Str,
        icon: Str,
        banner: Str,
        splash: Str,
        embed_splash: Str,
        splash_card_alignment: u32,
        afk_channel_id: Id,
        afk_timeout: u32,
        system_channel_id: Id,
        system_channel_flags: u32,
        features: Vec<Str>,
        default_message_notifications: i64,
        message_history_cutoff: When,
        verification_level: u32,
        mfa_level: u32,
        nsfw_level: u32,
        nsfw: bool,
        content_warning_level: u32,
        content_warning_text: Str,
        explicit_content_filter: u32,
        relay_description: Str,
        relay_accent: Value,
    }
}

pub async fn update(guild_id: Id, params: &GuildUpdatePayload) -> Result<wire::Guild, Error> {
    let answer = http::patch(format!("/guilds/{guild_id}")).json(params).send().await;
    noted(answer, || format!("Updated guild {guild_id}"), || format!("Failed to update guild {guild_id}"))
}

/// `None` for a community that is not known.
pub async fn toggle_feature(guild_id: Id, feature: &str, enabled: bool) -> Result<Option<wire::Guild>, Error> {
    let Some(guild) = rx::untracked(|| crate::guilds().get_guild(guild_id)) else {
        LOGGER.error(format!("Cannot toggle feature on unknown guild {guild_id}"));
        return Ok(None);
    };
    let mut features = guild.features.to_vec();
    if !enabled {
        features.retain(|known| known != feature);
    } else if !guild.has_feature(feature) {
        features.push(feature.to_owned().into());
    }
    update(guild_id, &GuildUpdatePayload { features: Field::Is(features), ..Default::default() }).await.map(Some)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SelfAssignableRoleInput {
    pub id: Id,
    pub description: Str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SelfAssignableRoleSectionInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Str>,
    pub content: Str,
    pub roles: Vec<SelfAssignableRoleInput>,
    pub max_roles: Option<u32>,
    pub required_role_ids: Vec<Id>,
}

pub async fn update_self_assignable_role_sections(
    guild_id: Id,
    sections: &[SelfAssignableRoleSectionInput],
) -> Result<Vec<wire::SelfAssignableRoleSection>, Error> {
    let answer = http::put(format!("/guilds/{guild_id}/self-assignable-roles")).json(&json!({"sections": sections})).send().await;
    noted(
        answer,
        || format!("Updated self-assignable role sections in guild {guild_id}"),
        || format!("Failed to update self-assignable role sections in guild {guild_id}"),
    )
}

pub async fn move_channel(guild_id: Id, operation: &ChannelMoveOperation) -> Result<(), Error> {
    let channel_id = operation.channel_id;
    let body = json!([{
        "id": channel_id,
        "parent_id": operation.new_parent_id,
        "preceding_sibling_id": operation.preceding_sibling_id,
        "lock_permissions": false,
        "position": operation.position,
    }]);
    let answer = http::patch(format!("/guilds/{guild_id}/channels")).json(&body).retries(5).done().await;
    noted(
        answer,
        || format!("Moved channel {channel_id} in guild {guild_id}"),
        || format!("Failed to move channel {channel_id} in guild {guild_id}"),
    )
}

pub async fn create_role(
    guild_id: Id,
    name: &str,
    color: Option<u32>,
    permissions: Option<Permissions>,
    icon_source_role_id: Option<Id>,
) -> Result<wire::Role, Error> {
    let mut body = serde_json::Map::from_iter([("name".to_owned(), json!(name))]);
    body.extend(color.map(|color| ("color".to_owned(), json!(color))));
    body.extend(permissions.map(|permissions| ("permissions".to_owned(), json!(permissions))));
    body.extend(icon_source_role_id.map(|id| ("icon_source_role_id".to_owned(), json!(id))));
    let answer = http::post(format!("/guilds/{guild_id}/roles")).json(&body).send().await;
    noted(
        answer,
        || format!("Created role \"{name}\" in guild {guild_id}"),
        || format!("Failed to create role in guild {guild_id}"),
    )
}

/// The `id` in `patch` is not looked at.
pub async fn update_role(guild_id: Id, role_id: Id, patch: &wire::Role) -> Result<(), Error> {
    let mut body = json!(patch);
    if let Some(body) = body.as_object_mut() {
        body.remove("id");
    }
    let answer = http::patch(format!("/guilds/{guild_id}/roles/{role_id}")).json(&body).done().await;
    noted(
        answer,
        || format!("Updated role {role_id} in guild {guild_id}"),
        || format!("Failed to update role {role_id} in guild {guild_id}"),
    )
}

pub async fn delete_role(guild_id: Id, role_id: Id) -> Result<(), Error> {
    let answer = http::delete(format!("/guilds/{guild_id}/roles/{role_id}")).done().await;
    noted(
        answer,
        || format!("Deleted role {role_id} from guild {guild_id}"),
        || format!("Failed to delete role {role_id} from guild {guild_id}"),
    )
}

pub async fn set_role_order(guild_id: Id, ordered_role_ids: &[Id]) -> Result<(), Error> {
    let body = create_role_order_payload(guild_id, ordered_role_ids);
    let answer = http::patch(format!("/guilds/{guild_id}/roles")).json(&body).retries(5).done().await;
    noted(
        answer,
        || format!("Updated role ordering in guild {guild_id}"),
        || format!("Failed to update role ordering in guild {guild_id}"),
    )
}

pub async fn set_role_hoist_order(guild_id: Id, ordered_role_ids: &[Id]) -> Result<(), Error> {
    let body = create_role_hoist_order_payload(guild_id, ordered_role_ids);
    let answer = http::patch(format!("/guilds/{guild_id}/roles/hoist-positions")).json(&body).retries(5).done().await;
    noted(
        answer,
        || format!("Updated role hoist ordering in guild {guild_id}"),
        || format!("Failed to update role hoist ordering in guild {guild_id}"),
    )
}

pub async fn reset_role_hoist_order(guild_id: Id) -> Result<(), Error> {
    let answer = http::delete(format!("/guilds/{guild_id}/roles/hoist-positions")).done().await;
    noted(
        answer,
        || format!("Reset role hoist ordering in guild {guild_id}"),
        || format!("Failed to reset role hoist ordering in guild {guild_id}"),
    )
}

pub async fn remove(guild_id: Id) -> Result<(), Error> {
    let answer = http::post(format!("/guilds/{guild_id}/delete")).json(&json!({})).done().await;
    noted(answer, || format!("Deleted guild {guild_id}"), || format!("Failed to delete guild {guild_id}"))
}

pub async fn leave(guild_id: Id, delete_messages: bool) -> Result<(), Error> {
    let request = http::delete(format!("/users/@me/guilds/{guild_id}"));
    let answer = request.query_if("delete_messages", delete_messages.then_some(true)).done().await;
    noted(answer, || format!("Left guild {guild_id}"), || format!("Failed to leave guild {guild_id}"))
}

pub async fn bulk_delete_my_messages(guild_id: Id) -> Result<(), Error> {
    let answer = http::post(format!("/users/@me/guilds/{guild_id}/messages/bulk-delete-mine")).json(&json!({})).done().await;
    noted(
        answer,
        || format!("Deleted caller's messages in guild {guild_id}"),
        || format!("Failed to delete caller's messages in guild {guild_id}"),
    )
}

pub async fn fetch_guild_invites(guild_id: Id) -> Result<Vec<wire::Invite>, Error> {
    crate::invites().handle_guild_invites_fetch_pending(guild_id);
    let answer = http::get(format!("/guilds/{guild_id}/invites")).send::<Vec<wire::Invite>>().await;
    match &answer {
        Ok(invites) => crate::invites().handle_guild_invites_fetch_success(guild_id, invites),
        Err(error) => {
            LOGGER.error(format!("Failed to fetch invites for guild {guild_id}: {error:?}"));
            crate::invites().handle_guild_invites_fetch_error(guild_id);
        }
    }
    answer
}

pub async fn transfer_ownership(guild_id: Id, new_owner_id: Id) -> Result<wire::Guild, Error> {
    let request = http::post(format!("/guilds/{guild_id}/transfer-ownership"));
    let answer = request.json(&json!({"new_owner_id": new_owner_id})).send().await;
    noted(
        answer,
        || format!("Transferred ownership of guild {guild_id} to {new_owner_id}"),
        || format!("Failed to transfer ownership of guild {guild_id}"),
    )
}

pub async fn ban_member(
    guild_id: Id,
    user_id: Id,
    delete_message_seconds: Option<u32>,
    reason: Option<&str>,
    ban_duration_seconds: Option<u32>,
) -> Result<(), Error> {
    let mut body = json!({"delete_message_seconds": delete_message_seconds.unwrap_or(0), "reason": reason});
    if let (Some(seconds), Some(body)) = (ban_duration_seconds, body.as_object_mut()) {
        body.insert("ban_duration_seconds".into(), json!(seconds));
    }
    let answer = http::put(format!("/guilds/{guild_id}/bans/{user_id}")).json(&body).done().await;
    noted(
        answer,
        || format!("Banned user {user_id} from guild {guild_id}"),
        || format!("Failed to ban user {user_id} from guild {guild_id}"),
    )
}

pub async fn unban_member(guild_id: Id, user_id: Id) -> Result<(), Error> {
    let answer = http::delete(format!("/guilds/{guild_id}/bans/{user_id}")).done().await;
    noted(
        answer,
        || format!("Unbanned user {user_id} from guild {guild_id}"),
        || format!("Failed to unban user {user_id} from guild {guild_id}"),
    )
}

pub async fn fetch_bans(guild_id: Id) -> Result<Vec<GuildBan>, Error> {
    let answer = http::get(format!("/guilds/{guild_id}/bans")).send().await;
    noted(answer, || format!("Fetched bans for guild {guild_id}"), || format!("Failed to fetch bans for guild {guild_id}"))
}

pub async fn fetch_guild_audit_logs(
    guild_id: Id,
    user_id: Option<Id>,
    action_type: Option<u32>,
    limit: Option<u32>,
    before_log_id: Option<Id>,
) -> Result<GuildAuditLogFetchResponse, Error> {
    let request = http::get(format!("/guilds/{guild_id}/audit-logs")).query_if("limit", limit).query_if("before", before_log_id);
    let answer = request.query_if("user_id", user_id).query_if("action_type", action_type).send().await;
    noted(
        answer,
        || format!("Fetched audit log entries for guild {guild_id}"),
        || format!("Failed to fetch audit logs for guild {guild_id}"),
    )
}
