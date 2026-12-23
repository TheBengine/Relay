// SPDX-License-Identifier: AGPL-3.0-or-later

//! The text of the code editor, what is selected in it and the way back. Places are bytes; what is
//! stored counts in UTF-16, as the present window reads and writes the same history.

use serde_json::{json, Value};

/// How long after an edit the next one of its kind still belongs to it.
const GROUP_DELAY_MS: f64 = 500.0;
const HISTORY_LIMIT: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Selected {
    pub anchor: usize,
    pub head: usize,
}
impl Selected {
    pub fn at(place: usize) -> Self {
        Self { anchor: place, head: place }
    }
    pub fn from(self) -> usize {
        self.anchor.min(self.head)
    }
    pub fn to(self) -> usize {
        self.anchor.max(self.head)
    }
    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

/// At least one; `main` is the one that the browser knows of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Selection {
    pub ranges: Vec<Selected>,
    pub main: usize,
}
impl Selection {
    pub fn one(anchor: usize, head: usize) -> Self {
        Self { ranges: vec![Selected { anchor, head }], main: 0 }
    }
    pub fn cursor(place: usize) -> Self {
        Self::one(place, place)
    }
    /// In order, and those that touch each other as one.
    pub fn of(ranges: Vec<Selected>, main: usize) -> Self {
        let mut sorted: Vec<(Selected, bool)> = ranges.into_iter().enumerate().map(|(at, range)| (range, at == main)).collect();
        sorted.sort_by_key(|(range, _)| (range.from(), range.to()));
        let mut merged: Vec<(Selected, bool)> = Vec::new();
        for (range, is_main) in sorted {
            if let Some((last, last_main)) = merged.last_mut() {
                let touches = if range.is_empty() || last.is_empty() { range.from() <= last.to() } else { range.from() < last.to() };
                if touches {
                    let (from, to) = (last.from(), last.to().max(range.to()));
                    let backwards = if is_main { range.head < range.anchor } else { last.head < last.anchor };
                    *last = if backwards { Selected { anchor: to, head: from } } else { Selected { anchor: from, head: to } };
                    *last_main |= is_main;
                    continue;
                }
            }
            merged.push((range, is_main));
        }
        let main = merged.iter().position(|(_, is_main)| *is_main).unwrap_or(0);
        Self { ranges: merged.into_iter().map(|(range, _)| range).collect(), main }
    }
    pub fn main(&self) -> Selected {
        self.ranges[self.main]
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    pub from: usize,
    pub to: usize,
    pub insert: String,
}
impl Change {
    pub fn new(from: usize, to: usize, insert: impl Into<String>) -> Self {
        Self { from, to, insert: insert.into() }
    }
}

/// Where a place is after the changes; `after` says which side of text put in right there.
pub fn mapped(changes: &[Change], place: usize, after: bool) -> usize {
    let mut moved = place as isize;
    for change in changes {
        if change.from > place || (change.from == place && change.to > place && !after) {
            break;
        }
        if place < change.to || (place == change.from && !after) {
            let from = change.from as isize + moved - place as isize;
            return (from + if after { change.insert.len() as isize } else { 0 }) as usize;
        }
        moved += change.insert.len() as isize - (change.to - change.from) as isize;
    }
    moved as usize
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Typed,
    Deleted,
    /// A step of its own.
    Other,
}

#[derive(Clone, Debug)]
struct Step {
    /// What brings the text back.
    changes: Vec<Change>,
    selection: Selection,
}

pub struct Buffer {
    pub text: String,
    pub selection: Selection,
    undone: Vec<Step>,
    done: Vec<Step>,
    last: Option<(Kind, f64)>,
}

fn invert(text: &str, changes: &[Change]) -> Vec<Change> {
    let mut moved = 0isize;
    changes.iter().map(|change| {
        let from = (change.from as isize + moved) as usize;
        moved += change.insert.len() as isize - (change.to - change.from) as isize;
        Change::new(from, from + change.insert.len(), &text[change.from..change.to])
    }).collect()
}
fn replaced(text: &str, changes: &[Change]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for change in changes {
        out += &text[at..change.from];
        out += &change.insert;
        at = change.to;
    }
    out + &text[at..]
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        Self { text: text.to_owned(), selection: Selection::cursor(0), undone: Vec::new(), done: Vec::new(), last: None }
    }

