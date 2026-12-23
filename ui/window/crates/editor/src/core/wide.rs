// SPDX-License-Identifier: AGPL-3.0-or-later

//! Text as JavaScript and the browser see it: UTF-16. Every offset of the
//! editor (DOM, selection, spans of the markdown parser) counts these units.

use std::fmt;
use std::rc::Rc;

/// `\s`, and what `trim()` takes away.
pub fn is_space(unit: u16) -> bool {
    matches!(unit, 9..=13 | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

/// Immutable UTF-16 text, cheap to clone. No method panics: offsets are cut to the text.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Wide(Rc<[u16]>);

impl Default for Wide {
    fn default() -> Self {
        Self(Rc::from([]))
    }
}

impl Wide {
    pub fn units(&self) -> &[u16] {
        &self.0
    }
    pub fn len(&self) -> i32 {
        self.0.len() as i32
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// `text[at]`/`charCodeAt`.
    pub fn at(&self, at: i32) -> Option<u16> {
        usize::try_from(at).ok().and_then(|at| self.0.get(at).copied())
    }
    /// `substring(start, end)` with `start <= end`: outside of the text is nothing. Does not count
    /// negative numbers from the end, as `slice` does.
    pub fn slice(&self, start: i32, end: i32) -> Wide {
        let end = end.clamp(0, self.len());
        let start = start.clamp(0, end);
        if start == 0 && end == self.len() {
            return self.clone();
        }
        Self(Rc::from(&self.0[start as usize..end as usize]))
    }
    pub fn tail(&self, start: i32) -> Wide {
        self.slice(start, self.len())
    }
    pub fn head(&self, end: i32) -> Wide {
        self.slice(0, end)
    }
    /// The text with `remove` units at `at` replaced.
    pub fn splice(&self, at: i32, remove: i32, insert: &Wide) -> Wide {
        let at = at.clamp(0, self.len());
        let end = at.saturating_add(remove.max(0)).min(self.len());
        self.0[..at as usize].iter().chain(insert.0.iter()).chain(&self.0[end as usize..]).copied().collect()
    }
    pub fn concat(&self, other: &Wide) -> Wide {
        self.0.iter().chain(other.0.iter()).copied().collect()
    }
    /// `indexOf(needle, from)`.
    pub fn find(&self, needle: &str, from: i32) -> Option<i32> {
        let needle: Vec<u16> = needle.encode_utf16().collect();
        (from.max(0)..=self.len() - needle.len() as i32).find(|at| self.0[*at as usize..].starts_with(&needle))
    }
    /// `lastIndexOf(needle, from)`: the last place at or before `from`.
    pub fn rfind(&self, needle: &str, from: i32) -> Option<i32> {
        let needle: Vec<u16> = needle.encode_utf16().collect();
        (0..=from.max(0).min(self.len() - needle.len() as i32))
            .rev()
            .find(|at| self.0[*at as usize..].starts_with(&needle))
    }
    pub fn has(&self, needle: &str) -> bool {
        self.find(needle, 0).is_some()
    }
    pub fn starts_with(&self, start: &str) -> bool {
        let mut units = self.0.iter().copied();
        start.encode_utf16().all(|unit| units.next() == Some(unit))
    }
    pub fn ends_with(&self, end: &str) -> bool {
        let end: Vec<u16> = end.encode_utf16().collect();
        self.0.ends_with(&end)
    }
    /// `split(separator)` with one unit.
    pub fn split(&self, separator: char) -> Vec<Wide> {
        self.0.split(|unit| u32::from(*unit) == separator as u32).map(Wide::from_units).collect()
    }
    /// `text.replace(from, to)` for every place.
    pub fn replace_all(&self, from: &str, to: &str) -> Wide {
        Wide::from(self.to_string().replace(from, to))
    }
    /// `trimStart()`.
    pub fn trim_start(&self) -> Wide {
        self.tail(self.0.iter().take_while(|unit| is_space(**unit)).count() as i32)
    }
    /// `trim()`.
    pub fn trim(&self) -> Wide {
        self.head(self.len() - self.0.iter().rev().take_while(|unit| is_space(**unit)).count() as i32).trim_start()
    }
    pub fn js(&self) -> js_sys::JsString {
        if self.len() < 64 && self.units().iter().all(|unit| *unit < 0x80) {
            return self.text().into();
        }
        super::dom::from_units(self.units())
    }
    pub fn from_js(text: &js_sys::JsString) -> Wide {
        Wide::from_units(&super::dom::units(text))
    }
    pub fn from_units(units: &[u16]) -> Wide {
        Self(Rc::from(units))
    }
    /// Half of a pair of surrogates becomes U+FFFD.
    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.0)
    }
}

impl From<&str> for Wide {
    fn from(text: &str) -> Self {
        text.encode_utf16().collect()
    }
}
impl From<String> for Wide {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}
impl From<char> for Wide {
    fn from(text: char) -> Self {
        Self::from(text.encode_utf8(&mut [0; 4]) as &str)
    }
}
impl FromIterator<u16> for Wide {
    fn from_iter<I: IntoIterator<Item = u16>>(units: I) -> Self {
        Self(units.into_iter().collect())
    }
}
impl PartialEq<str> for Wide {
    fn eq(&self, other: &str) -> bool {
        self.0.iter().copied().eq(other.encode_utf16())
    }
}
impl PartialEq<&str> for Wide {
    fn eq(&self, other: &&str) -> bool {
        *self == **other
    }
}
impl fmt::Display for Wide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        char::decode_utf16(self.0.iter().copied())
            .try_for_each(|c| fmt::Write::write_char(f, c.unwrap_or(char::REPLACEMENT_CHARACTER)))
    }
}
impl fmt::Debug for Wide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string())
    }
}

