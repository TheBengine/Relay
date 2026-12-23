// SPDX-License-Identifier: AGPL-3.0-or-later

//! Protocol Buffers as far as the preferences need them, byte for byte like protobuf-es writes them.

use base::Str;
use indexmap::IndexMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;
impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid protobuf")
    }
}
pub type Result<T> = std::result::Result<T, Malformed>;

/// Fields that this version does not know, as they came. They do not count when messages are compared.
#[derive(Clone, Debug, Default)]
pub struct Unknown(Vec<u8>);
impl Unknown {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl PartialEq for Unknown {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

pub trait Message: Clone + Default + PartialEq + 'static {
    fn write(&self, to: &mut Writer);
    /// `false`: not a field of this message, nothing was read.
    fn read(&mut self, number: u32, wire: u8, from: &mut Reader<'_>) -> Result<bool>;
    fn unknown(&self) -> &Unknown;
    fn unknown_mut(&mut self) -> &mut Unknown;

    fn to_binary(&self) -> Vec<u8> {
        let mut to = Writer::default();
        self.write(&mut to);
        to.0
    }
    fn from_binary(bytes: &[u8]) -> Result<Self> {
        let mut message = Self::default();
        merge(&mut message, bytes)?;
        Ok(message)
    }
}

fn merge<M: Message>(message: &mut M, bytes: &[u8]) -> Result<()> {
    let mut from = Reader { bytes, at: 0 };
    while from.at < bytes.len() {
        let start = from.at;
        let (number, wire) = from.tag()?;
        if !message.read(number, wire, &mut from)? {
            from.skip(number, wire)?;
            message.unknown_mut().0.extend_from_slice(bytes.get(start..from.at).ok_or(Malformed)?);
        }
    }
    Ok(())
}

pub trait Scalar: Clone + Default {
    const WIRE: u8;
    fn is_zero(&self) -> bool;
    fn put(&self, to: &mut Writer);
    fn take(from: &mut Reader<'_>) -> Result<Self>;
}
macro_rules! varint {
    ($($type:ty: $put:expr, $take:expr;)*) => {$(
        impl Scalar for $type {
            const WIRE: u8 = 0;
            fn is_zero(&self) -> bool {
                *self == Self::default()
            }
            fn put(&self, to: &mut Writer) {
                to.varint(($put)(*self))
            }
            fn take(from: &mut Reader<'_>) -> Result<Self> {
                from.varint().map($take)
            }
        }
    )*};
}
varint! {
    bool: u64::from, |n| n != 0;
    i32: |n| n as i64 as u64, |n| n as i32;
    u32: u64::from, |n| n as u32;
    i64: |n| n as u64, |n| n as i64;
}
impl Scalar for f64 {
    const WIRE: u8 = 1;
    fn is_zero(&self) -> bool {
        self.to_bits() == 0
    }
    fn put(&self, to: &mut Writer) {
        to.0.extend_from_slice(&self.to_le_bytes())
    }
    fn take(from: &mut Reader<'_>) -> Result<Self> {
        from.eight().map(f64::from_le_bytes)
    }
}
impl Scalar for u64 {
    const WIRE: u8 = 1;
    fn is_zero(&self) -> bool {
        *self == 0
    }
    fn put(&self, to: &mut Writer) {
        to.0.extend_from_slice(&self.to_le_bytes())
    }
    fn take(from: &mut Reader<'_>) -> Result<Self> {
        from.eight().map(u64::from_le_bytes)
    }
}
impl Scalar for Str {
    const WIRE: u8 = 2;
    fn is_zero(&self) -> bool {
        self.is_empty()
    }
    fn put(&self, to: &mut Writer) {
        to.bytes(self.as_bytes())
    }
    fn take(from: &mut Reader<'_>) -> Result<Self> {
        Ok(String::from_utf8_lossy(from.bytes()?).into_owned().into())
    }
}

/// An enum keeps numbers that this version has no name for.
macro_rules! open_enum {
    ($name:ty) => {
        impl $crate::synced::proto::Scalar for $name {
            const WIRE: u8 = 0;
            fn is_zero(&self) -> bool {
                self.0 == 0
            }
            fn put(&self, to: &mut $crate::synced::proto::Writer) {
                $crate::synced::proto::Scalar::put(&self.0, to)
            }
            fn take(from: &mut $crate::synced::proto::Reader<'_>) -> $crate::synced::proto::Result<Self> {
                $crate::synced::proto::Scalar::take(from).map(Self)
            }
        }
    };
}
pub(crate) use open_enum;

/// JavaScript lists the keys of an object that are small whole numbers first, by size, then the others as they were added.
fn in_order<V>(map: &IndexMap<Str, V>) -> Vec<(&Str, &V)> {
    let index = |key: &str| key.parse::<u32>().ok().filter(|n| *n != u32::MAX && n.to_string() == key);
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_by_key(|(key, _)| index(key).map_or((1, 0), |n| (0, n)));
    entries
}

#[derive(Default)]
pub struct Writer(Vec<u8>);
impl Writer {
    fn varint(&mut self, mut n: u64) {
        while n > 0x7f {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    fn tag(&mut self, number: u32, wire: u8) {
        self.varint(u64::from(number) << 3 | u64::from(wire))
    }
    fn bytes(&mut self, bytes: &[u8]) {
        self.varint(bytes.len() as u64);
        self.0.extend_from_slice(bytes);
    }
    fn scalar<T: Scalar>(&mut self, number: u32, value: &T) {
        self.tag(number, T::WIRE);
        value.put(self);
    }
    fn nested(&mut self, number: u32, write: impl FnOnce(&mut Writer)) {
        let mut inner = Writer::default();
        write(&mut inner);
        self.tag(number, 2);
        self.bytes(&inner.0);
    }
    pub fn message<M: Message>(&mut self, number: u32, message: Option<&M>) {
        if let Some(message) = message {
            self.nested(number, |to| message.write(to));
        }
    }
    pub fn messages<M: Message>(&mut self, number: u32, list: &[M]) {
        list.iter().for_each(|message| self.message(number, Some(message)))
    }
    pub fn optional<T: Scalar>(&mut self, number: u32, value: &Option<T>) {
        if let Some(value) = value {
            self.scalar(number, value);
        }
    }
    pub fn implicit<T: Scalar>(&mut self, number: u32, value: &T) {
        if !value.is_zero() {
            self.scalar(number, value);
        }
    }
    pub fn list<T: Scalar>(&mut self, number: u32, list: &[T]) {
        if T::WIRE == 2 {
            list.iter().for_each(|value| self.scalar(number, value));
        } else if !list.is_empty() {
            self.nested(number, |to| list.iter().for_each(|value| value.put(to)));
        }
    }
    pub fn map<T: Scalar>(&mut self, number: u32, map: &IndexMap<Str, T>) {
        for (key, value) in in_order(map) {
            self.nested(number, |to| {
                to.scalar(1, key);
                to.scalar(2, value);
            });
        }
    }
    pub fn message_map<M: Message>(&mut self, number: u32, map: &IndexMap<Str, M>) {
        for (key, value) in in_order(map) {
            self.nested(number, |to| {
                to.scalar(1, key);
                to.message(2, Some(value));
            });
        }
    }
    pub fn unknown(&mut self, unknown: &Unknown) {
        self.0.extend_from_slice(&unknown.0)
    }
}

pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }
    pub(super) fn at(&self) -> usize {
        self.at
    }
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(count).ok_or(Malformed)?;
        let taken = self.bytes.get(self.at..end).ok_or(Malformed)?;
        self.at = end;
        Ok(taken)
    }
    fn varint(&mut self) -> Result<u64> {
        let mut n = 0;
        for shift in (0..70).step_by(7) {
            let byte = *self.bytes.get(self.at).ok_or(Malformed)?;
            self.at += 1;
            n |= u64::from(byte & 0x7f).wrapping_shl(shift);
            if byte & 0x80 == 0 {
                return Ok(n);
            }
        }
        Err(Malformed)
    }
    fn eight(&mut self) -> Result<[u8; 8]> {
        self.take(8)?.try_into().map_err(|_| Malformed)
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        let length = self.varint()?;
        self.take(usize::try_from(length).map_err(|_| Malformed)?)
    }
    /// Number and kind of the next field.
    pub(super) fn tag(&mut self) -> Result<(u32, u8)> {
        let tag = self.varint()? as u32;
        let (number, wire) = (tag >> 3, (tag & 7) as u8);
        if number == 0 || wire > 5 {
            return Err(Malformed);
        }
        Ok((number, wire))
    }
    pub(super) fn skip(&mut self, number: u32, wire: u8) -> Result<()> {
        match wire {
            0 => self.varint().map(drop),
            1 => self.take(8).map(drop),
            2 => self.bytes().map(drop),
            3 => loop {
                let (inner, wire) = self.tag()?;
                if wire == 4 {
                    return if inner == number { Ok(()) } else { Err(Malformed) };
                }
                self.skip(inner, wire)?;
            },
            5 => self.take(4).map(drop),
            _ => Err(Malformed),
        }
    }
    pub fn scalar<T: Scalar>(&mut self) -> Result<T> {
        T::take(self)
    }
    /// A message that comes twice is laid over the first.
    pub fn message<M: Message>(&mut self, into: &mut M) -> Result<()> {
        merge(into, self.bytes()?)
    }
    pub fn messages<M: Message>(&mut self, into: &mut Vec<M>) -> Result<()> {
        into.push(M::from_binary(self.bytes()?)?);
        Ok(())
    }
    pub fn list<T: Scalar>(&mut self, wire: u8, into: &mut Vec<T>) -> Result<()> {
        if wire != 2 || T::WIRE == 2 {
            into.push(T::take(self)?);
            return Ok(());
        }
        let mut packed = Reader::new(self.bytes()?);
        while packed.at < packed.bytes.len() {
            into.push(T::take(&mut packed)?);
        }
        Ok(())
    }
    fn entry<V: Default>(&mut self, into: &mut IndexMap<Str, V>, value: impl Fn(&mut Reader<'a>, &mut V) -> Result<()>) -> Result<()> {
        let mut entry = Reader::new(self.bytes()?);
        let (mut key, mut read) = (Str::default(), V::default());
        while entry.at < entry.bytes.len() {
            match entry.tag()? {
                (1, _) => key = entry.scalar()?,
                (2, _) => value(&mut entry, &mut read)?,
                (number, wire) => entry.skip(number, wire)?,
            }
        }
        into.insert(key, read);
        Ok(())
    }
    pub fn map<T: Scalar>(&mut self, into: &mut IndexMap<Str, T>) -> Result<()> {
        self.entry(into, |from, value| from.scalar().map(|read| *value = read))
    }
    pub fn message_map<M: Message>(&mut self, into: &mut IndexMap<Str, M>) -> Result<()> {
        self.entry(into, |from, value| from.message(value))
    }
}

#[cfg(test)]
mod tests {
    use super::super::preferences::*;
    use super::Message;
    use std::collections::HashMap;
    use std::rc::Rc;

