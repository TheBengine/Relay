// SPDX-License-Identifier: AGPL-3.0-or-later

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A key of a JSON object that may be missing, `null` or there. The source tells
/// the three apart: a missing key in an update leaves the old value alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Field<T> {
    #[default]
    Absent,
    Null,
    Is(T),
}

impl<T> Field<T> {
    /// `key in object`.
    pub fn is_present(&self) -> bool {
        !matches!(self, Field::Absent)
    }
    pub fn is_absent(&self) -> bool {
        matches!(self, Field::Absent)
    }

    /// `object.key ?? null`: missing and `null` are the same.
    pub fn value(&self) -> Option<&T> {
        match self {
            Field::Is(value) => Some(value),
            _ => None,
        }
    }
    pub fn cloned(&self) -> Option<T>
    where
        T: Clone,
    {
        self.value().cloned()
    }

    /// `object.key ?? other`.
    pub fn or(&self, other: T) -> T
    where
        T: Clone,
    {
        self.value().cloned().unwrap_or(other)
    }

    /// `object.key !== undefined ? object.key : old`: `null` clears.
    pub fn over(&self, old: Option<T>) -> Option<T>
    where
        T: Clone,
    {
        match self {
            Field::Absent => old,
            Field::Null => None,
            Field::Is(value) => Some(value.clone()),
        }
    }

    /// As it stands in a record that keeps "never heard of" apart from "none".
    pub fn known(&self) -> Option<Option<T>>
    where
        T: Clone,
    {
        match self {
            Field::Absent => None,
            Field::Null => Some(None),
            Field::Is(value) => Some(Some(value.clone())),
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Field<U> {
        match self {
            Field::Absent => Field::Absent,
            Field::Null => Field::Null,
            Field::Is(value) => Field::Is(f(value)),
        }
    }
}

/// `None` becomes `null`.
impl<T> From<Option<T>> for Field<T> {
    fn from(value: Option<T>) -> Self {
        value.map_or(Field::Null, Field::Is)
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Option::deserialize(from).map(Self::from)
    }
}
impl<T: Serialize> Serialize for Field<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.value().serialize(to)
    }
}
