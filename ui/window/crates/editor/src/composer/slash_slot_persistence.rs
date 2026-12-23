// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/SlashSlotPersistence.ts

use super::command_option::{CommandChoice, CommandOption};
use super::slash_slot_validation::{
    boolean_wire, is_choice_name, is_integer, is_number, parse_composer_wire_id, ComposerWireKind, SlashSlotType,
    SlashSlotValidationError,
};
use super::textarea_segment_manager::{MentionSegment, MentionSegmentType};
use crate::core::wide::Wide;
use base::text::{decode_uri_component, encode_uri_component, utf16_len};
use serde::Serialize;
use serde_json::{Map, Value};
use std::rc::Rc;

const COMPOSER_SLASH_COMMAND_STATE_SEGMENT_PREFIX: &str = "slash-command-state:";
const COMPOSER_SLASH_COMMAND_STATE_MAX_ID_LENGTH: usize = 32_768;
const COMPOSER_SLASH_SLOT_STATE_SEGMENT_PREFIX: &str = "slash-slot-state:";
pub const COMPOSER_SLASH_SLOT_STATE_MAX_ID_LENGTH: usize = 32_768;

named! {
    /// From nodes/SlashSlotNode.ts
    pub enum SlashSlotValidity {
        Neutral = "neutral",
        Valid = "valid",
        Invalid = "invalid",
    }
}

/// `allow_empty` came with version 2 of the state: without it the state is of version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersistedSlashSlotState {
    pub option_name: Rc<str>,
    pub option_type: SlashSlotType,
    pub required: bool,
    pub description: Rc<str>,
    pub choices: Rc<[CommandChoice]>,
    pub validity: SlashSlotValidity,
    pub validation_error: Option<SlashSlotValidationError>,
    pub touched: bool,
    pub allow_empty: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersistedSlashCommandState {
    pub command_name: Rc<str>,
    pub optional_options: Rc<[CommandOption]>,
}

/// The JSON of a slot's state, in the order of the source.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SlotStateJson<'a> {
    version: u8,
    option_name: &'a str,
    option_type: SlashSlotType,
    required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    allow_empty: Option<bool>,
    description: &'a str,
    choices: &'a [CommandChoice],
    validity: &'static str,
    validation_error: Option<&'static str>,
    touched: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CommandStateJson<'a> {
    version: u8,
    command_name: &'a str,
    optional_options: &'a [CommandOption],
}

const SLOT_STATE_V1_KEYS: [&str; 9] = [
    "version",
    "optionName",
    "optionType",
    "required",
    "description",
    "choices",
    "validity",
    "validationError",
    "touched",
];
const COMMAND_STATE_KEYS: [&str; 3] = ["version", "commandName", "optionalOptions"];
const COMMAND_OPTION_KEYS: [&str; 6] = ["name", "description", "type", "required", "allowEmpty", "choices"];
const COMMAND_OPTION_REQUIRED_KEYS: [&str; 4] = ["name", "description", "type", "required"];
const CHOICE_KEYS: [&str; 2] = ["name", "value"];

/// `/^[a-z0-9_-]{1,32}$/`
fn is_option_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name.bytes().all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

/// `/^\/[a-z0-9_-]{1,32}$/`
fn is_command_name(name: &str) -> bool {
    name.strip_prefix('/').is_some_and(is_option_name)
}

pub fn has_exact_keys(value: &Map<String, Value>, keys: &[&str]) -> bool {
    value.len() == keys.len() && keys.iter().all(|key| value.contains_key(*key))
}

fn has_allowed_keys(value: &Map<String, Value>, allowed_keys: &[&str], required_keys: &[&str]) -> bool {
    value.keys().all(|key| allowed_keys.contains(&key.as_str()))
        && required_keys.iter().all(|key| value.contains_key(*key))
}

fn bounded_single_line_string(value: Option<&Value>, maximum_length: usize) -> Option<&str> {
    value?.as_str().filter(|text| utf16_len(text) <= maximum_length && !text.contains(['\n', '\r']))
}

fn is_version(value: &Map<String, Value>, version: f64) -> bool {
    value.get("version").and_then(Value::as_f64) == Some(version)
}

fn parse_choices(value: Option<&Value>) -> Option<Rc<[CommandChoice]>> {
    let choices = value?.as_array().filter(|choices| choices.len() <= 25)?;
    let parsed = choices.iter().map(|choice| {
        let choice = choice.as_object().filter(|choice| has_exact_keys(choice, &CHOICE_KEYS))?;
        let text = |key: &str| bounded_single_line_string(choice.get(key), 100).filter(|text| !text.is_empty());
        Some(CommandChoice { name: text("name")?.into(), value: text("value")?.into() })
    });
    parsed.collect()
}

