// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/devtools/utils/CommandUtils.ts. A command is always a chip in the field, so what reads
// one from plain text (`parseCommand`, `isCommand`, `transformWrappingCommands`) is left out.

use base::wire::Field;
use base::{tr, Id, Str};
use host::log::Logger;
use state::channel::private_channel_commands::{ensure_dm_channel, open_dm_channel};
use state::guild::guild_commands;
use state::member::guild_member_commands::{self, GuildProfilePatch};
use state::messaging::message_commands::{self, SendMessageParams};
use state::messaging::system_message::create_system_message;
use state::user::nickname_utils::get_display_name;
use state::{guild_members, users};
use std::cell::RefCell;
use std::collections::HashMap;

const LOGGER: Logger = Logger::new("CommandUtils");

pub const DEFAULT_BAN_DELETE_MESSAGE_SECONDS: u32 = 86_400;
/// `BAN_DELETE_MESSAGE_SECONDS_CHOICE_VALUES`
pub const BAN_DELETE_MESSAGE_SECONDS: [&str; 7] = ["0", "3600", "21600", "43200", "86400", "259200", "604800"];

#[derive(Clone, Debug, PartialEq)]
pub enum ParsedCommand {
    Nick { nickname: Str },
    Kick { user_id: Id, reason: Option<Str> },
    Ban { user_id: Id, delete_message_seconds: u32, reason: Option<Str> },
    Msg { user_id: Id, message: Str },
    Me { content: Str },
    Spoiler { content: Str },
    Tts { content: Str },
}

pub fn does_command_send_current_channel_message(command: &ParsedCommand) -> bool {
    matches!(command, ParsedCommand::Me { .. } | ParsedCommand::Spoiler { .. } | ParsedCommand::Tts { .. })
}

/// A line that only this window shows.
pub fn say_in_channel(channel_id: Id, content: Str) {
    message_commands::create_optimistic(channel_id, &create_system_message(channel_id, content));
}

thread_local! {
    /// Of communities where one's own member is not known.
    static LOCAL_CURRENT_USER_NICKNAMES: RefCell<HashMap<Id, Option<Str>>> = RefCell::default();
}

/// The nickname as it was, and the name without one.
fn current_user_nickname_labels(guild_id: Id) -> (Str, Str) {
    let member = users().current_user_id().and_then(|id| guild_members().get_member(guild_id, id));
    let user = users().current_user().or_else(|| member.as_ref().map(|member| member.user.clone()));
    let fallback = user.map_or_else(|| tr!("Unknown user"), |user| get_display_name(&user));
    let nickname = match &member {
        Some(member) => member.nick.clone(),
        None => LOCAL_CURRENT_USER_NICKNAMES.with_borrow(|all| all.get(&guild_id).cloned().flatten()),
    };
    let nickname = nickname.map(|nickname| nickname.trim().to_string()).filter(|nickname| !nickname.is_empty());
    (nickname.map_or_else(|| fallback.clone(), Str::from), fallback)
}

fn update_current_user_nickname(guild_id: Id, nickname: Option<Str>) {
    let member = users().current_user_id().and_then(|id| guild_members().get_member(guild_id, id));
    let Some(member) = member else {
        LOCAL_CURRENT_USER_NICKNAMES.with_borrow_mut(|all| all.insert(guild_id, nickname));
        return;
    };
    LOCAL_CURRENT_USER_NICKNAMES.with_borrow_mut(|all| all.remove(&guild_id));
    let nick = nickname.map_or(Field::Null, Field::Is);
    guild_members().handle_member_add(guild_id, &base::wire::Member { nick, ..member.to_wire() });
}

/// `Err`: why it failed, for the person.
pub async fn execute_command(command: ParsedCommand, channel_id: Id, guild_id: Option<Id>) -> Result<(), Str> {
    let unexpected = || tr!("An unexpected error occurred. Please try again.");
    let told = |error: host::http::Error| {
        LOGGER.error(format!("Failed to execute command: {error}"));
        let fields = error.field_errors();
        let mut messages: Vec<Str> = Vec::new();
        for (_, message) in fields {
            if !messages.contains(&message) {
                messages.push(message);
            }
        }
        let fields = messages.join(" ");
        if fields.is_empty() { error.message.clone().unwrap_or_else(unexpected) } else { fields.into() }
    };
    match command {
        ParsedCommand::Nick { nickname } => {
            let guild_id = guild_id.ok_or_else(unexpected)?;
            let (previous, fallback) = rx::untracked(|| current_user_nickname_labels(guild_id));
            let nickname = Some(nickname).filter(|nickname| !nickname.is_empty());
            let nick = nickname.clone().map_or(Field::Null, Field::Is);
            guild_member_commands::update_profile(guild_id, GuildProfilePatch { nick, ..Default::default() }).await.map_err(told)?;
            rx::untracked(|| update_current_user_nickname(guild_id, nickname.clone()));
            let line = tr!(
                "You changed your nickname in this community from **{previousNickname}** to **{newNickname}**.",
                previousNickname = previous,
                newNickname = nickname.unwrap_or(fallback)
            );
            say_in_channel(channel_id, line);
        }
        ParsedCommand::Kick { user_id, reason } => {
            guild_member_commands::kick(guild_id.ok_or_else(unexpected)?, user_id, reason).await.map_err(told)?;
        }
        ParsedCommand::Ban { user_id, delete_message_seconds, reason } => {
            let guild_id = guild_id.ok_or_else(unexpected)?;
            let reason = reason.as_deref();
            guild_commands::ban_member(guild_id, user_id, Some(delete_message_seconds), reason, Some(0)).await.map_err(told)?;
        }
        ParsedCommand::Msg { user_id, message } => {
            let Ok(dm_channel_id) = ensure_dm_channel(user_id).await else {
                let user = rx::untracked(|| users().get_user(user_id));
                let name = user.map_or_else(|| user_id.to_string().into(), |user| get_display_name(&user));
                let line = format!("Failed to send a message to **{name}**. They may have DMs disabled or you may be blocked.");
                say_in_channel(channel_id, line.into());
                return Ok(());
            };
            let params =
                SendMessageParams { content: message, nonce: Id::at(base::time::now()), flags: Some(0), ..Default::default() };
            if message_commands::send(dm_channel_id, params).wait().await.is_some() {
                if let Err(error) = open_dm_channel(user_id).await {
                    LOGGER.error(format!("Failed to dispatch /msg command DM: {error}"));
                }
            }
        }
        ParsedCommand::Me { .. } | ParsedCommand::Spoiler { .. } | ParsedCommand::Tts { .. } => {}
    }
    Ok(())
}