/// Puts pieces together without copying each time.
#[derive(Default)]
pub struct WideBuf(Vec<u16>);
impl WideBuf {
    pub fn push(&mut self, text: &Wide) {
        self.0.extend_from_slice(text.units());
    }
    pub fn push_str(&mut self, text: &str) {
        self.0.extend(text.encode_utf16());
    }
    pub fn len(&self) -> i32 {
        self.0.len() as i32
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn ends_with(&self, end: char) -> bool {
        self.0.last().is_some_and(|unit| u32::from(*unit) == end as u32)
    }
    pub fn done(self) -> Wide {
        Wide(self.0.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_cuts_utf16() {
        let text = Wide::from("a😀b");
        assert_eq!((text.len(), text.slice(1, 3), text.tail(3), text.head(99)), (4, "😀".into(), "b".into(), text.clone()));
        assert_eq!(text.slice(3, 1), "");
        assert_eq!(text.slice(0, 2).to_string(), "a\u{FFFD}");
        assert_eq!(text.splice(1, 2, &"xy".into()), "axyb");
        assert_eq!(text.splice(4, 9, &"!".into()), "a😀b!");
    }

    #[test]
    fn trims_what_javascript_trims() {
        let text = Wide::from("\u{feff}\n a b\u{3000}\u{85}\t");
        assert_eq!((text.trim_start(), text.trim()), ("a b\u{3000}\u{85}\t".into(), "a b\u{3000}\u{85}".into()));
        assert_eq!((Wide::from(" \n").trim(), Wide::default().trim()), (Wide::default(), Wide::default()));
    }

    #[test]
    fn finds_as_javascript_does() {
        let text = Wide::from("a\nb\nc");
        assert_eq!((text.find("\n", 2), text.find("\n", 4), text.find("", 5)), (Some(3), None, Some(5)));
        assert_eq!((text.rfind("\n", 2), text.rfind("\n", 0), text.rfind("\n", 99)), (Some(1), None, Some(3)));
        assert_eq!(text.split('\n'), ["a", "b", "c"]);
        assert!(text.starts_with("a\n") && text.ends_with("\nc") && !Wide::from("a").starts_with("ab"));
        assert_eq!(Wide::from("ab").find("abc", 0), None);
    }
}
