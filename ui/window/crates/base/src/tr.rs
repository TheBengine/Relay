// SPDX-License-Identifier: AGPL-3.0-or-later

//! Texts with values in them, written as in the source (ICU MessageFormat).
//! The window is English, so the English text stands where it is shown.

use crate::numbers;
use std::borrow::Cow;
use view::Str;

/// A text, checked while compiling: every `{name}` needs its value and every value its place.
///
/// ```ignore
/// tr!("Community owner");
/// tr!("{count, plural, one {# member} other {# members}}", count = n);
/// tr!("{name} is typing", name);          // short for name = name
/// tr!(base::texts::HOURS_DURATION_PLURAL, hours = n);
/// ```
#[macro_export]
macro_rules! tr {
    ($text:expr $(,)?) => {{
        const TEXT: &str = $text;
        const PLAIN: bool = $crate::tr::check(TEXT, &[]);
        if PLAIN { $crate::Str::Static(TEXT) } else { $crate::tr::format(TEXT, &[]) }
    }};
    ($text:expr, $($name:ident $(= $value:expr)?),+ $(,)?) => {{
        const TEXT: &str = $text;
        const _: bool = $crate::tr::check(TEXT, &[$(stringify!($name)),+]);
        $crate::tr::format(TEXT, &[$((stringify!($name), $crate::tr::Arg::from($crate::__tr_value!($name $(= $value)?)))),+])
    }};
}
#[doc(hidden)]
#[macro_export]
macro_rules! __tr_value {
    ($name:ident = $value:expr) => { $value };
    ($name:ident) => { $name };
}

#[derive(Clone, Debug)]
pub enum Arg<'a> {
    Text(Cow<'a, str>),
    Number(f64),
}
macro_rules! numbers {
    ($($ty:ty)*) => {$(
        impl From<$ty> for Arg<'_> { fn from(value: $ty) -> Self { Arg::Number(value as f64) } }
        impl From<&$ty> for Arg<'_> { fn from(value: &$ty) -> Self { Arg::Number(*value as f64) } }
    )*};
}
numbers!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize f32 f64);
impl<'a> From<&'a str> for Arg<'a> {
    fn from(text: &'a str) -> Self {
        Arg::Text(text.into())
    }
}
impl From<String> for Arg<'_> {
    fn from(text: String) -> Self {
        Arg::Text(text.into())
    }
}
impl<'a> From<&'a String> for Arg<'a> {
    fn from(text: &'a String) -> Self {
        Arg::Text(text.into())
    }
}
impl From<Str> for Arg<'_> {
    fn from(text: Str) -> Self {
        match text {
            Str::Static(text) => Arg::Text(text.into()),
            Str::Shared(text) => Arg::Text(text.to_string().into()),
        }
    }
}
impl<'a> From<&'a Str> for Arg<'a> {
    fn from(text: &'a Str) -> Self {
        Arg::Text(text.as_str().into())
    }
}

