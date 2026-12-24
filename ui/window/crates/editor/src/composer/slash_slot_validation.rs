// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/slashSlotValidation.ts

use super::command_option::CommandChoice;
use super::parser::{parse_single_token, EmojiKind, MentionKind, Node, ParserFlags};
use crate::core::wide::Wide;
use serde::{Serialize, Serializer};
use std::rc::Rc;

named! {
    pub enum SlashSlotType {
        String = "string",
        User = "user",
        Channel = "channel",
        Role = "role",
        Integer = "integer",
        Number = "number",
        Boolean = "boolean",
        Choice = "choice",
    }
}

impl Serialize for SlashSlotType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

named! {
    pub enum SlashSlotValidationError {
        Required = "required",
        UnknownUser = "unknown-user",
        UnknownRole = "unknown-role",
        UnknownChannel = "unknown-channel",
        NotAnInteger = "not-an-integer",
        NotANumber = "not-a-number",
        NotABoolean = "not-a-boolean",
        InvalidChoice = "invalid-choice",
    }
}

/// Finds the id of what was written, without its `@` or `#`.
pub type SlashSlotResolver<'a> = &'a dyn Fn(&Wide) -> Option<Rc<str>>;

#[derive(Clone, Copy, Default)]
pub struct SlashSlotResolvers<'a> {
    pub resolve_user: Option<SlashSlotResolver<'a>>,
    pub resolve_channel: Option<SlashSlotResolver<'a>>,
    pub resolve_role: Option<SlashSlotResolver<'a>>,
    pub required: bool,
    pub choices: Option<&'a [CommandChoice]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlashSlotValidationResult {
    pub valid: bool,
    pub resolved_wire: Option<Wide>,
    pub error: Option<SlashSlotValidationError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerWireKind {
    User,
    Role,
    Channel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposerWireToken {
    Mention { kind: ComposerWireKind, id: Rc<str> },
    Emoji { id: Rc<str>, animated: bool },
}

const WIRE_TOKEN_FLAGS: u32 =
    ParserFlags::ALLOW_USER_MENTIONS | ParserFlags::ALLOW_ROLE_MENTIONS | ParserFlags::ALLOW_CHANNEL_MENTIONS;

fn is_digit(unit: &u16) -> bool {
    (0x30..=0x39).contains(unit)
}

/// `/^\d+$/`
fn is_bare_id(text: &[u16]) -> bool {
    !text.is_empty() && text.iter().all(is_digit)
}

/// `/^-?\d+$/`
pub(super) fn is_integer(text: &Wide) -> bool {
    let units = text.units();
    is_bare_id(units.strip_prefix(&[b'-' as u16]).unwrap_or(units))
}

/// `/^-?\d+(\.\d+)?$/`
pub(super) fn is_number(text: &Wide) -> bool {
    match text.find(".", 0) {
        Some(point) => is_integer(&text.head(point)) && is_bare_id(text.tail(point + 1).units()),
        None => is_integer(text),
    }
}

/// `text.toLowerCase()` when that is `true` or `false`.
pub(super) fn boolean_wire(text: &Wide) -> Option<Wide> {
    let text = text.text();
    ["true", "false"].into_iter().find(|word| text.eq_ignore_ascii_case(word)).map(Wide::from)
}

/// `choice.name.toLowerCase() === text.toLowerCase()`
pub(super) fn is_choice_name(choice: &CommandChoice, text: &Wide) -> bool {
    choice.name.to_lowercase() == text.text().to_lowercase()
}

pub fn parse_composer_wire_token(wire: &Wide) -> Option<ComposerWireToken> {
    if wire.is_empty() || wire.trim() != *wire {
        return None;
    }
    let mention = |kind, id: String| Some(ComposerWireToken::Mention { kind, id: id.into() });
    match parse_single_token(wire, WIRE_TOKEN_FLAGS)? {
        Node::Emoji { kind: EmojiKind::Custom { id, animated, .. }, .. } => {
            Some(ComposerWireToken::Emoji { id: id.into(), animated })
        }
        Node::Mention { kind: MentionKind::User { id }, .. } => mention(ComposerWireKind::User, id),
        Node::Mention { kind: MentionKind::Role { id }, .. } => mention(ComposerWireKind::Role, id),
        Node::Mention { kind: MentionKind::Channel { id }, .. } => mention(ComposerWireKind::Channel, id),
        _ => None,
    }
}

pub fn parse_composer_wire_id(wire: &Wide, kind: ComposerWireKind) -> Option<Rc<str>> {
    match parse_composer_wire_token(wire)? {
        ComposerWireToken::Mention { kind: found, id } if found == kind => Some(id),
        _ => None,
    }
}

pub(super) fn strip_leading_sigil(text: &Wide, sigil: char) -> Wide {
    if text.at(0).map(u32::from) == Some(sigil as u32) {
        text.tail(1)
    } else {
        text.clone()
    }
}

fn valid(resolved_wire: Option<Wide>) -> SlashSlotValidationResult {
    SlashSlotValidationResult { valid: true, resolved_wire, error: None }
}

fn checked(resolved_wire: Option<Wide>, error: SlashSlotValidationError) -> SlashSlotValidationResult {
    match resolved_wire {
        Some(wire) => valid(Some(wire)),
        None => SlashSlotValidationResult { valid: false, resolved_wire: None, error: Some(error) },
    }
}

fn resolve_mention(text: &Wide, kind: ComposerWireKind, resolver: Option<SlashSlotResolver<'_>>) -> Option<Wide> {
    let (opening, sigil) = match kind {
        ComposerWireKind::User => ("<@", '@'),
        ComposerWireKind::Role => ("<@&", '@'),
        ComposerWireKind::Channel => ("<#", '#'),
    };
    let id = parse_composer_wire_id(text, kind)
        .or_else(|| is_bare_id(text.units()).then(|| text.text().into()))
        .or_else(|| resolver?(&strip_leading_sigil(text, sigil)))?;
    Some(format!("{opening}{id}>").into())
}

pub fn validate_slot(
    option_type: SlashSlotType,
    raw_text: &Wide,
    resolvers: &SlashSlotResolvers<'_>,
) -> SlashSlotValidationResult {
    use SlashSlotValidationError as Error;
    let text = raw_text.trim();
    if text.is_empty() {
        return if resolvers.required { checked(None, Error::Required) } else { valid(None) };
    }
    let mention = |kind, resolver| resolve_mention(&text, kind, resolver);
    match option_type {
        SlashSlotType::User => checked(mention(ComposerWireKind::User, resolvers.resolve_user), Error::UnknownUser),
        SlashSlotType::Role => checked(mention(ComposerWireKind::Role, resolvers.resolve_role), Error::UnknownRole),
        SlashSlotType::Channel => {
            checked(mention(ComposerWireKind::Channel, resolvers.resolve_channel), Error::UnknownChannel)
        }
        SlashSlotType::Integer => checked(is_integer(&text).then_some(text), Error::NotAnInteger),
        SlashSlotType::Number => checked(is_number(&text).then_some(text), Error::NotANumber),
        SlashSlotType::Boolean => checked(boolean_wire(&text), Error::NotABoolean),
        SlashSlotType::Choice => {
            let is_chosen = |choice: &&CommandChoice| text == *choice.value || is_choice_name(choice, &text);
            let choice = resolvers.choices.unwrap_or_default().iter().find(is_chosen);
            checked(choice.map(|choice| Wide::from(&*choice.value)), Error::InvalidChoice)
        }
        SlashSlotType::String => valid(Some(text)),
    }
}
