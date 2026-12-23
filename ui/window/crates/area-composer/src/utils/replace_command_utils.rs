// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ReplaceCommandUtils.ts

/// `s/old/new`, or `s/old/new/g` for every place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaceCommand {
    pub source: String,
    pub replacement: String,
    pub global: bool,
}

/// `/^s\/(.+?)\/(.*?)(?:\/(g)?)?$/`, without line breaks at the end; `.` is no line break.
pub fn parse_replace_command(content: &str) -> Option<ReplaceCommand> {
    let content = content.trim_start().trim_end_matches(['\r', '\n']);
    let rest = content.strip_prefix("s/")?;
    if rest.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    // The first sign belongs to what is looked for, even a slash.
    let first = rest.chars().next()?.len_utf8();
    let slash = first + rest.get(first..)?.find('/')?;
    let (source, rest) = (rest.get(..slash)?, rest.get(slash + 1..)?);
    let (replacement, global) = match rest.strip_suffix("/g") {
        Some(replacement) => (replacement, true),
        None => (rest.strip_suffix('/').unwrap_or(rest), false),
    };
    Some(ReplaceCommand { source: source.into(), replacement: replacement.into(), global })
}

pub fn execute_replace_command(text: &str, command: &ReplaceCommand) -> String {
    text.replacen(&command.source, &command.replacement, if command.global { usize::MAX } else { 1 })
}

pub fn is_replace_command(content: &str) -> bool {
    parse_replace_command(content).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_replaces() {
        let run = |text: &str, command: &str| parse_replace_command(command).map(|command| execute_replace_command(text, &command));
        assert_eq!(run("a b a", "s/a/c").as_deref(), Some("c b a"));
        assert_eq!(run("a b a", " s/a/c/\n").as_deref(), Some("c b a"));
        assert_eq!(run("a b a", "s/a/$&/g").as_deref(), Some("$& b $&"));
        assert_eq!(run("a b a", "s/a/").as_deref(), Some(" b a"));
        assert_eq!(run("a/b", "s///x").as_deref(), Some("axb"));
        assert_eq!(run("a b a", "s/ /x/y/").as_deref(), Some("ax/yb a"));
        for no in ["s/a", "s//", "s/", "x/a/b", "s/a\nb/c"] {
            assert_eq!(parse_replace_command(no), None, "{no}");
        }
    }
}
