// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/commands/InviteCommands.tsx

//! Left out: other servers than the own one (`target`), and looking at a community before joining it.

use crate::app::active_instance_product_name::get_active_instance_product_name;
use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use crate::messaging::tasks::spawn;
use crate::navigation::navigation::NavigationMode;
use crate::navigation::navigation_commands::select_channel;
use crate::slots::{self, ErrorDialog};
use crate::user::account_limit_utils::{block_if_account_limited, handle_account_limited_error};
use crate::user::account_tier_prompt::prompt_for_account_tier;
use crate::{guild_members, invites, users};
use base::constants::api_error_codes::api_error_codes;
use base::constants::channel_constants::{channel_types, invite_types};
use base::constants::guild_constants::guild_features;
use base::wire::{self, Invite};
use base::{tr, Id, Str};
use host::http::{self, Error, Kind};
use host::log::Logger;
use rx::untracked;
use serde::Serialize;
use serde_json::json;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("Invites");

/// Seconds; what is `None` is as the server wants it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CreateInviteParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_age: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_uses: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporary: Option<bool>,
}

fn invite_target_channel_id(channel: &wire::Channel) -> Option<Id> {
    let kind = channel.r#type.or(0);
    (!matches!(kind, channel_types::GUILD_CATEGORY | channel_types::GUILD_LINK)).then_some(channel.id)
}

fn is_current_user_guild_member(guild_id: Id) -> bool {
    untracked(|| users().current_user_id().is_some_and(|me| guild_members().get_member(guild_id, me).is_some()))
}

fn show_generic_error_modal(title: Str, message: Str) {
    slots::ERROR_DIALOG.call(ErrorDialog { title, message });
}

/// Whether that was it: banned, or the account is limited. Then the person has been told.
pub fn show_guild_join_refusal(error: &Error) -> bool {
    if handle_account_limited_error(error) {
        return true;
    }
    match error.code.as_deref().unwrap_or_default() {
        api_error_codes::USER_BANNED_FROM_GUILD => {
            show_generic_error_modal(tr!("You're banned"), tr!("You are banned from this community and cannot join."));
        }
        api_error_codes::USER_IP_BANNED_FROM_GUILD => {
            show_generic_error_modal(tr!("Your IP is banned"), tr!("Your IP address is banned from this community and you cannot join."));
        }
        _ => return false,
    }
    true
}

