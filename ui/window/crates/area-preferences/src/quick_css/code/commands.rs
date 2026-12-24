// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssNumberStep.ts

//! What keys do to the text, as in CodeMirror. Each answers the changes and the new selection.

use super::buffer::{mapped, Buffer, Change, Kind, Selected, Selection};
use super::tree::{Kind as Css, Tree};

pub struct Edit {
    pub changes: Vec<Change>,
    /// `None` lets the selection go along with the text.
    pub selection: Option<Selection>,
    pub kind: Kind,
}
impl Edit {
    fn of(changes: Vec<Change>) -> Self {
        Self { changes, selection: None, kind: Kind::Other }
    }
}

pub struct Indent {
    pub tab_size: usize,
    pub with_tabs: bool,
}
impl Indent {
    pub fn unit(&self) -> String {
        if self.with_tabs { "\t".to_owned() } else { " ".repeat(self.tab_size) }
    }
}

const PAIRS: [(char, char); 5] = [('(', ')'), ('[', ']'), ('{', '}'), ('\'', '\''), ('"', '"')];

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// The same for each selection: the change, and the selection counted from the start of what is put in.
fn each(buffer: &Buffer, kind: Kind, of: impl Fn(Selected) -> (Change, usize, usize)) -> Edit {
    let mut changes: Vec<Change> = Vec::new();
    let mut ranges = Vec::new();
    for range in &buffer.selection.ranges {
        let (change, anchor, head) = of(*range);
        let start = mapped(&changes, change.from, true);
        ranges.push(Selected { anchor: start + anchor, head: start + head });
        changes.push(change);
    }
    Edit { changes, selection: Some(Selection::of(ranges, buffer.selection.main)), kind }
}

pub fn insert(buffer: &Buffer, text: &str, kind: Kind) -> Edit {
    each(buffer, kind, |range| (Change::new(range.from(), range.to(), text), text.len(), text.len()))
}
/// As many lines as cursors: each gets its own.
pub fn paste(buffer: &Buffer, text: &str) -> Edit {
    let lines: Vec<&str> = text.split('\n').collect();
    let ranges = &buffer.selection.ranges;
    if ranges.len() < 2 || lines.len() != ranges.len() {
        return insert(buffer, text, Kind::Other);
    }
    each(buffer, Kind::Other, |range| {
        let line = ranges.iter().position(|other| *other == range).map_or("", |at| lines[at]);
        (Change::new(range.from(), range.to(), line), line.len(), line.len())
    })
}

/// One typed letter, with the brackets and quotes that come and go in pairs.
pub fn type_text(buffer: &Buffer, tree: &Tree, text: &str) -> Edit {
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return insert(buffer, text, Kind::Typed) };
    let ranges = &buffer.selection.ranges;
    let closes = PAIRS.iter().any(|(_, close)| *close == c);
    let in_text = tree.up(tree.at(buffer.selection.main().head, true));
    let in_text = in_text.map(|index| tree.kind(index)).any(|kind| matches!(kind, Css::StringLiteral | Css::Comment));
    if closes && ranges.iter().all(|range| range.is_empty() && buffer.after(range.head) == Some(c)) && has_open(buffer, c) {
        let ranges = ranges.iter().map(|range| Selected::at(range.head + c.len_utf8())).collect();
        return Edit { changes: Vec::new(), selection: Some(Selection::of(ranges, buffer.selection.main)), kind: Kind::Other };
    }
    if let Some((open, close)) = PAIRS.iter().find(|(open, _)| *open == c) {
        if ranges.iter().all(|range| !range.is_empty()) {
            return each(buffer, Kind::Typed, |range| {
                let inside = &buffer.text[range.from()..range.to()];
                let moved = |place: usize| place - range.from() + 1;
                (Change::new(range.from(), range.to(), format!("{open}{inside}{close}")), moved(range.anchor), moved(range.head))
            });
        }
        let fits = |range: &Selected| {
            let next = buffer.after(range.head).is_none_or(|next| next.is_whitespace() || ")]}:;>".contains(next));
            let before = buffer.before(range.head);
            range.is_empty() && next && (open != close || (!in_text && before.is_none_or(|before| !is_word(before) && before != c)))
        };
        if ranges.iter().all(fits) {
            return each(buffer, Kind::Typed, |range| (Change::new(range.head, range.head, format!("{open}{close}")), 1, 1));
        }
    }
    // A closing brace on a line of its own goes back to where its block starts.
    let at = buffer.selection.main();
    if c == '}' && ranges.len() == 1 && at.is_empty() {
        let start = buffer.line_start(at.head);
        if !buffer.text[start..at.head].is_empty() && buffer.text[start..at.head].trim().is_empty() {
            let to = opening_indent(buffer, tree, at.head).unwrap_or_default();
            let end = start + to.len() + 1;
            return Edit {
                changes: vec![Change::new(start, at.head, format!("{to}}}"))],
                selection: Some(Selection::cursor(end)),
                kind: Kind::Typed,
            };
        }
    }
    insert(buffer, text, Kind::Typed)
}
/// There is something on the line that the closing letter belongs to.
fn has_open(buffer: &Buffer, close: char) -> bool {
    let open = PAIRS.iter().find(|(_, other)| *other == close).map_or(close, |(open, _)| *open);
    buffer.selection.ranges.iter().all(|range| {
        let before = &buffer.text[..range.head];
        if open == close {
            return before[buffer.line_start(range.head)..].matches(open).count() % 2 == 1;
        }
        let depth = before.chars().rev().try_fold(0, |depth, c| match c {
            c if c == close => Ok(depth + 1),
            c if c == open && depth == 0 => Err(()),
            c if c == open => Ok(depth - 1),
            _ => Ok(depth),
        });
        depth.is_err()
    })
}