    /// Changes in order that do not overlap. Without a selection the one there is goes along.
    pub fn change(&mut self, changes: &[Change], selection: Option<Selection>, kind: Kind, now: f64) {
        let before = self.selection.clone();
        let inverse = invert(&self.text, changes);
        self.text = replaced(&self.text, changes);
        self.selection = selection.unwrap_or_else(|| self.moved_selection(changes));
        self.undone.clear();
        let joins = kind != Kind::Other
            && self.last.is_some_and(|(last, at)| last == kind && now - at < GROUP_DELAY_MS)
            && !self.done.is_empty();
        self.last = Some((kind, now));
        // Back over two steps at once: first this one, then the one before.
        if let Some(step) = self.done.last_mut().filter(|_| joins) {
            if let Some(joined) = joined(&inverse, &step.changes) {
                step.changes = joined;
                return;
            }
        }
        self.done.push(Step { changes: inverse, selection: before });
        if self.done.len() > HISTORY_LIMIT {
            self.done.remove(0);
        }
    }
    /// The way back does not know of this one, it goes along with it.
    pub fn change_from_outside(&mut self, text: &str) {
        let changes = [Change::new(0, self.text.len(), text)];
        self.text = text.to_owned();
        let end = self.text.len();
        let kept = |place: usize| (0..=place.min(end)).rev().find(|place| self.text.is_char_boundary(*place)).unwrap_or(0);
        let ranges = self.selection.ranges.iter();
        let ranges = ranges.map(|range| Selected { anchor: kept(range.anchor), head: kept(range.head) }).collect();
        self.selection = Selection::of(ranges, self.selection.main);
        self.last = None;
        // Steps that no longer fit would break the text.
        if changes[0].to != end || !changes[0].insert.is_empty() {
            self.done.clear();
            self.undone.clear();
        }
    }
    fn moved_selection(&self, changes: &[Change]) -> Selection {
        let ranges = self.selection.ranges.iter();
        let moved = |place| mapped(changes, place, true);
        let ranges = ranges.map(|range| Selected { anchor: moved(range.anchor), head: moved(range.head) }).collect();
        Selection::of(ranges, self.selection.main)
    }
    pub fn select(&mut self, selection: Selection) {
        if selection != self.selection {
            self.selection = selection;
            self.last = None;
        }
    }

    /// What it changed, or `None` when there is no step left.
    pub fn undo(&mut self) -> Option<Vec<Change>> {
        self.step(true)
    }
    pub fn redo(&mut self) -> Option<Vec<Change>> {
        self.step(false)
    }
    fn step(&mut self, back: bool) -> Option<Vec<Change>> {
        let step = if back { self.done.pop() } else { self.undone.pop() }?;
        let inverse = Step { changes: invert(&self.text, &step.changes), selection: self.selection.clone() };
        self.text = replaced(&self.text, &step.changes);
        self.selection = if back { step.selection } else {
            let moved = step.changes.last().map_or(0, |last| mapped(&step.changes, last.to, true));
            if step.selection.ranges.iter().all(|range| range.to() <= self.text.len()) { step.selection } else { Selection::cursor(moved) }
        };
        if back { self.undone.push(inverse) } else { self.done.push(inverse) }
        self.last = None;
        Some(step.changes)
    }

    pub fn line_start(&self, place: usize) -> usize {
        self.text[..place].rfind('\n').map_or(0, |at| at + 1)
    }
    pub fn line_end(&self, place: usize) -> usize {
        self.text[place..].find('\n').map_or(self.text.len(), |at| place + at)
    }
    pub fn line(&self, place: usize) -> &str {
        &self.text[self.line_start(place)..self.line_end(place)]
    }
    pub fn before(&self, place: usize) -> Option<char> {
        self.text[..place].chars().next_back()
    }
    pub fn after(&self, place: usize) -> Option<char> {
        self.text[place..].chars().next()
    }

