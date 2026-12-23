// SPDX-License-Identifier: AGPL-3.0-or-later

//! Functions of JavaScript whose odd rules matter here.

use view::js_sys::{JsString, RegExp};
use view::prelude::*;

/// `parseInt(text, 10)`; `None` for `NaN`.
pub fn parse_int(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits.get(..end)?.parse::<f64>().ok().map(|number| sign * number)
}

/// `Math.round`: halves go up, also below zero.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `text.trim()`: without U+0085, with U+FEFF.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// One match of a regular expression; `from` and `to` count UTF-16 units.
pub struct Match {
    pub from: u32,
    pub to: u32,
    groups: Vec<Option<String>>,
}
impl Match {
    /// `match[n]`, empty when the group did not take part.
    pub fn group(&self, n: usize) -> &str {
        self.groups.get(n).and_then(Option::as_deref).unwrap_or_default()
    }
    pub fn has(&self, n: usize) -> bool {
        self.groups.get(n).is_some_and(Option::is_some)
    }
}

/// `[...text.matchAll(pattern)]`, for patterns that never match nothing.
pub fn matches(text: &str, pattern: &str) -> Vec<Match> {
    let pattern = RegExp::new(pattern, "g");
    let mut all = Vec::new();
    while let Some(found) = pattern.exec(text) {
        let groups: Vec<Option<String>> = found.iter().map(|group| group.as_string()).collect();
        let to = pattern.last_index();
        let length = found.get(0).dyn_ref::<JsString>().map_or(0, JsString::length);
        if length == 0 {
            break;
        }
        all.push(Match { from: to.saturating_sub(length), to, groups });
    }
    all
}

/// `text.replace(pattern, f)` with the flag `g`.
pub fn replace(text: &str, pattern: &str, mut f: impl FnMut(&Match) -> String) -> String {
    let found = matches(text, pattern);
    if found.is_empty() {
        return text.into();
    }
    let units = JsString::from(text);
    let (mut out, mut at) = (String::new(), 0);
    for one in &found {
        out.extend([String::from(units.slice(at, one.from)), f(one)]);
        at = one.to;
    }
    out + &String::from(units.slice(at, units.length()))
}

/// `performance.now()`.
pub fn now() -> f64 {
    view::dom::window().performance().map_or(0.0, |performance| performance.now())
}

/// `["a", "b"]`.
pub fn strings(all: &[&str]) -> js_sys::Array {
    all.iter().copied().map(wasm_bindgen::JsValue::from_str).collect()
}
