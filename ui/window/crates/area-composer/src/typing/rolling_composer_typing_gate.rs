// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/typing/rolling/RollingComposerTypingGate.ts

use crate::utils::replace_command_utils::is_replace_command;
use editor::composer::slash_command_utils::is_emoji_reaction_shorthand;
use editor::core::wide::Wide;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerTyping {
    Start,
    Stop,
    Nothing,
}

/// `/^\+(?!\w+):?(?!:)(\w+)?:?$/`
fn is_reaction_shorthand(value: &str) -> bool {
    let is_word = |text: &str| text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let Some(rest) = value.strip_prefix('+') else { return false };
    if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    let Some(name) = rest.strip_prefix(':') else { return rest.is_empty() };
    !name.starts_with(':') && is_word(name.strip_suffix(':').unwrap_or(name))
}

pub fn decide_composer_typing(previous_value: Option<&str>, value: &str, enabled: bool) -> ComposerTyping {
    if !enabled || previous_value.is_none_or(|previous| previous == value) {
        return ComposerTyping::Nothing;
    }
    let content = value.trim();
    if content.is_empty() {
        return ComposerTyping::Stop;
    }
    if is_reaction_shorthand(value)
        || is_emoji_reaction_shorthand(&Wide::from(value))
        || value.starts_with('/')
        || is_replace_command(content)
    {
        return ComposerTyping::Nothing;
    }
    ComposerTyping::Start
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_told_and_commands_are_not() {
        let decide = |value| decide_composer_typing(Some("before"), value, true);
        assert_eq!(decide("hello"), ComposerTyping::Start);
        assert_eq!(decide("  "), ComposerTyping::Stop);
        for quiet in ["/me", "s/a/b", "+", "+:", "+:smile", "+:smile:", "before"] {
            assert_eq!(decide(quiet), ComposerTyping::Nothing, "{quiet}");
        }
        assert_eq!(decide("+1"), ComposerTyping::Start);
        assert_eq!(decide_composer_typing(None, "hello", true), ComposerTyping::Nothing);
        assert_eq!(decide_composer_typing(Some(""), "hello", false), ComposerTyping::Nothing);
    }
}