fn parse_command_option(option: &Value) -> Option<CommandOption> {
    let option = option
        .as_object()
        .filter(|option| has_allowed_keys(option, &COMMAND_OPTION_KEYS, &COMMAND_OPTION_REQUIRED_KEYS))?;
    let name = option.get("name")?.as_str().filter(|name| is_option_name(name))?;
    let description = bounded_single_line_string(option.get("description"), 2_048)?;
    let kind = SlashSlotType::parse(option.get("type")?.as_str()?)?;
    if option.get("required") != Some(&Value::Bool(false)) {
        return None;
    }
    let allow_empty = match option.get("allowEmpty") {
        Some(allow_empty) => Some(allow_empty.as_bool()?),
        None => None,
    };
    let choices = match option.get("choices") {
        Some(choices) => Some(parse_choices(Some(choices))?),
        None => None,
    };
    if kind == SlashSlotType::Choice && choices.as_ref().is_none_or(|choices| choices.is_empty()) {
        return None;
    }
    Some(CommandOption {
        name: name.into(),
        description: description.into(),
        kind,
        required: false,
        allow_empty,
        choices,
    })
}

pub fn parse_persisted_slash_command_options(value: &Value) -> Option<Vec<CommandOption>> {
    let options = value.as_array().filter(|options| options.len() <= 25)?;
    let mut parsed: Vec<CommandOption> = Vec::with_capacity(options.len());
    for option in options {
        let option = parse_command_option(option)?;
        if parsed.iter().any(|known| known.name == option.name) {
            return None;
        }
        parsed.push(option);
    }
    Some(parsed)
}

fn parse_command_state(value: &Value) -> Option<PersistedSlashCommandState> {
    let value = value.as_object().filter(|value| has_exact_keys(value, &COMMAND_STATE_KEYS) && is_version(value, 1.0))?;
    let command_name = value.get("commandName")?.as_str().filter(|name| is_command_name(name))?;
    let optional_options = parse_persisted_slash_command_options(value.get("optionalOptions")?)?;
    Some(PersistedSlashCommandState { command_name: command_name.into(), optional_options: optional_options.into() })
}

fn parse_state(value: &Value) -> Option<PersistedSlashSlotState> {
    let value = value.as_object()?;
    let has_keys = |more: usize| {
        value.len() == SLOT_STATE_V1_KEYS.len() + more && SLOT_STATE_V1_KEYS.iter().all(|key| value.contains_key(*key))
    };
    let allow_empty = if is_version(value, 1.0) && has_keys(0) {
        None
    } else if is_version(value, 2.0) && has_keys(1) {
        Some(value.get("allowEmpty")?.as_bool()?)
    } else {
        return None;
    };
    let state = PersistedSlashSlotState {
        option_name: value.get("optionName")?.as_str().filter(|name| is_option_name(name))?.into(),
        option_type: SlashSlotType::parse(value.get("optionType")?.as_str()?)?,
        required: value.get("required")?.as_bool()?,
        description: bounded_single_line_string(value.get("description"), 2_048)?.into(),
        choices: parse_choices(value.get("choices"))?,
        validity: SlashSlotValidity::parse(value.get("validity")?.as_str()?)?,
        validation_error: match value.get("validationError")? {
            Value::Null => None,
            error => Some(SlashSlotValidationError::parse(error.as_str()?)?),
        },
        touched: value.get("touched")?.as_bool()?,
        allow_empty,
    };
    let is_consistent = match state.validity {
        SlashSlotValidity::Neutral => true,
        SlashSlotValidity::Valid => state.touched && state.validation_error.is_none(),
        SlashSlotValidity::Invalid => state.touched && state.validation_error.is_some(),
    };
    let lacks_choices = state.option_type == SlashSlotType::Choice && state.choices.is_empty();
    (is_consistent && !lacks_choices).then_some(state)
}

