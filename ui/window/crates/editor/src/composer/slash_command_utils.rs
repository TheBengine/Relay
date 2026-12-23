// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/SlashCommandUtils.ts

use super::autocomplete_trigger_policy::TriggerType;
use crate::core::wide::{is_space, Wide};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutocompleteTrigger {
    pub trigger_type: TriggerType,
    /// Where the pattern begins to match.
    pub index: i32,
    /// `RegExpMatchArray`: the whole match, then its groups.
    pub groups: Vec<Wide>,
    pub matched_text: Wide,
}

fn is_emoji_name_unit(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| byte.is_ascii_alphanumeric() || b"_+~-".contains(&byte))
}

/// What `.` does not match.
fn is_line_end(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

/// `/^\s*\+:([a-z0-9_+~-]*):?$/i`: the name.
fn match_emoji_reaction(value: &Wide) -> Option<Wide> {
    let rest = value.trim_start();
    let name = rest.starts_with("+:").then(|| rest.tail(2))?;
    let name = if name.ends_with(":") { name.head(name.len() - 1) } else { name };
    name.units().iter().copied().all(is_emoji_name_unit).then_some(name)
}

/// `/(^|\s)<sign>(\S*)$/`: where it begins, what stands before the sign, and what behind.
fn match_word(text: &Wide, sign: &str) -> Option<(i32, Wide, Wide)> {
    let start = text.len() - text.units().iter().rev().take_while(|unit| !is_space(**unit)).count() as i32;
    let word = text.tail(start);
    word.starts_with(sign).then(|| ((start - 1).max(0), text.slice(start - 1, start), word.tail(1)))
}

/// `/(^\s*)\/(<name>|...)/`: the space before, the name, and what follows it.
fn match_command<'a>(text: &Wide, names: &[&'a str]) -> Option<(Wide, &'a str, Wide)> {
    let rest = text.trim_start();
    let command = rest.starts_with("/").then(|| rest.tail(1))?;
    let name = names.iter().find(|name| command.starts_with(name))?;
    Some((text.head(text.len() - rest.len()), name, command.tail(name.len() as i32)))
}

/// `\s+<sign>(\S*)$` behind a command.
fn match_argument(rest: &Wide, sign: &str) -> Option<Wide> {
    let argument = rest.trim_start();
    if argument.len() == rest.len() || !argument.starts_with(sign) {
        return None;
    }
    let argument = argument.tail(sign.len() as i32);
    (!argument.units().iter().copied().any(is_space)).then_some(argument)
}

/// `\s*(.*)$` behind a command.
fn match_search(rest: &Wide) -> Option<Wide> {
    let query = rest.trim_start();
    (!query.units().iter().copied().any(is_line_end)).then_some(query)
}

pub fn is_emoji_reaction_shorthand(value: &Wide) -> bool {
    match_emoji_reaction(value).is_some()
}

pub fn detect_autocomplete_trigger(text_up_to_cursor: &Wide) -> Option<AutocompleteTrigger> {
    let text = text_up_to_cursor;
    let found = |trigger_type, index: i32, groups: Vec<Wide>, matched_text: Wide| {
        let groups = std::iter::once(text.tail(index)).chain(groups).collect();
        Some(AutocompleteTrigger { trigger_type, index, groups, matched_text })
    };
    if let Some(name) = match_emoji_reaction(text) {
        return found(TriggerType::EmojiReaction, 0, vec![name.clone()], name);
    }
    if let Some((before, name, rest)) = match_command(text, &["kick", "ban", "msg", "saved"]) {
        if let Some(query) = match_argument(&rest, "@") {
            return found(TriggerType::CommandArgMention, 0, vec![before, name.into(), query.clone()], query);
        }
    }
    if let Some((before, name, rest)) = match_command(text, &["kick", "ban", "msg"]) {
        if let Some(argument) = match_argument(&rest, "") {
            return found(TriggerType::CommandArg, 0, vec![before, name.into(), argument.clone()], argument);
        }
    }
    if let Some((index, before, query)) = match_word(text, "@") {
        return found(TriggerType::Mention, index, vec![before, query.clone()], query);
    }
    if let Some((index, before, query)) = match_word(text, "#") {
        return found(TriggerType::Channel, index, vec![before, query.clone()], query);
    }
    if let Some((index, before, query)) = match_word(text, ":") {
        if query.len() >= 2 && query.units().iter().copied().all(is_emoji_name_unit) {
            return found(TriggerType::Emoji, index, vec![before, query.clone()], query);
        }
    }
    if let Some((before, _, rest)) = match_command(text, &["saved"]) {
        if let Some(query) = match_search(&rest) {
            return found(TriggerType::Meme, 0, vec![before, query.clone()], query);
        }
    }
    if let Some((before, name, rest)) = match_command(text, &["gif", "klipy"]) {
        if let Some(query) = match_search(&rest) {
            return found(TriggerType::Gif, 0, vec![before, name.into(), query.clone()], query);
        }
    }
    if let Some((before, _, rest)) = match_command(text, &["sticker"]) {
        if let Some(query) = match_search(&rest) {
            return found(TriggerType::Sticker, 0, vec![before, query.clone()], query);
        }
    }
    let (before, _, name) = match_command(text, &[""])?;
    if name.units().iter().copied().any(is_space) {
        return None;
    }
    found(TriggerType::Command, 0, vec![before, name.clone()], name)
}
