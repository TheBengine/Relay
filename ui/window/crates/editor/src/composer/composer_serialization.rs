// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerSerialization.ts

//! The message between its nodes and what is stored and sent: a text with segments.

use super::composer_offsets::first_paragraph;
use super::cut::code_at;
use super::guild_navigation_mentions::{ROLES_NAVIGATION_ID, ROLES_PAGE_MENTION_TOKEN};
use super::nodes::composer_blockquote_line_node::get_composer_line_nodes;
use super::nodes::composer_command_node::{create_composer_command_node, ComposerCommandNode};
use super::nodes::composer_custom_emoji_node::{create_composer_custom_emoji_node, ComposerCustomEmojiNode};
use super::nodes::composer_mention_node::{create_composer_mention_node, ComposerMentionNode};
use super::nodes::composer_plain_segment_node::{create_composer_plain_segment_node, plain_segment};
use super::nodes::composer_standard_emoji_node::{create_composer_standard_emoji_node, ComposerStandardEmojiNode};
use super::nodes::slash_separator_node::create_slash_separator_node;
use super::nodes::slash_slot_node::{create_slash_slot_node, slash_slot, slash_slot_wire_text, SlashSlotNode};
use super::slash_slot_persistence::{
    create_slash_command_state_segment_id, create_slash_slot_state_segment_id, parse_slash_command_state_segment,
    parse_slash_slot_state_segment, parse_slash_slot_state_segment_id, PersistedSlashSlotState, SlashSlotValidity,
};
use super::slash_slot_validation::{
    parse_composer_wire_token, ComposerWireKind, ComposerWireToken, SlashSlotType, SlashSlotValidationError,
};
use super::special_mentions::SpecialMentionKind;
use super::textarea_segment_manager::{MentionSegment, MentionSegmentType};
use crate::core::node::{Key, ROOT};
use crate::core::wide::{Wide, WideBuf};
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComposerProjection {
    pub display: Wide,
    pub segments: Vec<MentionSegment>,
    pub wire: Wide,
}

const COMPOSER_SLASH_SLOT_SEGMENT_PREFIX: &str = "slash-slot:";

/// `/^(?:[0-9#*]\uFE0F?\u20E3|\P{ASCII})+$/u`
fn is_standard_emoji_wire(wire: &Wide) -> bool {
    let units = wire.units();
    let is = |at: usize, unit: u16| units.get(at) == Some(&unit);
    let mut at = 0;
    while let Some((code, length)) = code_at(units, at) {
        if code >= 0x80 {
            at += length;
            continue;
        }
        let keycap = at + 1 + is(at + 1, 0xFE0F) as usize;
        let is_key = u8::try_from(code).is_ok_and(|code| code.is_ascii_digit() || matches!(code, b'#' | b'*'));
        if !is_key || !is(keycap, 0x20E3) {
            return false;
        }
        at = keycap + 1;
    }
    at > 0
}

fn is_standard_emoji_segment(segment: &MentionSegment) -> bool {
    segment.kind == MentionSegmentType::Emoji && is_standard_emoji_wire(&segment.actual_text)
}

