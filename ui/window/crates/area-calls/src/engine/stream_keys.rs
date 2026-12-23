// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/StreamKeys.ts

use base::{Id, Str};

#[derive(Clone, PartialEq, Debug)]
pub struct ParsedStreamKey {
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub connection: Str,
}

/// `VoiceStreamWatchState.normalizeStreamGuildId`
pub fn normalize_stream_guild(guild: Option<Id>) -> Option<Id> {
    guild.filter(|guild| *guild != Id::ME)
}

pub fn get_stream_key(guild: Option<Id>, channel: Option<Id>, connection: &str) -> Str {
    match (normalize_stream_guild(guild), channel) {
        (Some(guild), Some(channel)) => format!("{guild}:{channel}:{connection}").into(),
        (None, Some(channel)) => format!("dm:{channel}:{connection}").into(),
        (_, None) => format!("stream:{connection}").into(),
    }
}

pub fn parse_stream_key(key: &str) -> Option<ParsedStreamKey> {
    let parts: Vec<&str> = key.split(':').collect();
    let connection = |text: &str| Str::from(text.to_owned());
    match *parts.as_slice() {
        ["stream", id] => Some(ParsedStreamKey { guild: None, channel: None, connection: connection(id) }),
        ["dm" | "@me", channel, id] => Some(ParsedStreamKey { guild: None, channel: channel.parse().ok(), connection: connection(id) }),
        [guild, channel, id] => Some(ParsedStreamKey { guild: guild.parse().ok(), channel: channel.parse().ok(), connection: connection(id) }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let (guild, channel) = (Id::from(5), Id::from(7));
        assert_eq!(&*get_stream_key(Some(guild), Some(channel), "c"), "5:7:c");
        assert_eq!(&*get_stream_key(Some(Id::ME), Some(channel), "c"), "dm:7:c");
        assert_eq!(&*get_stream_key(None, None, "c"), "stream:c");
        assert_eq!(parse_stream_key("5:7:c"), Some(ParsedStreamKey { guild: Some(guild), channel: Some(channel), connection: "c".into() }));
        assert_eq!(parse_stream_key("dm:7:c"), Some(ParsedStreamKey { guild: None, channel: Some(channel), connection: "c".into() }));
        assert_eq!(parse_stream_key("7"), None);
    }
}