    fn examples() -> HashMap<String, Vec<u8>> {
        let read: HashMap<String, String> = serde_json::from_str(include_str!("../../fixtures/preferences.json")).unwrap();
        let bytes = |hex: String| (0..hex.len() / 2).map(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).unwrap()).collect();
        read.into_iter().map(|(name, hex)| (name, bytes(hex))).collect()
    }

    #[test]
    fn writes_what_protobuf_es_writes() {
        for (name, bytes) in examples() {
            let read = SyncedPreferences::from_binary(&bytes).unwrap();
            assert!(read.to_binary() == bytes, "{name}");
        }
    }

    #[test]
    fn missing_differs_from_zero_and_unknown_fields_stay() {
        let examples = examples();
        let made = SyncedPreferences {
            privacy: Some(Rc::new(PrivacyPreferences { disable_stream_previews: true, show_active_now: Some(false), ..Default::default() })),
            ..Default::default()
        };
        assert_eq!(made.to_binary(), examples["privacy"]);
        let empty = SyncedPreferences::from_binary(&examples["present_but_empty"]).unwrap();
        assert_eq!(empty.accessibility.as_ref().unwrap().saturation_factor, Some(0.0));
        assert_eq!(empty.accessibility.as_ref().unwrap().font_size, None);
        let unknown = SyncedPreferences::from_binary(&examples["unknown"]).unwrap();
        assert!(!unknown.unknown.is_empty());
        assert_eq!(unknown.privacy.as_ref().unwrap().show_active_now, None);
        assert!(SyncedPreferences::from_binary(&[0x0a, 5, 1]).is_err());
    }
}