fn is_raid_detected(invite: Option<&Invite>) -> bool {
    let guild = invite.filter(|invite| invite.r#type == invite_types::GUILD).and_then(|invite| invite.guild.value());
    let features = guild.and_then(|guild| guild.features.value());
    features.is_some_and(|features| features.iter().any(|feature| *feature == guild_features::RAID_DETECTED))
}

fn show_guild_invite_accept_failure(invite: Option<&Invite>, error: &Error) {
    if show_guild_join_refusal(error) {
        return;
    }
    let could_not_join = || tr!("Couldn't join community");
    match error.code.as_deref().unwrap_or_default() {
        api_error_codes::INVITES_DISABLED => show_generic_error_modal(
            tr!("Invites paused"),
            if is_raid_detected(invite) {
                tr!(
                    "{productName} spotted a possible raid here. Invites are paused. Try again later.",
                    productName = get_active_instance_product_name()
                )
            } else {
                tr!("Admins paused invites. You can't join right now.")
            },
        ),
        api_error_codes::FEATURE_TEMPORARILY_DISABLED if error.status == 403 => slots::FEATURE_TEMPORARILY_DISABLED.call(()),
        api_error_codes::MAX_GUILD_MEMBERS => show_generic_error_modal(
            tr!("Community at capacity"),
            tr!("This community is at its member limit and isn't accepting new members right now."),
        ),
        api_error_codes::MAX_GUILDS => {
            if let Some(me) = untracked(|| users().current_user()) {
                show_generic_error_modal(
                    tr!("Too many communities"),
                    tr!(
                        "{count, plural, one {You're in # community, the most you can join. Leave a community before joining another one.} other {You're in # communities, the most you can join. Leave a community before joining another one.}}",
                        count = me.max_guilds()
                    ),
                );
            }
        }
        api_error_codes::TEMPORARY_INVITE_REQUIRES_PRESENCE => show_generic_error_modal(
            tr!("Gateway connection required"),
            tr!("Temporary invites need a live connection. Check yours and try again."),
        ),
        api_error_codes::GUILD_VISIT_AGE_RESTRICTED => {
            show_generic_error_modal(could_not_join(), tr!("This community is for adults only."));
        }
        _ if error.kind == Kind::Refused && error.status >= 400 => {
            show_generic_error_modal(could_not_join(), tr!("Try again in a moment."));
        }
        _ => {}
    }
}

pub async fn fetch(code: &str) -> Result<Invite, Error> {
    LOGGER.debug(format!("Fetching invite with code {code}"));
    http::get(endpoints::invite(code)).send().await.or_log(LOGGER, format!("Failed to fetch invite with code {code}"))
}

/// Asked once, however many want it.
pub async fn fetch_with_coalescing(code: &str) -> Result<Rc<Invite>, Error> {
    invites().fetch_invite(code).await
}

async fn accept(code: &str) -> Result<(), Error> {
    if block_if_account_limited() {
        return Err(Error::default());
    }
    LOGGER.debug(format!("Accepting invite with code {code}"));
    let accepted = http::post(endpoints::invite(code)).json(&json!({})).done().await;
    accepted.or_log(LOGGER, format!("Failed to accept invite with code {code}"))
}

fn go(guild_id: Id, channel_id: Option<Id>) {
    select_channel(Some(guild_id), channel_id, None, NavigationMode::Push);
}

async fn accept_fetched(code: &str, invite: &Invite) -> Result<(), Error> {
    let channel = invite.channel.value();
    match (invite.r#type, channel, invite.guild.value()) {
        (invite_types::GROUP_DM, Some(channel), _) => {
            LOGGER.debug(format!("Accepting group DM invite {code} and opening channel {}", channel.id));
            accept(code).await?;
            go(Id::ME, Some(channel.id));
        }
        (invite_types::GUILD, Some(channel), Some(guild)) => {
            if is_current_user_guild_member(guild.id) {
                LOGGER.debug(format!("User already in guild {}", guild.id));
            } else {
                LOGGER.debug(format!("User not in guild {}, accepting invite {code}", guild.id));
                accept(code).await?;
            }
            go(guild.id, invite_target_channel_id(channel));
        }
        _ => {
            LOGGER.error(format!("Invite {code} is not a guild or group DM invite"));
            return Err(Error::default());
        }
    }
    Ok(())
}

fn accept_again(code: Str) {
    spawn(async move { drop(accept_and_transition_to_channel(&code).await) });
}

/// When it fails the person has been told.
pub async fn accept_and_transition_to_channel(code: &str) -> Result<(), Error> {
    LOGGER.debug(format!("Fetching invite details before accepting: {code}"));
    let (invite, result) = match fetch_with_coalescing(code).await {
        Ok(invite) => {
            let result = accept_fetched(code, &invite).await;
            (Some(invite), result)
        }
        Err(error) => (None, Err(error)),
    };
    let Err(error) = result else { return Ok(()) };
    if error.is_aborted() {
        return Err(error);
    }
    LOGGER.error(format!("Failed to accept invite and transition for code {code}: {error}"));
    if error.status == 404 || error.has_code(api_error_codes::UNKNOWN_INVITE) {
        LOGGER.debug(format!("Invite {code} not found, removing from store"));
        invites().handle_invite_delete(code);
    }
    let again = Str::from(code.to_string());
    if !prompt_for_account_tier(&error, Some(Rc::new(move || accept_again(again.clone())))) {
        show_guild_invite_accept_failure(invite.as_deref(), &error);
    }
    Err(error)
}

pub fn open_accept_modal(code: &str) {
    let code = Str::from(code.to_string());
    let asked = code.clone();
    spawn(async move { drop(fetch_with_coalescing(&asked).await) });
    slots::INVITE_ACCEPT.call(code);
}

pub async fn create(channel_id: Id, params: CreateInviteParams) -> Result<Invite, Error> {
    LOGGER.debug(format!("Creating invite for channel {channel_id}"));
    let request = http::post(endpoints::channel_invites(channel_id)).json(&params);
    request.send().await.or_log(LOGGER, format!("Failed to create invite for channel {channel_id}"))
}

pub async fn list(channel_id: Id) -> Result<Vec<Invite>, Error> {
    LOGGER.debug(format!("Listing invites for channel {channel_id}"));
    let answer = http::get(endpoints::channel_invites(channel_id)).send().await;
    answer.or_log(LOGGER, format!("Failed to list invites for channel {channel_id}"))
}

pub async fn remove(code: &str) -> Result<(), Error> {
    LOGGER.debug(format!("Deleting invite with code {code}"));
    http::delete(endpoints::invite(code)).done().await.or_log(LOGGER, format!("Failed to delete invite with code {code}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messaging::tasks::settle;
    use host::http::Reply;
    use std::cell::RefCell;

    #[test]
    fn a_full_community() {
        host::session::session().pretend(Id(1), "token");
        http::answer_with(|_| Reply::of(403, json!({"code": "MAX_GUILD_MEMBERS"})));
        let invite = json!({"code": "a", "type": 0, "guild": {"id": "5"}, "channel": {"id": "6"}});
        let invite: Invite = serde_json::from_value(invite).unwrap();
        let told = Rc::new(RefCell::new(Vec::new()));
        let log = told.clone();
        slots::ERROR_DIALOG.fill(move |dialog| log.borrow_mut().push(dialog.title.to_string()));
        spawn(async move {
            let error = accept_fetched("a", &invite).await.unwrap_err();
            show_guild_invite_accept_failure(Some(&invite), &error);
        });
        settle();
        assert_eq!(*told.borrow(), ["Community at capacity"]);
    }
}