/// [`tr!`] for a text that is chosen while the window runs. What does not fit is shown as it is.
pub fn format(text: &str, args: &[(&str, Arg)]) -> Str {
    let mut out = String::with_capacity(text.len() + 16);
    Reader { text, at: 0, args }.message(Some(&mut out), None);
    out.into()
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    args: &'a [(&'a str, Arg<'a>)],
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn skip_spaces(&mut self) {
        self.at = self.text.len() - self.rest().trim_start().len();
    }

    /// Up to one of these, without spaces around it; stands behind it then and answers which.
    fn until(&mut self, ends: &[char]) -> (&'a str, char) {
        let rest = self.rest();
        let end = rest.find(ends).unwrap_or(rest.len());
        let found = rest[end..].chars().next();
        self.at += end + found.map_or(0, char::len_utf8);
        (rest[..end].trim(), found.unwrap_or('}'))
    }

    /// Up to the end or the `}` that closes it. `None` for a branch that is not taken.
    fn message(&mut self, mut out: Option<&mut String>, count: Option<f64>) {
        while let Some(c) = self.rest().chars().next() {
            self.at += c.len_utf8();
            let mut write = |c| {
                if let Some(out) = &mut out {
                    out.push(c)
                }
            };
            match (c, count) {
                ('\'', _) => match self.rest().as_bytes().first() {
                    Some(b'\'') => {
                        self.at += 1;
                        write('\'');
                    }
                    Some(b'{' | b'}') => {
                        let rest = self.rest();
                        let end = rest.find('\'').unwrap_or(rest.len());
                        rest[..end].chars().for_each(write);
                        self.at = (self.at + end + 1).min(self.text.len());
                    }
                    _ => write('\''),
                },
                ('{', _) => self.place(out.as_deref_mut()),
                ('}', _) => return,
                ('#', Some(count)) => numbers::number(count).chars().for_each(write),
                _ => write(c),
            }
        }
    }

    /// Behind the `{` of a place.
    fn place(&mut self, out: Option<&mut String>) {
        let (name, end) = self.until(&[',', '}']);
        let value = self.args.iter().find(|(given, _)| *given == name).map(|(_, value)| value);
        if end == '}' {
            if let Some(out) = out {
                match value {
                    Some(Arg::Text(text)) => out.push_str(text),
                    Some(Arg::Number(number)) => out.push_str(&numbers::plain(*number)),
                    None => out.push_str(&format!("{{{name}}}")),
                }
            }
            return;
        }
        let (kind, end) = self.until(&[',', '}']);
        if end == '}' {
            // `{count, number}`
            if let Some(out) = out {
                match value {
                    Some(Arg::Number(number)) => out.push_str(&numbers::number(*number)),
                    Some(Arg::Text(text)) => out.push_str(text),
                    None => {}
                }
            }
            return;
        }
        let number = match value {
            Some(Arg::Number(number)) => *number,
            Some(Arg::Text(text)) => text.parse().unwrap_or(f64::NAN),
            None => f64::NAN,
        };
        let plural = kind != "select";
        let word = match (kind, value) {
            ("select", Some(Arg::Text(text))) => text.to_string(),
            ("select", _) => numbers::plain(number),
            ("selectordinal", _) => ordinal(number).into(),
            _ => if number == 1.0 { "one" } else { "other" }.into(),
        };
        // The first branch that fits: its exact number, its word, else `other`. They
        // are read once to find it and once more to write it.
        let start = self.at;
        let mut best = (0, start);
        while self.branch(|reader, key| {
            let fits = match key.strip_prefix('=') {
                Some(exact) if plural => 3 * u8::from(exact.parse() == Ok(number)),
                _ if key == word => 2,
                _ => u8::from(key == "other"),
            };
            if fits > best.0 {
                best = (fits, reader.at);
            }
            reader.message(None, plural.then_some(number));
        }) {}
        let end = self.at;
        if best.0 > 0 {
            self.at = best.1;
            self.message(out, plural.then_some(number));
        }
        self.at = end;
    }

    /// One `key {text}`; false at the `}` behind the last.
    fn branch(&mut self, read: impl FnOnce(&mut Self, &'a str)) -> bool {
        self.skip_spaces();
        if self.rest().is_empty() {
            return false;
        }
        let (key, end) = self.until(&['{', '}']);
        if end == '{' {
            read(self, key);
        }
        end == '{'
    }
}

fn ordinal(number: f64) -> &'static str {
    match ((number % 10.0) as i64, (number % 100.0) as i64) {
        (_, 11..=13) => "other",
        (1, _) => "one",
        (2, _) => "two",
        (3, _) => "few",
        _ => "other",
    }
}

/// Stops the compiler when a text and its values do not fit. Answers whether it can be shown as it is.
pub const fn check(text: &str, names: &[&str]) -> bool {
    let text = text.as_bytes();
    let mut used = 0;
    let (end, plain) = check_message(text, 0, names, &mut used, false);
    assert!(end == text.len(), "a closing brace too many");
    assert!(used == (1 << names.len()) - 1, "a value that the text does not use");
    plain
}

