// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/LexicalMessageCommand.ts

use super::command_utils::{ParsedCommand, BAN_DELETE_MESSAGE_SECONDS};
use base::{Id, Str};
use editor::composer::composer_handle::ComposerHandle;
use editor::composer::nodes::composer_command_node::is_composer_command_node;
use editor::composer::nodes::slash_optional_hint_node::is_slash_optional_hint_node;
use editor::composer::nodes::slash_separator_node::is_slash_separator_node;
use editor::composer::nodes::slash_slot_node::{slash_slot, slash_slot_wire_text, SlashSlotNode};
use editor::composer::slash_slot_persistence::SlashSlotValidity;
use editor::composer::slash_slot_validation::{parse_composer_wire_id, ComposerWireKind, SlashSlotType};
use editor::core::node::{Key, ROOT};

#[derive(Clone, Debug, PartialEq)]
pub enum LexicalMessageCommandResolution {
    NoCommand,
    /// Something of it is missing or wrong.
    InvalidCommand,
    ValidCommand(ParsedCommand),
}

struct Slots(Vec<(Key, SlashSlotNode)>);

impl Slots {
    fn has_only(&self, allowed: &[&str]) -> bool {
        self.0.iter().all(|(_, slot)| allowed.contains(&&*slot.option_name))
    }

    fn get(&self, name: &str, kind: SlashSlotType) -> Option<(Key, &SlashSlotNode)> {
        let (key, slot) = self.0.iter().find(|(_, slot)| &*slot.option_name == name)?;
        (slot.option_type == kind).then_some((*key, slot))
    }

    fn string(&self, name: &str, allow_empty: bool) -> Option<Str> {
        let (key, slot) = self.get(name, SlashSlotType::String)?;
        if key.text_content().trim().is_empty() {
            return allow_empty.then_some(Str::EMPTY);
        }
        let wire = slash_slot_wire_text(key).trim();
        (slot.validity != SlashSlotValidity::Invalid && !wire.is_empty()).then(|| wire.text().into())
    }

    /// `None`: it is wrong. `Some(None)`: it is not there.
    fn optional_string(&self, name: &str) -> Option<Option<Str>> {
        if !self.0.iter().any(|(_, slot)| &*slot.option_name == name) {
            return Some(None);
        }
        let (key, _) = self.get(name, SlashSlotType::String)?;
        if key.text_content().trim().is_empty() {
            return Some(None);
        }
        self.string(name, false).map(Some)
    }

    fn user(&self, name: &str) -> Option<Id> {
        let (key, _) = self.get(name, SlashSlotType::User).filter(|(_, slot)| slot.validity != SlashSlotValidity::Invalid)?;
        Id::parse(&parse_composer_wire_id(&slash_slot_wire_text(key).trim(), ComposerWireKind::User)?)
    }

    fn choice(&self, name: &str) -> Option<String> {
        let (_, slot) = self.get(name, SlashSlotType::Choice).filter(|(_, slot)| slot.validity != SlashSlotValidity::Invalid)?;
        let wire = slot.resolved_wire.as_ref()?.text();
        slot.choices.iter().any(|choice| *choice.value == *wire).then_some(wire)
    }
}

/// The command and its arguments, if nothing else stands in the field.
fn read_structure() -> Option<(Key, Slots)> {
    let blocks = ROOT.children();
    let [block] = blocks.as_slice() else { return None };
    if !block.is_element() {
        return None;
    }
    let mut children = block.children().into_iter();
    let command = children.next().filter(|first| is_composer_command_node(*first))?;
    let mut slots: Vec<(Key, SlashSlotNode)> = Vec::new();
    for child in children {
        if let Some(slot) = slash_slot(child) {
            if slots.iter().any(|(_, known)| known.option_name == slot.option_name) {
                return None;
            }
            slots.push((child, slot));
        } else if !(is_slash_separator_node(child)
            || is_slash_optional_hint_node(child)
            || (child.is_text() && child.text_content().trim().is_empty()))
        {
            return None;
        }
    }
    Some((command, Slots(slots)))
}

fn contains_command_node(node: Key) -> bool {
    is_composer_command_node(node) || node.children().into_iter().any(contains_command_node)
}

fn resolve_command(command: Key, slots: &Slots) -> Option<ParsedCommand> {
    let name = command.text_content().trim().text();
    let allowed: &[&str] = match name.as_str() {
        "/nick" => &["nickname"],
        "/kick" => &["user", "reason"],
        "/ban" => &["user", "delete_messages", "reason"],
        "/msg" => &["user", "message"],
        "/me" | "/spoiler" | "/tts" => &["message"],
        _ => return None,
    };
    if !slots.has_only(allowed) {
        return None;
    }
    let content = || slots.string("message", false);
    Some(match name.as_str() {
        "/nick" => ParsedCommand::Nick { nickname: slots.string("nickname", true)? },
        "/kick" => ParsedCommand::Kick { user_id: slots.user("user")?, reason: slots.optional_string("reason")? },
        "/ban" => {
            let seconds = slots.choice("delete_messages").filter(|choice| BAN_DELETE_MESSAGE_SECONDS.contains(&choice.as_str()))?;
            ParsedCommand::Ban {
                user_id: slots.user("user")?,
                delete_message_seconds: seconds.parse().ok()?,
                reason: slots.optional_string("reason")?,
            }
        }
        "/msg" => ParsedCommand::Msg { user_id: slots.user("user")?, message: content()? },
        "/me" => ParsedCommand::Me { content: content()? },
        "/spoiler" => ParsedCommand::Spoiler { content: content()? },
        _ => ParsedCommand::Tts { content: content()? },
    })
}

pub fn resolve_lexical_message_command(handle: Option<&ComposerHandle>) -> LexicalMessageCommandResolution {
    use LexicalMessageCommandResolution::{InvalidCommand, NoCommand, ValidCommand};
    let Some(handle) = handle else { return NoCommand };
    handle.editor().read(|| match read_structure() {
        Some((command, slots)) => resolve_command(command, &slots).map_or(InvalidCommand, ValidCommand),
        None if contains_command_node(ROOT) => InvalidCommand,
        None => NoCommand,
    })
}
