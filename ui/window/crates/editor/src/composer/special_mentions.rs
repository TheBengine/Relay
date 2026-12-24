// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/specialMentions.ts

use super::autocomplete_trigger_policy::{is_autocomplete_trigger_allowed, TriggerType};
use super::composer_insert_payload::ComposerInsertPayload;
use super::markdown_spans::{analyze_composer_markdown, is_inside_markdown_code, DEFAULT_COMPOSER_MARKDOWN_FLAGS};
use super::parser::{MentionKind, Node};
use super::textarea_segment_manager::MentionSegmentType;
use crate::core::wide::Wide;

named! {
    /// `parse` is `isSpecialMentionKind`.
    pub enum SpecialMentionKind {
        Everyone = "@everyone",
        Here = "@here",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypedSpecialMention {
    pub start: i32,
    pub end: i32,
    pub kind: SpecialMentionKind,
}

/// What is asked of the channel: `guildId != null` and `isGroupDM()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecialMentionChannel {
    pub in_guild: bool,
    pub is_group_dm: bool,
}

pub fn create_special_mention_payload(kind: SpecialMentionKind) -> ComposerInsertPayload {
    ComposerInsertPayload::Mention {
        mention_type: MentionSegmentType::Special,
        id: kind.as_str().into(),
        display: kind.as_str().into(),
        wire: kind.as_str().into(),
    }
}

pub fn are_special_mentions_allowed(
    channel: Option<SpecialMentionChannel>,
    allow_special_mentions: Option<bool>,
    allowed_triggers: Option<&[TriggerType]>,
    can_mention_everyone: bool,
) -> bool {
    let Some(channel) = channel else { return false };
    if allow_special_mentions == Some(false) || !is_autocomplete_trigger_allowed(TriggerType::Mention, allowed_triggers)
    {
        return false;
    }
    if channel.in_guild {
        can_mention_everyone
    } else {
        channel.is_group_dm
    }
}

pub fn has_open_code_before(text: &Wide, index: i32) -> bool {
    is_inside_markdown_code(&text.head(index), index, index, DEFAULT_COMPOSER_MARKDOWN_FLAGS)
}

fn special_mention_kind(node: &Node) -> Option<SpecialMentionKind> {
    match node {
        Node::Mention { kind: MentionKind::Everyone, .. } => Some(SpecialMentionKind::Everyone),
        Node::Mention { kind: MentionKind::Here, .. } => Some(SpecialMentionKind::Here),
        _ => None,
    }
}

pub fn find_typed_special_mentions(text: &Wide, caret: Option<i32>) -> Vec<TypedSpecialMention> {
    if !text.has("@") {
        return Vec::new();
    }
    let analysis = analyze_composer_markdown(text, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
    let mentions = analysis.tokens.iter().filter_map(|token| {
        let kind = special_mention_kind(&token.node)?;
        let (start, end) = (token.start, token.end);
        let is_typed = Some(end) != caret
            && text.slice(start, end) == kind.as_str()
            && !is_inside_markdown_code(text, start, end, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
        is_typed.then_some(TypedSpecialMention { start, end, kind })
    });
    mentions.collect()
}