    /// As CodeMirror's `EditorState.toJSON({history})`.
    pub fn to_json(&self) -> Value {
        // Each step is read against the text it is taken back from.
        let steps = |steps: &[Step]| {
            let mut text = self.text.clone();
            let mut all: Vec<Value> = steps.iter().rev().map(|step| {
                let changes = changes_to_json(&text, &step.changes);
                text = replaced(&text, &step.changes);
                json!({"changes": changes, "startSelection": selection_to_json(&text, &step.selection), "selectionsAfter": []})
            }).collect();
            all.reverse();
            all
        };
        json!({
            "doc": self.text,
            "selection": selection_to_json(&self.text, &self.selection),
            "history": {"done": steps(&self.done), "undone": steps(&self.undone)},
        })
    }
    pub fn from_json(text: &str, value: &Value) -> Self {
        let mut buffer = Self::new(text);
        if value["doc"].as_str() != Some(text) {
            return buffer;
        }
        buffer.selection = selection_from_json(text, &value["selection"]).unwrap_or(buffer.selection);
        let steps = |name: &str| {
            let mut text = text.to_owned();
            let mut steps = Vec::new();
            for step in value["history"][name].as_array().into_iter().flatten().rev() {
                // Steps that only moved the cursor have no changes.
                if step["changes"].is_null() {
                    continue;
                }
                let Some(changes) = changes_from_json(&text, &step["changes"]) else { break };
                text = replaced(&text, &changes);
                let selection = selection_from_json(&text, &step["startSelection"]).unwrap_or(Selection::cursor(0));
                steps.push(Step { changes, selection });
            }
            steps.reverse();
            steps
        };
        (buffer.done, buffer.undone) = (steps("done"), steps("undone"));
        buffer
    }
}

/// `first` and then `second` as one, when both are a single change next to each other.
fn joined(first: &[Change], second: &[Change]) -> Option<Vec<Change>> {
    if first.len() != second.len() {
        return None;
    }
    let mut moved = 0isize;
    let all = first.iter().zip(second).map(|(a, b)| {
        // Where `a` is once it is done, and `b` in the same text.
        let start = (a.from as isize + moved) as usize;
        let end = start + a.insert.len();
        moved += a.insert.len() as isize - (a.to - a.from) as isize;
        // Typing: `a` takes away what follows on what `b` takes away. Deleting: both put text back.
        if a.insert.is_empty() && start == b.to {
            Some(Change::new(a.from - (b.to - b.from), a.to, b.insert.clone()))
        } else if b.from == b.to && (b.from == start || b.from == end) {
            let insert = if b.from == end { format!("{}{}", a.insert, b.insert) } else { format!("{}{}", b.insert, a.insert) };
            Some(Change::new(a.from, a.to, insert))
        } else {
            None
        }
    });
    all.collect()
}

pub fn utf16(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}
/// The byte at that many UTF-16 units, or the end.
pub fn byte_at(text: &str, units: usize) -> usize {
    let mut left = units;
    for (at, c) in text.char_indices() {
        if left < c.len_utf16() {
            return at;
        }
        left -= c.len_utf16();
    }
    text.len()
}

