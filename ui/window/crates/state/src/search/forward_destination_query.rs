// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/shared/ForwardDestinationQuery.ts

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ForwardResultType {
    User,
    TextChannel,
    VoiceChannel,
    GroupDm,
}

const ALL: &[ForwardResultType] =
    &[ForwardResultType::User, ForwardResultType::TextChannel, ForwardResultType::VoiceChannel, ForwardResultType::GroupDm];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForwardDestinationQuery {
    pub mode: Option<ForwardResultType>,
    pub query: String,
    pub kinds: &'static [ForwardResultType],
}

/// `@` asks for people, `#` for text channels, `!` for voice channels, `@@` for everything.
pub fn parse_forward_destination_query(text: &str) -> ForwardDestinationQuery {
    use ForwardResultType::*;
    if let Some(query) = text.strip_prefix("@@") {
        return ForwardDestinationQuery { mode: None, query: query.into(), kinds: ALL };
    }
    // `/^@|#|!|\*|\$/`: only the `@` has to stand first.
    let sign = text.char_indices().find(|(at, c)| (*at == 0 && *c == '@') || matches!(c, '#' | '!' | '*' | '$'));
    let mut query = text.to_string();
    if let Some((at, _)) = sign {
        query.remove(at);
    }
    let (mode, kinds): (_, &'static [_]) = match text.chars().next() {
        Some('@') => (Some(User), &[User]),
        Some('#') => (Some(TextChannel), &[TextChannel]),
        Some('!') => (Some(VoiceChannel), &[VoiceChannel]),
        _ => (None, ALL),
    };
    ForwardDestinationQuery { mode, query, kinds }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_choose_what_is_searched() {
        let parsed = parse_forward_destination_query("#general");
        assert_eq!((parsed.mode, parsed.query.as_str()), (Some(ForwardResultType::TextChannel), "general"));
        assert_eq!(parse_forward_destination_query("@@sam").kinds, ALL);
        assert_eq!(parse_forward_destination_query("a#b#").query, "ab#");
        assert_eq!(parse_forward_destination_query("a@b").query, "a@b");
    }
}
