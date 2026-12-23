// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt;

/// A snowflake: the number behind the texts that the source passes around, so
/// ids are compared, sorted and copied as numbers. Newer things have higher ids.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub u64);

/// Snowflakes stay far below this; above it are the names used in places of an id.
const NAMES: u64 = u64::MAX - 16;

impl Id {
    /// `@me`: the home of friends and direct messages, where a community id is expected.
    pub const ME: Id = Id(NAMES + 1);
    /// `@favorites`.
    pub const FAVORITES: Id = Id(NAMES + 2);

    pub fn parse(text: &str) -> Option<Id> {
        match text {
            "@me" => Some(Self::ME),
            "@favorites" => Some(Self::FAVORITES),
            _ if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) => None,
            _ => text.parse().ok().filter(|id| *id < NAMES).map(Id),
        }
    }

    /// A number, not one of the names.
    pub fn is_snowflake(self) -> bool {
        self.0 < NAMES
    }
}
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::ME => f.pad("@me"),
            Self::FAVORITES => f.pad("@favorites"),
            Self(id) => fmt::Display::fmt(&id, f),
        }
    }
}
impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes() {
        for text in ["1", "1523948712345678901", "@me", "@favorites"] {
            assert_eq!(Id::parse(text).unwrap().to_string(), text);
        }
        for text in ["", "+1", " 1", "1a", "@you", "18446744073709551615", "99999999999999999999"] {
            assert_eq!(Id::parse(text), None, "{text}");
        }
    }
}
