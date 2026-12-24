// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/discovery/commands/DiscoveryJoinCommands.tsx

use super::discovery_commands::join_guild;
use crate::messaging::tasks::spawn;
use crate::navigation::navigation::NavigationMode;
use crate::navigation::navigation_commands::{select_channel, select_guild};
use crate::slots::{self, ErrorDialog};
use crate::user::account_limit_utils::{block_if_account_limited, handle_account_limited_error};
use crate::user::account_tier_prompt::prompt_for_account_tier;
use base::constants::api_error_codes::api_error_codes;
use base::{tr, Id, Str};
use host::http::Error;
use std::rc::Rc;

fn resolve_join_guild_error_content(code: &str) -> (Str, Str) {
    match code {
        api_error_codes::MAX_GUILD_MEMBERS => {
            (tr!("This community is full"), tr!("This community is at its member limit, so you can't join right now."))
        }
        api_error_codes::MAX_GUILDS => (
            tr!("You're at the community limit"),
            tr!("You're in the maximum number of communities. Leave one and try again."),
        ),
        api_error_codes::USER_BANNED_FROM_GUILD | api_error_codes::USER_IP_BANNED_FROM_GUILD => {
            (tr!("You can't join this community"), tr!("You have been banned from this community."))
        }
        api_error_codes::DISCOVERY_NOT_DISCOVERABLE | api_error_codes::DISCOVERY_DISABLED | api_error_codes::INVITES_DISABLED => (
            tr!("This community is no longer available"),
            tr!("It may have left Explore or turned off new joins. Refresh the page and you won't see it again."),
        ),
        api_error_codes::RATE_LIMITED => (tr!("You're going too fast"), tr!("Please wait a moment and try again.")),
        _ => (tr!("Couldn't join this community"), tr!("Something went wrong. Please try again in a moment.")),
    }
}

fn show_join_guild_error_modal(error: &Error) {
    if !handle_account_limited_error(error) {
        let (title, message) = resolve_join_guild_error_content(error.code.as_deref().unwrap_or_default());
        slots::ERROR_DIALOG.call(ErrorDialog { title, message });
    }
}

fn join_again(guild_id: Id, target: Option<(Id, Option<Id>)>) {
    spawn(async move {
        let _ = join_discovery_guild(guild_id, target).await;
    });
}

/// `target`: the channel, and the message in it, to open then. False: it failed, and the person has been told.
pub async fn join_discovery_guild(guild_id: Id, target: Option<(Id, Option<Id>)>) -> bool {
    if block_if_account_limited() {
        return false;
    }
    if let Err(error) = join_guild(guild_id).await {
        if !prompt_for_account_tier(&error, Some(Rc::new(move || join_again(guild_id, target)))) {
            show_join_guild_error_modal(&error);
        }
        return false;
    }
    match target {
        Some((channel_id, message_id)) => select_channel(Some(guild_id), Some(channel_id), message_id, NavigationMode::Push),
        None => select_guild(guild_id, None, NavigationMode::Push),
    }
    true
}
