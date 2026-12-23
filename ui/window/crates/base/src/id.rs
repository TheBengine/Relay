// SPDX-License-Identifier: AGPL-3.0-or-later
// With packages/snowflake/src/SnowflakeUtils.ts

use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// A snowflake: the number behind the texts that the source passes around, so
/// ids are compared, sorted and copied as numbers. Newer things have higher ids.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Id(pub u64);

/// Snowflakes stay far below this; above it are the names used in places of an id.
const NAMES: u64 = u64::MAX - 16;

/// 1 January 2015, in milliseconds.
pub const EPOCH: u64 = 1_420_070_400_000;
const TIMESTAMP_SHIFT: u32 = 22;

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

    /// When it was made, in milliseconds since 1970.
    pub fn timestamp(self) -> f64 {
        ((self.0 >> TIMESTAMP_SHIFT) + EPOCH) as f64
    }

    /// The lowest id of that millisecond; 0 before the epoch.
    pub fn at(timestamp: f64) -> Id {
        Id(((timestamp as u64).saturating_sub(EPOCH)) << TIMESTAMP_SHIFT)
    }

    /// The lowest id of the millisecond before this one was made.
    pub fn previous_millisecond(self) -> Id {
        Self::at(self.timestamp() - 1.0)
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
impl std::str::FromStr for Id {
    type Err = ();
    fn from_str(text: &str) -> Result<Self, ()> {
        Self::parse(text).ok_or(())
    }
}

/// As a text, as in the source: JavaScript's numbers cannot hold an id.
impl Serialize for Id {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Read;
        impl Visitor<'_> for Read {
            type Value = Id;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an id")
            }
            fn visit_str<E: Error>(self, text: &str) -> Result<Id, E> {
                Id::parse(text).ok_or_else(|| E::invalid_value(serde::de::Unexpected::Str(text), &self))
            }
            fn visit_u64<E: Error>(self, id: u64) -> Result<Id, E> {
                Ok(Id(id))
            }
        }
        from.deserialize_any(Read)
    }
}

/// A `u64` that may come as a number or as a decimal text.
pub(crate) fn number_or_text<'de, D: Deserializer<'de>>(from: D, what: &'static str) -> Result<u64, D::Error> {
    struct Read(&'static str);
    impl Visitor<'_> for Read {
        type Value = u64;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
        fn visit_str<E: Error>(self, text: &str) -> Result<u64, E> {
            text.parse().map_err(|_| E::invalid_value(serde::de::Unexpected::Str(text), &self))
        }
        fn visit_u64<E: Error>(self, number: u64) -> Result<u64, E> {
            Ok(number)
        }
    }
    from.deserialize_any(Read(what))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes() {
        for text in ["1", "1523948712345678901", "@me", "@favorites"] {
            assert_eq!(Id::parse(text).unwrap().to_string(), text);
            let json = format!("\"{text}\"");
            assert_eq!(serde_json::to_string(&serde_json::from_str::<Id>(&json).unwrap()).unwrap(), json);
        }
        for text in ["", "+1", " 1", "1a", "@you", "18446744073709551615", "99999999999999999999"] {
            assert_eq!(Id::parse(text), None, "{text}");
            assert!(serde_json::from_str::<Id>(&format!("\"{text}\"")).is_err());
        }
    }

    #[test]
    fn time() {
        let id = Id(1523948712345678901);
        assert_eq!(id.timestamp(), ((1523948712345678901u64 >> 22) + 1420070400000) as f64);
        assert_eq!(Id::at(id.timestamp()).timestamp(), id.timestamp());
        assert!(id.previous_millisecond() < id && Id::at(5.0) == Id(0));
        assert_eq!(id.previous_millisecond().timestamp(), id.timestamp() - 1.0);
    }

    #[test]
    fn as_a_key() {
        let map: std::collections::HashMap<Id, u8> = serde_json::from_str(r#"{"12":1}"#).unwrap();
        assert_eq!(map[&Id(12)], 1);
        assert_eq!(serde_json::to_string(&map).unwrap(), r#"{"12":1}"#);
    }
}