/// `/^\d+$/`
fn is_snowflake(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// `/^[a-z0-9_-]{1,32}$/`
fn is_slash_slot_option_name(name: &str) -> bool {
    let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-');
    (1..=32).contains(&name.len()) && name.bytes().all(fits)
}

fn is_valid_segment_wire(segment: &MentionSegment) -> bool {
    let (id, wire) = (&*segment.id, &segment.actual_text);
    if parse_slash_command_state_segment(segment).is_some() || parse_slash_slot_state_segment(segment).is_some() {
        return true;
    }
    if let Some(name) = id.strip_prefix(COMPOSER_SLASH_SLOT_SEGMENT_PREFIX) {
        return segment.kind == MentionSegmentType::Special
            && is_slash_slot_option_name(name)
            && !wire.is_empty()
            && !wire.has("\n")
            && !wire.has("\r");
    }
    let is_mention = |starts: &[&str]| is_snowflake(id) && starts.iter().any(|start| *wire == *format!("<{start}{id}>"));
    match segment.kind {
        MentionSegmentType::Emoji => match parse_composer_wire_token(wire) {
            None => is_standard_emoji_segment(segment),
            Some(ComposerWireToken::Emoji { id: found, .. }) => *found == *id,
            Some(_) => false,
        },
        MentionSegmentType::User => is_mention(&["@", "@!"]),
        MentionSegmentType::Role => is_mention(&["@&"]),
        MentionSegmentType::Channel => is_mention(&["#"]),
        MentionSegmentType::Navigation => id == ROLES_NAVIGATION_ID && *wire == *ROLES_PAGE_MENTION_TOKEN,
        MentionSegmentType::Special => {
            SpecialMentionKind::parse(id).is_some() && *wire == *id && segment.display_text == *id
        }
    }
}

pub fn is_valid_composer_segment(display: &Wide, segment: &MentionSegment, minimum_start: i32) -> bool {
    segment.start >= minimum_start.max(0)
        && segment.end > segment.start
        && segment.end <= display.len()
        && display.slice(segment.start, segment.end) == segment.display_text
        && is_valid_segment_wire(segment)
}

fn slash_slot_state(slot: &SlashSlotNode) -> PersistedSlashSlotState {
    PersistedSlashSlotState {
        option_name: slot.option_name.clone(),
        option_type: slot.option_type,
        required: slot.required,
        description: slot.description.clone(),
        choices: slot.choices.clone(),
        validity: slot.validity,
        validation_error: slot.validation_error,
        touched: slot.touched,
        allow_empty: Some(slot.allow_empty),
    }
}

fn normalize_edited_slash_slot_state(state: PersistedSlashSlotState, display_text: &Wide) -> PersistedSlashSlotState {
    let is_missing = state.required && state.allow_empty != Some(true) && display_text.len() <= 1;
    PersistedSlashSlotState {
        validity: if is_missing { SlashSlotValidity::Invalid } else { SlashSlotValidity::Neutral },
        validation_error: is_missing.then_some(SlashSlotValidationError::Required),
        touched: true,
        ..state
    }
}

fn segment(kind: MentionSegmentType, id: impl Into<Rc<str>>, display: &Wide, wire: &Wide, start: i32) -> MentionSegment {
    MentionSegment {
        kind,
        id: id.into(),
        display_text: display.clone(),
        actual_text: wire.clone(),
        start,
        end: start + display.len(),
    }
}

fn create_slash_slot_state_segment(
    state: &PersistedSlashSlotState,
    display: &Wide,
    wire: &Wide,
    start: i32,
) -> Option<MentionSegment> {
    let id = create_slash_slot_state_segment_id(state);
    let made = segment(MentionSegmentType::Special, id, display, wire, start);
    parse_slash_slot_state_segment(&made).is_some().then_some(made)
}

fn kind_of_wire(kind: ComposerWireKind) -> (MentionSegmentType, SlashSlotType) {
    match kind {
        ComposerWireKind::User => (MentionSegmentType::User, SlashSlotType::User),
        ComposerWireKind::Role => (MentionSegmentType::Role, SlashSlotType::Role),
        ComposerWireKind::Channel => (MentionSegmentType::Channel, SlashSlotType::Channel),
    }
}

fn create_legacy_slash_slot_segment(
    slot: &SlashSlotNode,
    display: &Wide,
    wire: &Wide,
    start: i32,
) -> Option<MentionSegment> {
    if display.is_empty() || wire == display {
        return None;
    }
    Some(match parse_composer_wire_token(wire) {
        Some(ComposerWireToken::Mention { kind, id }) => segment(kind_of_wire(kind).0, id, display, wire, start),
        _ => {
            let id = format!("{COMPOSER_SLASH_SLOT_SEGMENT_PREFIX}{}", slot.option_name);
            segment(MentionSegmentType::Special, id, display, wire, start)
        }
    })
}

fn create_slash_slot_value_node(option_type: SlashSlotType, display: Wide, wire: &Wide) -> Key {
    if let Some(ComposerWireToken::Mention { kind, id }) = parse_composer_wire_token(wire) {
        let (segment_type, wanted) = kind_of_wire(kind);
        if wanted == option_type {
            return create_composer_mention_node(segment_type, id, display, wire.clone());
        }
    }
    Key::text(display)
}

#[derive(Default)]
struct Projecting {
    display: WideBuf,
    wire: WideBuf,
    segments: Vec<MentionSegment>,
}
impl Projecting {
    fn both(&mut self, text: &Wide) {
        self.display.push(text);
        self.wire.push(text);
    }
    fn atom(&mut self, kind: MentionSegmentType, id: impl Into<Rc<str>>, display: &Wide, wire: &Wide) {
        self.segments.push(segment(kind, id, display, wire, self.display.len()));
        self.display.push(display);
        self.wire.push(wire);
    }

    fn node(&mut self, node: Key) {
        let text = node.text_content();
        if let Some(options) = node.with(|it: &ComposerCommandNode| it.optional_options.clone()) {
            match create_slash_command_state_segment_id(&text.text(), &options) {
                Some(id) => self.atom(MentionSegmentType::Special, id, &text, &text),
                None => self.both(&text),
            }
        } else if node.is_text() {
            self.text(node, &text);
        } else if let Some(mention) = node.with(ComposerMentionNode::clone) {
            self.atom(mention.mention_type, mention.mention_id, &text, &mention.wire);
        } else if let Some(emoji) = node.with(ComposerCustomEmojiNode::clone) {
            self.atom(MentionSegmentType::Emoji, emoji.emoji_id, &text, &emoji.wire);
        } else if let Some(emoji) = node.with(ComposerStandardEmojiNode::clone) {
            let wire = emoji.wire();
            self.atom(MentionSegmentType::Emoji, emoji.name, &text, &wire);
            if !is_standard_emoji_wire(&wire) {
                self.segments.pop();
            }
        } else if let Some(slot) = slash_slot(node) {
            self.slot(node, &slot, text);
        } else {
            self.both(&text);
        }
    }

    fn text(&mut self, node: Key, text: &Wide) {
        let Some(plain) = plain_segment(node) else { return self.both(text) };
        let is_valid = *text == plain.display;
        let start = self.display.len();
        let state = parse_slash_slot_state_segment_id(&plain.segment_id);
        if let Some(state) = state.filter(|_| text.starts_with(" ") && !text.has("\n")) {
            let made = if is_valid {
                create_slash_slot_state_segment(&state, text, &plain.wire, start)
            } else {
                let state = normalize_edited_slash_slot_state(state, text);
                create_slash_slot_state_segment(&state, text, text, start)
            };
            self.display.push(text);
            self.wire.push(made.as_ref().map_or(text, |made| &made.actual_text));
            self.segments.extend(made);
        } else if is_valid {
            self.atom(plain.segment_type, plain.segment_id, text, &plain.wire);
        } else {
            self.both(text);
        }
    }

    fn slot(&mut self, node: Key, slot: &SlashSlotNode, text: Wide) {
        let start = self.display.len();
        let mut wire = slash_slot_wire_text(node);
        let after_space = self.display.ends_with(' ')
            && self.wire.ends_with(' ')
            && node.prev().is_some_and(|before| before.text_content().ends_with(" "))
            && self.segments.last().map_or(0, |segment| segment.end) < start;
        let mut persisted = None;
        if after_space {
            let space = Wide::from(" ");
            let display = space.concat(&text);
            let state = slash_slot_state(slot);
            persisted = create_slash_slot_state_segment(&state, &display, &space.concat(&wire), start - 1);
            if persisted.is_none() {
                wire = text.clone();
                let state = normalize_edited_slash_slot_state(state, &display);
                persisted = create_slash_slot_state_segment(&state, &display, &display, start - 1);
            }
        }
        self.segments.extend(persisted.or_else(|| create_legacy_slash_slot_segment(slot, &text, &wire, start)));
        self.display.push(&text);
        self.wire.push(&wire);
    }
}

/// The source stops with an error at a command whose options are too long to keep; here the
/// command stays as text without them.
pub fn project_composer() -> ComposerProjection {
    let mut all = Projecting::default();
    for (index, block) in ROOT.children().into_iter().enumerate() {
        if index > 0 {
            all.both(&"\n".into());
        }
        if block.is_element() {
            get_composer_line_nodes(block).into_iter().for_each(|node| all.node(node));
        } else {
            all.both(&block.text_content());
        }
    }
    ComposerProjection { display: all.display.done(), segments: all.segments, wire: all.wire.done() }
}

pub fn create_composer_segment_nodes(segment: &MentionSegment, plain_text: bool) -> Vec<Key> {
    let MentionSegment { kind, id, display_text: display, actual_text: wire, .. } = segment.clone();
    let plain = || vec![create_composer_plain_segment_node(kind, id.clone(), display.clone(), wire.clone())];
    let command = parse_slash_command_state_segment(segment);
    let slot = if command.is_none() { parse_slash_slot_state_segment(segment) } else { None };
    if plain_text || (command.is_none() && slot.is_none() && id.starts_with(COMPOSER_SLASH_SLOT_SEGMENT_PREFIX)) {
        return plain();
    }
    if let Some(state) = command {
        return vec![create_composer_command_node(display, state.optional_options)];
    }
    if let Some(state) = slot {
        return create_slash_slot_nodes(state, display.tail(1), wire.tail(1));
    }
    if kind != MentionSegmentType::Emoji {
        return vec![create_composer_mention_node(kind, id, display, wire)];
    }
    vec![match parse_composer_wire_token(&wire) {
        Some(ComposerWireToken::Emoji { id, animated }) => {
            create_composer_custom_emoji_node(id, animated, display, wire)
        }
        _ if is_standard_emoji_wire(&wire) => create_composer_standard_emoji_node(id, wire, None, display),
        _ => Key::text(display),
    }]
}

fn create_slash_slot_nodes(state: PersistedSlashSlotState, display: Wide, wire: Wide) -> Vec<Key> {
    let PersistedSlashSlotState { option_name, option_type, required, description, choices, .. } = state;
    let mut slot = SlashSlotNode::new(option_name, option_type, required, choices, description);
    slot.allow_empty = state.allow_empty.unwrap_or(false);
    slot.touched = state.touched;
    slot.set_validity(state.validity);
    slot.validation_error = state.validation_error;
    let mut value = None;
    if state.validity == SlashSlotValidity::Valid {
        value = (!display.is_empty()).then(|| create_slash_slot_value_node(option_type, display.clone(), &wire));
        slot.resolve(Some(wire), display);
    } else if !display.is_empty() {
        value = Some(Key::text(display));
    }
    let slot = create_slash_slot_node(slot);
    if let Some(value) = value {
        slot.append(&[value]);
    }
    vec![create_slash_separator_node(), slot]
}

/// A text as nodes, its lines parted by line breaks.
pub fn push_text_nodes(nodes: &mut Vec<Key>, text: &Wide) {
    for (index, line) in text.split('\n').into_iter().enumerate() {
        if index > 0 {
            nodes.push(Key::line_break());
        }
        if !line.is_empty() {
            nodes.push(Key::text(line));
        }
    }
}

pub fn hydrate_composer_from_draft(display: &Wide, segments: &[MentionSegment], plain_text: bool) {
    ROOT.clear();
    let mut sorted = segments.to_vec();
    sorted.sort_by_key(|segment| segment.start);
    let mut nodes = Vec::new();
    let mut cursor = 0;
    for segment in sorted {
        if !is_valid_composer_segment(display, &segment, cursor) {
            continue;
        }
        push_text_nodes(&mut nodes, &display.slice(cursor, segment.start));
        nodes.extend(create_composer_segment_nodes(&segment, plain_text));
        cursor = segment.end;
    }
    push_text_nodes(&mut nodes, &display.tail(cursor));
    first_paragraph().append(&nodes);
}