/// Answers where it stopped, and whether nothing in it needs work.
const fn check_message(text: &[u8], mut at: usize, names: &[&str], used: &mut u32, inside: bool) -> (usize, bool) {
    let mut plain = true;
    while at < text.len() {
        match text[at] {
            b'\'' if at + 1 < text.len() && text[at + 1] == b'\'' => {
                plain = false;
                at += 2;
            }
            b'\'' if at + 1 < text.len() && (text[at + 1] == b'{' || text[at + 1] == b'}') => {
                plain = false;
                at += 1;
                while at < text.len() && text[at] != b'\'' {
                    at += 1;
                }
                at += 1;
            }
            b'{' => {
                plain = false;
                at = check_place(text, at + 1, names, used);
            }
            b'}' => {
                assert!(inside, "a closing brace too many");
                return (at, false);
            }
            _ => at += 1,
        }
    }
    assert!(!inside, "a closing brace is missing");
    (at, plain)
}

const fn check_place(text: &[u8], mut at: usize, names: &[&str], used: &mut u32) -> usize {
    while at < text.len() && text[at] == b' ' {
        at += 1;
    }
    let start = at;
    while at < text.len() && (text[at].is_ascii_alphanumeric() || text[at] == b'_') {
        at += 1;
    }
    let mut name = 0;
    loop {
        assert!(name < names.len(), "the text asks for a value that is not given");
        if same(names[name].as_bytes(), text, start, at) {
            break;
        }
        name += 1;
    }
    *used |= 1 << name;
    let mut branches = 0;
    let mut commas = 0;
    while at < text.len() {
        match text[at] {
            b'}' => {
                assert!(commas < 2 || branches > 0, "a choice without branches");
                return at + 1;
            }
            b'{' => {
                assert!(commas >= 2, "an opening brace inside a place");
                branches += 1;
                at = check_message(text, at + 1, names, used, true).0 + 1;
            }
            b',' => {
                commas += 1;
                at += 1;
            }
            _ => at += 1,
        }
    }
    panic!("a closing brace is missing")
}

const fn same(name: &[u8], text: &[u8], start: usize, end: usize) -> bool {
    if name.len() != end - start {
        return false;
    }
    let mut i = 0;
    while i < name.len() {
        if name[i] != text[start + i] {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_and_values() {
        assert!(matches!(tr!("Couldn't load"), Str::Static("Couldn't load")));
        assert_eq!(tr!("It''s '{'braces'}'"), "It's {braces}");
        let name = "Ann {x} #";
        assert_eq!(tr!("{name}'s {what}", name, what = String::from("page")), "Ann {x} #'s page");
        assert_eq!(tr!("{n} of {n, number}", n = 12345), "12345 of 12,345");
    }

    #[test]
    fn plurals() {
        let members = |n: u32| tr!("{count, plural, =0 {nobody} one {# member} other {# members}}!", count = n);
        assert_eq!([0, 1, 2, 1500].map(members), ["nobody!", "1 member!", "2 members!", "1,500 members!"]);
        let nested = |n: i32, label: &str| {
            tr!("{count, plural, one {{label} year (#)} other {{label} years {n, plural, one {#} other {##}}}} #", count = n, label, n = 1)
        };
        assert_eq!(nested(1, "One"), "One year (1) #");
        assert_eq!(nested(3, "Three"), "Three years 1 #");
        assert_eq!(tr!(crate::texts::HOURS_DURATION_PLURAL, hours = 6), "6 hours");
    }

    #[test]
    fn choices() {
        let place = |n: usize| tr!("{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}", n);
        assert_eq!([1, 2, 3, 4, 11, 22, 113].map(place), ["1st", "2nd", "3rd", "4th", "11th", "22nd", "113th"]);
        let who = |who: &str| tr!("{who, select, me {You} other {They}}", who);
        assert_eq!([who("me"), who("you")], ["You", "They"]);
    }

    #[test]
    fn a_text_that_does_not_fit() {
        assert_eq!(format("{a} {b, plural, one {x} other {y", &[]), "{a} y");
        assert_eq!(format("a } b", &[]), "a ");
    }
}