pub fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}
/// The block that the place is in.
fn block_at(tree: &Tree, place: usize) -> Option<usize> {
    let nodes = tree.nodes.iter().enumerate().take_while(|(_, node)| node.from < place);
    let blocks = nodes.filter(|(_, node)| matches!(node.kind, Css::Block | Css::KeyframeList));
    blocks.filter(|(_, node)| place < node.to || (place == node.to && !tree.closes(node))).last().map(|(index, _)| index)
}
impl Tree {
    fn closes(&self, block: &super::tree::Node) -> bool {
        !self.problems.iter().any(|problem| problem.fault == super::tree::Fault::OpenBlock && problem.from == block.from)
    }
}
fn opening_indent(buffer: &Buffer, tree: &Tree, place: usize) -> Option<String> {
    let block = tree.nodes[block_at(tree, place)?];
    Some(indent_of(buffer.line(tree.nodes[block.parent].from)).to_owned())
}

pub fn new_line(buffer: &Buffer, tree: &Tree, indent: &Indent) -> Edit {
    each(buffer, Kind::Other, |range| {
        let (mut from, to) = (range.from(), range.to());
        let mut inner = opening_indent(buffer, tree, from).map(|outer| outer + &indent.unit()).unwrap_or_default();
        let at = tree.at(from, true);
        // A value that goes on over more lines.
        let unfinished = tree.up(at).map(|index| tree.nodes[index]).find(|node| node.kind == Css::Declaration);
        if unfinished.is_some_and(|node| buffer.after(node.to) != Some(';') || from < node.to) {
            inner += &indent.unit();
        }
        if tree.kind(at) == Css::Comment {
            inner = indent_of(buffer.line(from)).to_owned();
        }
        let line = buffer.line_start(from);
        let explode = range.is_empty()
            && [(Some('{'), Some('}')), (Some('('), Some(')')), (Some('['), Some(']'))].contains(&(buffer.before(from), buffer.after(from)));
        if buffer.text[line..from].trim().is_empty() {
            // Not over what another cursor in this line changes.
            let others = buffer.selection.ranges.iter().take_while(|other| other.from() < range.from() || other.to() < range.to());
            from = others.last().map_or(line, |other| other.to().max(line));
        }
        let cursor = 1 + inner.len();
        let text = if explode {
            let outer = indent_of(buffer.line(range.from()));
            let inner = format!("{outer}{}", indent.unit());
            return (Change::new(from, to, format!("\n{inner}\n{outer}")), 1 + inner.len(), 1 + inner.len());
        } else {
            format!("\n{inner}")
        };
        (Change::new(from, to, text), cursor, cursor)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Letter,
    Word,
    Line,
}
/// Where the cursor comes to from the place.
pub fn reach(buffer: &Buffer, place: usize, forward: bool, reach: Reach) -> usize {
    let text = &buffer.text;
    match (reach, forward) {
        (Reach::Letter, true) => place + buffer.after(place).map_or(0, char::len_utf8),
        (Reach::Letter, false) => place - buffer.before(place).map_or(0, char::len_utf8),
        (Reach::Line, true) => buffer.line_end(place),
        (Reach::Line, false) => {
            let start = buffer.line_start(place);
            let first = start + indent_of(buffer.line(place)).len();
            if place == first { start } else { first }
        }
        (Reach::Word, _) => {
            let group = |c: char| if c == '\n' { 0 } else if c.is_whitespace() { 1 } else if is_word(c) { 2 } else { 3 };
            let mut kind = None;
            let mut at = place;
            let mut step = |c: char| {
                let now = group(c);
                let goes = kind.is_none_or(|kind| kind == now || kind == 1 && now != 0);
                if goes {
                    kind = Some(now);
                    at = if forward { at + c.len_utf8() } else { at - c.len_utf8() };
                }
                goes && now != 0
            };
            if forward { text[place..].chars().take_while(|c| step(*c)).count() } else { text[..place].chars().rev().take_while(|c| step(*c)).count() };
            at
        }
    }
}

pub fn delete(buffer: &Buffer, forward: bool, by: Reach, indent: &Indent) -> Option<Edit> {
    let changes: Vec<Change> = buffer.selection.ranges.iter().filter_map(|range| {
        if !range.is_empty() {
            return Some(Change::new(range.from(), range.to(), ""));
        }
        let at = range.head;
        let (mut from, mut to) = (at, reach(buffer, at, forward, by));
        if by == Reach::Line && !forward {
            to = buffer.line_start(at);
        }
        if by == Reach::Line && to == at {
            to = reach(buffer, at, forward, Reach::Letter);
        }
        if by == Reach::Letter && !forward {
            let before = &buffer.text[buffer.line_start(at)..at];
            let pair = buffer.before(at).zip(buffer.after(at));
            if pair.is_some_and(|pair| PAIRS.contains(&pair)) {
                from = at + 1;
            } else if !indent.with_tabs && !before.is_empty() && before.chars().all(|c| c == ' ') {
                let back = (before.len() - 1) % indent.tab_size + 1;
                to = at - back;
            }
        }
        (from != to).then(|| Change::new(from.min(to), from.max(to), ""))
    }).collect();
    let mut joined: Vec<Change> = Vec::new();
    for change in changes {
        match joined.last_mut().filter(|last| change.from < last.to) {
            Some(last) => last.to = last.to.max(change.to),
            None => joined.push(change),
        }
    }
    (!joined.is_empty()).then(|| Edit { kind: Kind::Deleted, ..Edit::of(joined) })
}

/// The first and last place of the lines that are selected, those next to each other as one.
fn line_blocks(buffer: &Buffer) -> Vec<(usize, usize)> {
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    for range in &buffer.selection.ranges {
        let mut end = range.to();
        if !range.is_empty() && end == buffer.line_start(end) {
            end -= 1;
        }
        let (from, to) = (buffer.line_start(range.from()), buffer.line_end(end.max(range.from())));
        match blocks.last_mut().filter(|last| from <= last.1 + 1) {
            Some(last) => last.1 = last.1.max(to),
            None => blocks.push((from, to)),
        }
    }
    blocks
}
fn line_starts(buffer: &Buffer) -> Vec<usize> {
    let mut starts = Vec::new();
    for (from, to) in line_blocks(buffer) {
        starts.push(from);
        starts.extend(buffer.text[from..to].match_indices('\n').map(|(at, _)| from + at + 1));
    }
    starts
}

pub fn indent_more(buffer: &Buffer, indent: &Indent) -> Edit {
    Edit::of(line_starts(buffer).into_iter().map(|start| Change::new(start, start, indent.unit())).collect())
}
pub fn indent_less(buffer: &Buffer, indent: &Indent) -> Edit {
    let less = line_starts(buffer).into_iter().filter_map(|start| {
        let here = &buffer.text[start..];
        let spaces = here.bytes().take(indent.tab_size).take_while(|byte| *byte == b' ').count();
        let length = if here.starts_with('\t') { 1 } else { spaces };
        (length > 0).then(|| Change::new(start, start + length, ""))
    });
    Edit::of(less.collect())
}

pub fn toggle_comment(buffer: &Buffer) -> Edit {
    let lines = line_blocks(buffer).into_iter().map(|(from, to)| {
        let from = from + indent_of(&buffer.text[from..to]).len();
        (from, from + buffer.text[from..to].trim_end().len())
    });
    let lines: Vec<(usize, usize)> = lines.collect();
    let is_comment = |(from, to): &(usize, usize)| {
        let text = &buffer.text[*from..*to];
        text.len() >= 4 && text.starts_with("/*") && text.ends_with("*/")
    };
    let mut changes = Vec::new();
    let remove = lines.iter().all(is_comment);
    for (from, to) in lines {
        if remove {
            let spaced = |at: usize| usize::from(buffer.text.as_bytes()[at] == b' ');
            let start = from + 2 + spaced(from + 2);
            let end = (to - 2 - spaced(to - 3)).max(start);
            changes.extend([Change::new(from, start, ""), Change::new(end, to, "")]);
        } else if !is_comment(&(from, to)) {
            changes.extend([Change::new(from, from, "/* "), Change::new(to, to, " */")]);
        }
    }
    let moved = |place| mapped(&changes, place, false);
    let ranges = buffer.selection.ranges.iter().map(|range| Selected { anchor: moved(range.anchor), head: moved(range.head) });
    let selection = Selection::of(ranges.collect(), buffer.selection.main);
    Edit { selection: Some(selection), ..Edit::of(changes) }
}

pub fn move_lines(buffer: &Buffer, down: bool) -> Option<Edit> {
    let mut changes = Vec::new();
    let mut ranges = Vec::new();
    for (from, to) in line_blocks(buffer) {
        if if down { to == buffer.text.len() } else { from == 0 } {
            continue;
        }
        let (other_from, other_to) = if down { (to + 1, buffer.line_end(to + 1)) } else { (buffer.line_start(from - 1), from - 1) };
        let other = &buffer.text[other_from..other_to];
        let step = other.len() as isize + 1;
        if down {
            changes.extend([Change::new(from, from, format!("{other}\n")), Change::new(to, other_to, "")]);
        } else {
            changes.extend([Change::new(other_from, from, ""), Change::new(to, to, format!("\n{other}"))]);
        }
        let step = if down { step } else { -step };
        // A selection may end at the start of the line after its last one.
        let moved = |place: usize| ((place as isize + step) as usize).min(buffer.text.len());
        let inside = buffer.selection.ranges.iter().filter(|range| from <= range.from() && range.from() <= to);
        ranges.extend(inside.map(|range| Selected { anchor: moved(range.anchor), head: moved(range.head) }));
    }
    let selection = (!changes.is_empty()).then(|| Selection::of(ranges, buffer.selection.main))?;
    Some(Edit { selection: Some(selection), ..Edit::of(changes) })
}
pub fn copy_lines(buffer: &Buffer, down: bool) -> Edit {
    let copies = line_blocks(buffer).into_iter().map(|(from, to)| {
        let text = &buffer.text[from..to];
        if down { Change::new(from, from, format!("{text}\n")) } else { Change::new(to, to, format!("\n{text}")) }
    });
    let changes: Vec<Change> = copies.collect();
    let moved = |place| mapped(&changes, place, down);
    let ranges = buffer.selection.ranges.iter().map(|range| Selected { anchor: moved(range.anchor), head: moved(range.head) });
    let selection = Selection::of(ranges.collect(), buffer.selection.main);
    Edit { selection: Some(selection), ..Edit::of(changes) }
}
pub fn delete_lines(buffer: &Buffer) -> Edit {
    let lines = line_blocks(buffer).into_iter();
    Edit::of(lines.map(|(from, to)| {
        if to < buffer.text.len() { Change::new(from, to + 1, "") } else { Change::new(from.saturating_sub(1), to, "") }
    }).collect())
}
/// An empty line under this one.
pub fn blank_line(buffer: &Buffer, tree: &Tree, indent: &Indent) -> Edit {
    let mut at_end = Buffer::new(&buffer.text);
    let ends = buffer.selection.ranges.iter().map(|range| Selected::at(buffer.line_end(range.head))).collect();
    at_end.selection = Selection::of(ends, buffer.selection.main);
    new_line(&at_end, tree, indent)
}
pub fn select_lines(buffer: &Buffer) -> Selection {
    let ranges = line_blocks(buffer).into_iter().map(|(from, to)| Selected { anchor: from, head: (to + 1).min(buffer.text.len()) });
    Selection::of(ranges.collect(), 0)
}

/// `None` when not every cursor is on a number.
pub fn step_number(buffer: &Buffer, tree: &Tree, step: f64) -> Option<Edit> {
    let decimals = |number: &str| number.split_once('.').map_or(0, |(_, after)| after.len());
    let changes: Option<Vec<Change>> = buffer.selection.ranges.iter().map(|range| {
        let near = [true, false].into_iter().flat_map(|before| tree.up(tree.at(range.head, before)).take(2));
        let index = near.into_iter().find(|index| tree.kind(*index) == Css::NumberLiteral)?;
        let node = tree.nodes[index];
        let text = &buffer.text[node.from..node.to];
        let end = text.char_indices().skip(1).find(|(_, c)| !c.is_ascii_digit() && *c != '.').map_or(text.len(), |(at, _)| at);
        let number = &text[..end];
        let places = decimals(number).max(decimals(&step.abs().to_string()));
        let next = number.parse::<f64>().unwrap_or(0.0) + step;
        Some(Change::new(node.from, node.from + end, format!("{next:.places$}")))
    }).collect();
    let mut changes = changes?;
    changes.dedup();
    let ranges = buffer.selection.ranges.iter().map(|range| Selected::at(mapped(&changes, range.head, true)));
    Some(Edit { selection: Some(Selection::of(ranges.collect(), buffer.selection.main)), ..Edit::of(changes) })
}

/// The bracket at the cursor and the one that belongs to it, or that there is none.
pub fn matching_bracket(buffer: &Buffer, tree: &Tree, place: usize) -> Option<(usize, Option<usize>)> {
    let bytes = buffer.text.as_bytes();
    let is_code = |at: usize| tree.kind(tree.at(at, false)) == Css::Punctuation;
    let places = [place.checked_sub(1), Some(place)].into_iter().flatten();
    let found = places.filter(|at| bytes.get(*at).is_some_and(|byte| b"()[]{}".contains(byte)) && is_code(*at)).next()?;
    let (open, close) = match bytes[found] {
        b'(' | b')' => (b'(', b')'),
        b'[' | b']' => (b'[', b']'),
        _ => (b'{', b'}'),
    };
    let forward = bytes[found] == open;
    let brackets = tree.nodes.iter().filter(|node| node.kind == Css::Punctuation).map(|node| node.from);
    let mut depth = 0;
    let mut check = |at: usize| {
        if bytes[at] == open || bytes[at] == close {
            depth += if (bytes[at] == open) == forward { 1 } else { -1 };
        }
        depth == 0
    };
    let other = if forward {
        brackets.filter(|at| *at >= found).find(|at| check(*at))
    } else {
        let before: Vec<usize> = brackets.filter(|at| *at <= found).collect();
        before.into_iter().rev().find(|at| check(*at))
    };
    Some((found, other))
}

pub fn word_at(buffer: &Buffer, place: usize) -> Option<(usize, usize)> {
    let length = |c: char| c.len_utf8();
    let before: usize = buffer.text[..place].chars().rev().take_while(|c| is_word(*c)).map(length).sum();
    let after: usize = buffer.text[place..].chars().take_while(|c| is_word(*c)).map(length).sum();
    (before + after > 0).then(|| (place - before, place + after))
}
/// First the word at the cursor, then also the next place it stands.
pub fn select_next_occurrence(buffer: &Buffer) -> Option<Selection> {
    let ranges = &buffer.selection.ranges;
    if ranges.iter().any(|range| range.is_empty()) {
        let words = ranges.iter().map(|range| match word_at(buffer, range.head).filter(|_| range.is_empty()) {
            Some((anchor, head)) => Selected { anchor, head },
            None => *range,
        });
        return Some(Selection::of(words.collect(), buffer.selection.main));
    }
    let main = buffer.selection.main();
    let text = &buffer.text[main.from()..main.to()];
    let last = ranges.iter().map(|range| range.to()).max()?;
    let after = buffer.text[last..].find(text).map(|at| last + at);
    let taken = |at: usize| ranges.iter().any(|range| range.from() < at + text.len() && at < range.to());
    let at = after.or_else(|| buffer.text.match_indices(text).map(|(at, _)| at).find(|at| !taken(*at)))?;
    let mut all = ranges.clone();
    all.push(Selected { anchor: at, head: at + text.len() });
    let main = all.len() - 1;
    Some(Selection::of(all, main))
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