fn has_valid_resolved_wire(state: &PersistedSlashSlotState, display: &Wide, wire: &Wide) -> bool {
    let text = display.trim();
    match state.option_type {
        SlashSlotType::User => parse_composer_wire_id(wire, ComposerWireKind::User).is_some(),
        SlashSlotType::Role => parse_composer_wire_id(wire, ComposerWireKind::Role).is_some(),
        SlashSlotType::Channel => parse_composer_wire_id(wire, ComposerWireKind::Channel).is_some(),
        SlashSlotType::Integer => is_integer(&text) && *wire == text,
        SlashSlotType::Number => is_number(&text) && *wire == text,
        SlashSlotType::Boolean => boolean_wire(&text).is_some_and(|word| *wire == word),
        SlashSlotType::Choice => state
            .choices
            .iter()
            .any(|choice| *wire == *choice.value && (text == *choice.value || is_choice_name(choice, &text))),
        SlashSlotType::String => !text.is_empty() && *wire == text,
    }
}

/// `prefix + encodeURIComponent(JSON.stringify(state))`
fn state_id(prefix: &str, state: &impl Serialize) -> String {
    let json = serde_json::to_string(state).unwrap_or_default();
    prefix.to_owned() + &encode_uri_component(&json)
}

pub fn create_slash_slot_state_segment_id(state: &PersistedSlashSlotState) -> String {
    let json = SlotStateJson {
        version: if state.allow_empty.is_some() { 2 } else { 1 },
        option_name: &state.option_name,
        option_type: state.option_type,
        required: state.required,
        description: &state.description,
        choices: &state.choices,
        validity: state.validity.as_str(),
        validation_error: state.validation_error.map(SlashSlotValidationError::as_str),
        touched: state.touched,
        allow_empty: state.allow_empty,
    };
    state_id(COMPOSER_SLASH_SLOT_STATE_SEGMENT_PREFIX, &json)
}

pub fn create_slash_command_state_segment_id(
    command_name: &str,
    optional_options: &[CommandOption],
) -> Option<String> {
    if !is_command_name(command_name) {
        return None;
    }
    let options = parse_persisted_slash_command_options(&serde_json::to_value(optional_options).ok()?)?;
    let state = CommandStateJson { version: 1, command_name, optional_options: &options };
    let id = state_id(COMPOSER_SLASH_COMMAND_STATE_SEGMENT_PREFIX, &state);
    (id.len() <= COMPOSER_SLASH_COMMAND_STATE_MAX_ID_LENGTH).then_some(id)
}

fn read_state_id(id: &str, prefix: &str, maximum_length: usize) -> Option<Value> {
    let encoded = id.strip_prefix(prefix).filter(|_| utf16_len(id) <= maximum_length)?;
    serde_json::from_str(&decode_uri_component(encoded)?).ok()
}

pub fn parse_slash_command_state_segment(segment: &MentionSegment) -> Option<PersistedSlashCommandState> {
    if segment.kind != MentionSegmentType::Special || segment.actual_text != segment.display_text {
        return None;
    }
    let state = parse_command_state(&read_state_id(
        &segment.id,
        COMPOSER_SLASH_COMMAND_STATE_SEGMENT_PREFIX,
        COMPOSER_SLASH_COMMAND_STATE_MAX_ID_LENGTH,
    )?)?;
    (segment.display_text == *state.command_name).then_some(state)
}

pub fn parse_slash_slot_state_segment_id(id: &str) -> Option<PersistedSlashSlotState> {
    parse_state(&read_state_id(
        id,
        COMPOSER_SLASH_SLOT_STATE_SEGMENT_PREFIX,
        COMPOSER_SLASH_SLOT_STATE_MAX_ID_LENGTH,
    )?)
}

pub fn parse_slash_slot_state_segment(segment: &MentionSegment) -> Option<PersistedSlashSlotState> {
    let is_slot_text =
        |text: &Wide| text.starts_with(" ") && !text.units().iter().any(|unit| matches!(*unit, 0x0a | 0x0d));
    if segment.kind != MentionSegmentType::Special
        || !is_slot_text(&segment.display_text)
        || !is_slot_text(&segment.actual_text)
    {
        return None;
    }
    let state = parse_slash_slot_state_segment_id(&segment.id)?;
    let display = segment.display_text.tail(1);
    let wire = segment.actual_text.tail(1);
    if !display.is_empty() && !state.touched {
        return None;
    }
    let is_kept = if state.validity == SlashSlotValidity::Valid {
        !display.is_empty() && has_valid_resolved_wire(&state, &display, &wire)
    } else {
        wire == display
    };
    is_kept.then_some(state)
}

pub fn is_slash_slot_state_segment_id(id: &str) -> bool {
    parse_slash_slot_state_segment_id(id).is_some()
}
