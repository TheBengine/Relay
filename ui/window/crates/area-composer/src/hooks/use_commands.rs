// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/devtools/hooks/useCommands.ts and
// filterCommandsByQuery, getCommandInsertionText in messaging/utils/SlashCommandUtils.ts

use base::{tr, Permissions, Str};
use editor::composer::command_option::{CommandChoice, CommandOption};
use editor::composer::slash_slot_validation::SlashSlotType;
use editor::core::wide::Wide;
use state::runtime_config;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandKind {
    /// Writes this into the message.
    Simple { content: &'static str },
    Action { permission: Option<Permissions>, requires_guild: bool, options: Rc<[CommandOption]> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub name: Str,
    pub description: Str,
    pub kind: CommandKind,
}

/// `BAN_DELETE_MESSAGE_OPTIONS` in moderation/constants/BanDeleteMessageOptions.ts
fn ban_delete_message_choices() -> Rc<[CommandChoice]> {
    let choices = [
        ("0", tr!("Don't delete any")),
        ("3600", tr!("Previous hour")),
        ("21600", tr!("Previous 6 hours")),
        ("43200", tr!("Previous 12 hours")),
        ("86400", tr!("Previous 24 hours")),
        ("259200", tr!("Previous 3 days")),
        ("604800", tr!("Previous 7 days")),
    ];
    choices.into_iter().map(|(value, name)| CommandChoice { name: Rc::from(&*name), value: value.into() }).collect()
}

fn option(name: &str, description: &str, kind: SlashSlotType) -> CommandOption {
    CommandOption {
        name: name.into(),
        description: description.into(),
        kind,
        required: true,
        allow_empty: Some(false),
        choices: Some(Rc::from([])),
    }
}

fn simple(name: &'static str, content: &'static str, description: Str) -> Command {
    Command { name: name.into(), description, kind: CommandKind::Simple { content } }
}

fn action(name: &'static str, description: Str, permission: Option<Permissions>, requires_guild: bool, options: Vec<CommandOption>) -> Command {
    Command { name: name.into(), description, kind: CommandKind::Action { permission, requires_guild, options: options.into() } }
}

/// `useCommands`
pub fn get_commands() -> Vec<Rc<Command>> {
    let text = |name: &str, description: Str| option(name, &description, SlashSlotType::String);
    let message = || text("message", tr!("The message to send."));
    let query = || text("query", tr!("What to search for."));
    let member = || option("user", &tr!("The member to target."), SlashSlotType::User);
    let reason = || CommandOption { required: false, ..text("reason", tr!("Reason (optional).")) };
    let nickname = CommandOption {
        allow_empty: Some(true),
        ..text("nickname", tr!("Your new nickname, or leave blank to reset it."))
    };
    let deletes = CommandOption {
        choices: Some(ban_delete_message_choices()),
        ..option("delete_messages", &tr!("How much of the member's recent message history to delete."), SlashSlotType::Choice)
    };
    let commands = [
        simple("/shrug", r"¯\_(ツ)_/¯", tr!("Appends ¯\\_(ツ)_/¯ to your message.")),
        simple("/tableflip", "(╯°□°)╯︵ ┻━┻", tr!("Appends (╯°□°)╯︵ ┻━┻ to your message.")),
        simple("/unflip", "┬─┬ ノ( ゜-゜ノ)", tr!("Appends ┬─┬ ノ( ゜-゜ノ) to your message.")),
        action("/me", tr!("Send an action message (wraps in italics)."), None, false, vec![message()]),
        action("/spoiler", tr!("Send a spoiler message (wraps in spoiler tags)."), None, false, vec![message()]),
        action("/tts", tr!("Send a text-to-speech message."), Some(Permissions::SEND_TTS_MESSAGES), false, vec![message()]),
        action("/nick", tr!("Change your nickname in this community."), Some(Permissions::CHANGE_NICKNAME), true, vec![nickname]),
        action("/kick", tr!("Kick a member from this community."), Some(Permissions::KICK_MEMBERS), true, vec![member(), reason()]),
        action(
            "/ban",
            tr!("Ban a member from this community."),
            Some(Permissions::BAN_MEMBERS),
            true,
            vec![member(), deletes, reason()],
        ),
        action("/msg", tr!("Send a direct message to a user."), None, false, vec![member(), message()]),
        action("/saved", tr!("Send a saved media item."), None, false, vec![query()]),
        action("/sticker", tr!("Send a sticker."), None, false, vec![query()]),
        action("/gif", tr!("Search for and send a GIF."), None, false, vec![query()]),
    ];
    let without_messages = runtime_config().direct_messages_disabled();
    commands.into_iter().filter(|command| !without_messages || command.name != "/msg").map(Rc::new).collect()
}

pub fn filter_commands_by_query(commands: Vec<Rc<Command>>, query: &str) -> Vec<Rc<Command>> {
    let query = query.to_lowercase();
    commands.into_iter().filter(|command| command.name.to_lowercase().contains(&query)).collect()
}

/// `createComposerCommandReplacement`: from, to, and what is written there.
pub fn create_composer_command_replacement(
    display: &Wide,
    text_up_to_cursor: &Wide,
    match_start: i32,
    command: &Command,
) -> (i32, i32, Wide) {
    let start = if text_up_to_cursor.head(match_start).trim().is_empty() { 0 } else { match_start };
    let replaces_remainder = command.name == "/me" || command.name == "/spoiler";
    let end = if replaces_remainder { display.len() } else { text_up_to_cursor.len() };
    let text = match command.kind {
        CommandKind::Simple { content } => content,
        CommandKind::Action { .. } => &command.name,
    };
    (start, end, format!("{text} ").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_takes_the_place_of_its_name() {
        let shrug = simple("/shrug", "hm", Str::default());
        let replaced = create_composer_command_replacement(&"  /shr and".into(), &"  /shr".into(), 2, &shrug);
        assert_eq!(replaced, (0, 6, "hm ".into()));
        let me = action("/me", Str::default(), None, false, Vec::new());
        assert_eq!(create_composer_command_replacement(&"/m and".into(), &"/m".into(), 0, &me), (0, 6, "/me ".into()));
    }
}