fn selection_to_json(text: &str, selection: &Selection) -> Value {
    let place = |at: usize| utf16(&text[..at.min(text.len())]);
    let ranges: Vec<Value> =
        selection.ranges.iter().map(|range| json!({"anchor": place(range.anchor), "head": place(range.head)})).collect();
    json!({"ranges": ranges, "main": selection.main})
}
fn selection_from_json(text: &str, value: &Value) -> Option<Selection> {
    let place = |value: &Value| value.as_u64().map(|units| byte_at(text, units as usize));
    let ranges = value["ranges"].as_array()?.iter();
    let ranges: Option<Vec<_>> =
        ranges.map(|range| Some(Selected { anchor: place(&range["anchor"])?, head: place(&range["head"])? })).collect();
    let ranges = ranges.filter(|ranges| !ranges.is_empty())?;
    Some(Selection::of(ranges, value["main"].as_u64().unwrap_or(0) as usize))
}
/// Numbers are text that stays, lists are the length that goes and the lines that come.
fn changes_to_json(text: &str, changes: &[Change]) -> Value {
    let mut parts = Vec::new();
    let mut at = 0;
    for change in changes {
        if change.from > at {
            parts.push(json!(utf16(&text[at..change.from])));
        }
        let mut part = vec![json!(utf16(&text[change.from..change.to]))];
        if !change.insert.is_empty() {
            part.extend(change.insert.split('\n').map(|line| json!(line)));
        }
        parts.push(Value::Array(part));
        at = change.to;
    }
    if at < text.len() || parts.is_empty() {
        parts.push(json!(utf16(&text[at..])));
    }
    Value::Array(parts)
}
fn changes_from_json(text: &str, value: &Value) -> Option<Vec<Change>> {
    let mut changes = Vec::new();
    let mut at = 0;
    for part in value.as_array()? {
        let forward = |units: &Value| Some(at + byte_at(&text[at..], units.as_u64()? as usize));
        if let Some(part) = part.as_array() {
            let to = forward(part.first()?)?;
            let lines: Option<Vec<&str>> = part[1..].iter().map(Value::as_str).collect();
            changes.push(Change::new(at, to, lines?.join("\n")));
            at = to;
        } else {
            at = forward(part)?;
        }
    }
    (at == text.len()).then_some(changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(buffer: &mut Buffer, text: &str, now: f64) {
        let at = buffer.selection.main().head;
        buffer.change(&[Change::new(at, at, text)], None, Kind::Typed, now);
    }

    #[test]
    fn typing_is_one_step_until_there_is_a_pause() {
        let mut buffer = Buffer::new("");
        typed(&mut buffer, "a", 0.0);
        typed(&mut buffer, "b", 100.0);
        typed(&mut buffer, "é", 200.0);
        typed(&mut buffer, "c", 2000.0);
        assert_eq!(buffer.text, "abéc");
        buffer.undo();
        assert_eq!((buffer.text.as_str(), buffer.selection.main().head), ("abé", 4));
        buffer.undo();
        assert_eq!(buffer.text, "");
        assert!(buffer.undo().is_none());
        buffer.redo();
        buffer.redo();
        assert_eq!(buffer.text, "abéc");
    }

    #[test]
    fn deleting_backwards_comes_back_at_once() {
        let mut buffer = Buffer::new("abcd");
        for (at, now) in [(3, 0.0), (2, 10.0), (1, 20.0)] {
            buffer.change(&[Change::new(at, at + 1, "")], None, Kind::Deleted, now);
        }
        assert_eq!(buffer.text, "a");
        buffer.undo();
        assert_eq!(buffer.text, "abcd");
    }

    #[test]
    fn many_cursors_type_together() {
        let mut buffer = Buffer::new("a\nb\n");
        buffer.selection = Selection::of(vec![Selected::at(1), Selected::at(3)], 1);
        for now in [0.0, 1.0] {
            let changes: Vec<_> = buffer.selection.ranges.iter().map(|range| Change::new(range.head, range.head, "x")).collect();
            buffer.change(&changes, None, Kind::Typed, now);
        }
        assert_eq!(buffer.text, "axx\nbxx\n");
        assert_eq!(buffer.selection.ranges, [Selected::at(3), Selected::at(7)]);
        buffer.undo();
        assert_eq!(buffer.text, "a\nb\n");
    }

    #[test]
    fn places_move_with_the_text() {
        let changes = [Change::new(2, 4, "xyz"), Change::new(6, 6, "!")];
        assert_eq!([0, 2, 3, 4, 5, 6, 7].map(|place| mapped(&changes, place, true)), [0, 5, 5, 5, 6, 8, 9]);
        assert_eq!([2, 6].map(|place| mapped(&changes, place, false)), [2, 7]);
    }

    #[test]
    fn the_history_is_kept_as_the_present_window_writes_it() {
        let mut buffer = Buffer::new("é");
        buffer.selection = Selection::cursor(2);
        typed(&mut buffer, "😀\nb", 0.0);
        let stored = buffer.to_json();
        assert_eq!(stored["history"]["done"][0]["changes"], json!([1, [4]]));
        assert_eq!(stored["selection"], json!({"ranges": [{"anchor": 5, "head": 5}], "main": 0}));
        let mut again = Buffer::from_json("é😀\nb", &stored);
        assert_eq!(again.selection, buffer.selection);
        again.undo();
        assert_eq!(again.text, "é");
        let after = again.to_json();
        assert_eq!(after["history"]["undone"][0]["changes"], json!([1, [0, "😀", "b"]]));
        assert_eq!(Buffer::from_json("other", &stored).selection, Selection::cursor(0));
    }
}
