// SPDX-License-Identifier: AGPL-3.0-or-later

//! Finding text, as in `@codemirror/search`; the browser's own regular expressions do it.

use super::buffer::{Buffer, Change, Kind, Selected, Selection};
use super::commands::Edit;
use super::lines::Mark;
use super::phrases::{phrase, Phrase};
use super::view::{After, Editor};
use std::ops::Range;
use view::prelude::*;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Query {
    pub search: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub regexp: bool,
    pub whole_word: bool,
}
struct Match {
    at: Range<usize>,
    /// What it is replaced with.
    replacement: String,
}

/// `\n`, `\t` and `\\` as they are typed in the field.
fn unquoted(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some(next @ ('n' | 't' | 'r' | '\\'))) => {
                out.push(match next { 'n' => '\n', 't' => '\t', 'r' => '\r', other => other });
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}
fn escaped(text: &str) -> String {
    let special = |c: char| "\\^$.*+?()[]{}|/".contains(c);
    text.chars().flat_map(|c| special(c).then_some('\\').into_iter().chain([c])).collect()
}

impl Query {
    fn expression(&self) -> Option<js_sys::RegExp> {
        if self.search.is_empty() {
            return None;
        }
        let pattern = if self.regexp { self.search.clone() } else { escaped(&unquoted(&self.search)) };
        let flags = if self.case_sensitive { "gmu" } else { "gmui" };
        // `new RegExp` throws for what is no expression.
        let make = js_sys::Reflect::get(&js_sys::global(), &"RegExp".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
        let made = js_sys::Reflect::construct(&make, &js_sys::Array::of2(&pattern.into(), &flags.into())).ok()?;
        Some(made.unchecked_into())
    }
    pub fn is_valid(&self) -> bool {
        self.expression().is_some()
    }
    fn matches(&self, text: &str) -> Vec<Match> {
        let Some(expression) = self.expression() else { return Vec::new() };
        let whole = js_sys::JsString::from(text);
        let mut found = Vec::new();
        // The browser counts in UTF-16; both go forward together.
        let mut chars = text.char_indices().map(|(at, c)| (at, c.len_utf16())).peekable();
        let mut units = 0;
        let mut byte = |wanted: usize| {
            while units < wanted {
                let Some((_, length)) = chars.next() else { break };
                units += length;
            }
            chars.peek().map_or(text.len(), |(at, _)| *at)
        };
        // `RegExp::exec` would copy the text each time.
        let exec: js_sys::Function = js_sys::Reflect::get(&expression, &"exec".into()).unwrap_or_default().unchecked_into();
        let next = || exec.call1(&expression, &whole).ok().filter(|result| !result.is_null()).map(|result| result.unchecked_into::<js_sys::Array>());
        while let Some(result) = next() {
            let group = |at: usize| result.get(at as u32).as_string().unwrap_or_default();
            let index = js_sys::Reflect::get(&result, &"index".into()).ok().and_then(|index| index.as_f64()).unwrap_or_default() as usize;
            let all = group(0);
            if all.is_empty() {
                expression.set_last_index(index as u32 + 1);
                if index >= whole.length() as usize {
                    break;
                }
                continue;
            }
            let from = byte(index);
            let to = from + all.len();
            let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            let edge = |at: usize| is_word(text[..at].chars().next_back()) != is_word(text[at..].chars().next());
            if self.whole_word && !(edge(from) && edge(to)) {
                continue;
            }
            let replacement = if self.regexp { expanded(&self.replace, &group, result.length() as usize) } else { unquoted(&self.replace) };
            found.push(Match { at: from..to, replacement });
        }
        found
    }
}
/// `$&`, `$1` and `$$` in what is put in.
fn expanded(replace: &str, group: &dyn Fn(usize) -> String, groups: usize) -> String {
    let replace = unquoted(replace);
    let mut out = String::new();
    let mut rest = &*replace;
    while let Some(at) = rest.find('$') {
        out += &rest[..at];
        rest = &rest[at + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let number = (1..=digits).rev().map(|length| (length, rest[..length].parse().unwrap_or(0))).find(|(_, number)| *number > 0 && *number < groups);
        if let Some((length, number)) = number {
            out += &group(number);
            rest = &rest[length..];
        } else if let Some(after) = rest.strip_prefix('&') {
            out += &group(0);
            rest = after;
        } else if let Some(after) = rest.strip_prefix('$') {
            out.push('$');
            rest = after;
        } else {
            out.push('$');
        }
    }
    out + rest
}

const SHOWN_MATCHES: usize = 1000;

impl Editor {
    fn matches(&self) -> Vec<Match> {
        self.query.borrow().matches(&self.buffer.borrow().text)
    }
    pub(super) fn set_query(&self, query: Query) {
        if *self.query.borrow() != query {
            self.query.replace(query);
            self.refresh_marks();
        }
    }
    /// What is looked for, else the other places of what is selected.
    pub(super) fn search_marks(&self, buffer: &Buffer, marks: &mut Vec<Mark>) {
        let selected = |at: &Range<usize>| buffer.selection.ranges.iter().any(|range| range.from() == at.start && range.to() == at.end);
        if self.panels.is_searching() {
            let found = self.query.borrow().matches(&buffer.text);
            marks.extend(found.into_iter().take(SHOWN_MATCHES).map(|found| {
                let class = if selected(&found.at) { "cm-searchMatch cm-searchMatch-selected" } else { "cm-searchMatch" };
                Mark { at: found.at, class }
            }));
        }
        let main = buffer.selection.main();
        if buffer.selection.ranges.len() > 1 || main.is_empty() || main.to() - main.from() > 200 {
            return;
        }
        let text = &buffer.text[main.from()..main.to()];
        if text.trim().is_empty() {
            return;
        }
        let others = buffer.text.match_indices(text).map(|(at, _)| at..at + text.len()).filter(|at| !selected(at));
        marks.extend(others.take(100).map(|at| Mark { at, class: "cm-selectionMatch" }));
    }

    fn announce_match(&self, at: &Range<usize>) {
        let buffer = self.buffer.borrow();
        let number = buffer.text[..at.start].matches('\n').count() + 1;
        let line = &buffer.text[buffer.line_start(at.start)..buffer.line_end(at.end)];
        self.announce(&format!("{}. {} {} {number}.", phrase(Phrase::CurrentMatch), line.trim(), phrase(Phrase::OnLine)));
    }
    /// To the next one, round at the end.
    pub(super) fn find(&self, forward: bool) {
        if self.query.borrow().search.is_empty() || !self.query.borrow().is_valid() {
            return self.panels.open_search(self);
        }
        let main = self.selection().main();
        let found = self.matches();
        let next = if forward {
            found.iter().find(|found| found.at.start >= main.to()).or(found.first())
        } else {
            found.iter().rev().find(|found| found.at.end <= main.from()).or(found.last())
        };
        if let Some(next) = next {
            self.select(Selection::one(next.at.start, next.at.end));
            self.announce_match(&next.at);
            self.panels.select_search_field();
        }
    }
    pub(super) fn select_matches(&self) {
        let ranges: Vec<Selected> = self.matches().into_iter().map(|found| Selected { anchor: found.at.start, head: found.at.end }).collect();
        if !ranges.is_empty() {
            self.select(Selection::of(ranges, 0));
        }
    }
    pub(super) fn replace_next(&self) {
        if self.is_read_only() {
            return;
        }
        let main = self.selection().main();
        let found = self.matches();
        let Some(next) = found.iter().find(|found| found.at.start >= main.from()).or(found.first()) else { return };
        if next.at.start != main.from() || next.at.end != main.to() {
            return self.find(true);
        }
        let change = Change::new(next.at.start, next.at.end, next.replacement.as_str());
        let end = next.at.start + next.replacement.len();
        self.apply(Edit { changes: vec![change], selection: Some(Selection::cursor(end)), kind: Kind::Other }, After::default());
        self.find(true);
    }
    pub(super) fn replace_all(&self) {
        let changes: Vec<Change> = self.matches().into_iter().map(|found| Change::new(found.at.start, found.at.end, found.replacement)).collect();
        if changes.is_empty() || self.is_read_only() {
            return;
        }
        let count = changes.len();
        self.apply(Edit { changes, selection: None, kind: Kind::Other }, After::default());
        self.announce(&base::tr!("Replaced {count} matches", count = count));
    }
    /// Every place of what is selected, at once.
    pub(super) fn select_same(&self) {
        let selection = {
            let buffer = self.buffer.borrow();
            let main = buffer.selection.main();
            let (from, to) = (main.from(), main.to());
            if buffer.selection.ranges.len() > 1 || from == to {
                return;
            }
            let places = buffer.text.match_indices(&buffer.text[from..to]).map(|(at, _)| at);
            let ranges: Vec<Selected> = places.map(|at| Selected { anchor: at, head: at + to - from }).collect();
            let main = ranges.iter().position(|range| range.anchor == from).unwrap_or(0);
            Selection::of(ranges, main)
        };
        self.select(selection);
    }
    /// What the search field starts with.
    pub(super) fn first_search(&self) -> Option<String> {
        let buffer = self.buffer.borrow();
        let main = buffer.selection.main();
        let text = &buffer.text[main.from()..main.to()];
        (!text.is_empty() && text.len() <= 100).then(|| text.replace('\n', "\\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_in() {
        let group = |at: usize| ["ab", "a", "b"][at].to_owned();
        assert_eq!(expanded("$2$1-$&-$$-$9\\n", &group, 3), "ba-ab-$-$9\n");
        assert_eq!(escaped("a.b*"), "a\\.b\\*");
        assert_eq!(unquoted("\\\\n\\t"), "\\n\t");
    }
}
