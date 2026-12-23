// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt;

/// A snowflake: the number behind the texts that the source passes around, so
/// ids are compared, sorted and copied as numbers. Newer things have higher ids.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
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
impl serde::Serialize for Id {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}
/// A text or a number.
impl<'de> serde::Deserialize<'de> for Id {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Read;
        impl serde::de::Visitor<'_> for Read {
            type Value = Id;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an id")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Id, E> {
                Id::parse(text)
                    .ok_or_else(|| E::invalid_value(serde::de::Unexpected::Str(text), &self))
            }
            fn visit_u64<E>(self, id: u64) -> Result<Id, E> {
                Ok(Id(id))
            }
        }
        from.deserialize_any(Read)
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
        for text in [
            "",
            "+1",
            " 1",
            "1a",
            "@you",
            "18446744073709551615",
            "99999999999999999999",
        ] {
            assert_eq!(Id::parse(text), None, "{text}");
        }
    }
}
