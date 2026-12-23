// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which pieces each line on the screen is made of. A line is more than one of the text when what
//! is folded up reaches over its end.

use super::tree::{Kind, Tree};
use std::ops::Range;

#[derive(Clone, PartialEq, Debug)]
pub struct Swatch {
    pub from: usize,
    pub to: usize,
    pub color: String,
    /// The variable whose colour it is, instead of a colour that is written there.
    pub variable: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Part {
    /// The class of its colour, and those around it from the outside in.
    Text { text: String, class: Option<&'static str>, marks: Vec<&'static str> },
    /// With its place in UTF-16.
    Swatch(Swatch, usize),
    /// A letter that is not seen by itself.
    Special(char),
    Fold(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    /// Of the first line in it, from 1.
    pub number: usize,
    pub parts: Vec<Part>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Mark {
    pub at: Range<usize>,
    pub class: &'static str,
}

/// As in CodeMirror's `highlightSpecialChars`.
fn is_special(c: char) -> bool {
    matches!(c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}'
        | '\u{200f}' | '\u{2028}' | '\u{2029}' | '\u{202d}' | '\u{202e}' | '\u{2066}' | '\u{2067}' | '\u{2069}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffc}')
}

fn class_of(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Comment => "ͼ5",
        Kind::PropertyName | Kind::FeatureName | Kind::AttributeName => "ͼ6",
        Kind::AtKeyword | Kind::KeyframeRangeName | Kind::KeywordQuery | Kind::Callee | Kind::Important => "ͼ7",
        Kind::TagName => "ͼ8",
        Kind::ClassName | Kind::PseudoClassName | Kind::IdName | Kind::KeyframeName => "ͼ9",
        Kind::ValueName | Kind::CallTag | Kind::Unit => "ͼa",
        Kind::NumberLiteral => "ͼb",
        Kind::StringLiteral | Kind::ParenthesizedContent => "ͼc",
        Kind::VariableName => "ͼd",
        Kind::Operator | Kind::Punctuation => "ͼf",
        Kind::ColorLiteral => "ͼg",
        _ => return None,
    })
}

/// The colours of the text in order; what is not in it has none.
fn colors(tree: &Tree) -> Vec<(Range<usize>, &'static str)> {
    let mut colors: Vec<(Range<usize>, &'static str)> = Vec::new();
    for node in &tree.nodes {
        let Some(class) = class_of(node.kind).filter(|_| node.from < node.to) else { continue };
        if let Some((last, _)) = colors.last_mut().filter(|(last, _)| node.from < last.end) {
            last.end = node.from;
        }
        colors.push((node.from..node.to, class));
    }
    colors.retain(|(range, _)| !range.is_empty());
    colors
}

/// `folds` in order and not in each other, `marks` and `swatches` in any order.
pub fn lines(text: &str, tree: &Tree, folds: &[Range<usize>], marks: &[Mark], swatches: &[Swatch]) -> Vec<Line> {
    let colors = colors(tree);
    let mut color = 0;
    let mut marks: Vec<&Mark> = marks.iter().filter(|mark| !mark.at.is_empty()).collect();
    marks.sort_by_key(|mark| (mark.at.start, std::cmp::Reverse(mark.at.end)));
    let mut swatches: Vec<&Swatch> = swatches.iter().collect();
    swatches.sort_by_key(|swatch| swatch.from);
    let mut swatches = swatches.into_iter().peekable();
    let mut folds = folds.iter().peekable();
    let mut all = Vec::new();
    let (mut at, mut number, mut units, mut units_at) = (0, 1, 0, 0);
    loop {
        let (from, first) = (at, number);
        let mut parts = Vec::new();
        let mut end = text[at..].find('\n').map_or(text.len(), |end| at + end);
        while at < end || folds.peek().is_some_and(|fold| fold.start == at) {
            if let Some(fold) = folds.next_if(|fold| fold.start <= at) {
                parts.push(Part::Fold(text[fold.clone()].to_owned()));
                number += text[fold.clone()].matches('\n').count();
                at = fold.end;
                end = text[at..].find('\n').map_or(text.len(), |end| at + end);
                continue;
            }
            while swatches.next_if(|swatch| swatch.from < at).is_some() {}
            while let Some(swatch) = swatches.next_if(|swatch| swatch.from == at) {
                units += super::buffer::utf16(&text[units_at..at]);
                units_at = at;
                parts.push(Part::Swatch(swatch.clone(), units));
            }
            while colors.get(color).is_some_and(|(range, _)| range.end <= at) {
                color += 1;
            }
            let mut to = end.min(folds.peek().map_or(end, |fold| fold.start));
            if let Some(swatch) = swatches.peek() {
                to = to.min(swatch.from);
            }
            let mut class = None;
            if let Some((range, name)) = colors.get(color) {
                if range.start <= at {
                    class = Some(*name);
                    to = to.min(range.end);
                } else {
                    to = to.min(range.start);
                }
            }
            let mut around = Vec::new();
            for mark in marks.iter().take_while(|mark| mark.at.start < end) {
                if mark.at.start <= at && at < mark.at.end {
                    to = to.min(mark.at.end);
                    around.push(mark.class);
                } else if mark.at.start > at {
                    to = to.min(mark.at.start);
                }
            }
            match text[at..to].find(is_special) {
                Some(0) => {
                    let special = text[at..].chars().next().unwrap_or_default();
                    parts.push(Part::Special(special));
                    at += special.len_utf8();
                    continue;
                }
                Some(before) => to = at + before,
                None => {}
            }
            parts.push(Part::Text { text: text[at..to].to_owned(), class, marks: around });
            at = to;
        }
        marks.retain(|mark| mark.at.end > at);
        all.push(Line { from, to: at, number: first, parts });
        if at >= text.len() {
            return all;
        }
        at += 1;
        number += 1;
    }
}

/// What can be folded up from the line that starts there: the inside of a block that ends further
/// down, or a region between two comments.
pub fn foldable(text: &str, tree: &Tree, start: usize) -> Option<Range<usize>> {
    let end = text[start..].find('\n').map_or(text.len(), |end| start + end);
    if is_region(&text[start..end], "#region") {
        let mut depth = 0;
        let mut at = end + 1;
        for line in text.get(at..)?.split('\n') {
            let to = at + line.len();
            if is_region(line, "#region") {
                depth += 1;
            } else if is_region(line, "#endregion") {
                if depth == 0 {
                    return Some(end..to);
                }
                depth -= 1;
            }
            at = to + 1;
        }
        return None;
    }
    let first = tree.nodes.partition_point(|node| node.from < start);
    let blocks = tree.nodes[first..].iter().take_while(|node| node.from < end);
    let blocks = blocks.filter(|node| matches!(node.kind, Kind::Block | Kind::KeyframeList) && node.to > end);
    // Of more that start on the line, the last to open is what CodeMirror folds.
    let block = blocks.last()?;
    let inside = block.from + 1..if text[..block.to].ends_with('}') { block.to - 1 } else { block.to };
    (inside.end > end).then_some(inside)
}
/// `/* #region Name */`
pub fn is_region(line: &str, word: &str) -> bool {
    let word = line.trim_start().strip_prefix("/*").and_then(|line| line.trim_start().strip_prefix(word));
    word.is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(line: &Line) -> String {
        let parts = line.parts.iter().map(|part| match part {
            Part::Text { text, class, marks } => {
                let name: String = class.map_or("-", |class| &class["ͼ".len()..]).to_owned() + &"!".repeat(marks.len());
                format!("{text}[{name}]")
            }
            Part::Swatch(swatch, at) => format!("<{} {at}>", swatch.color),
            Part::Special(_) => "•".to_owned(),
            Part::Fold(_) => "…".to_owned(),
        });
        parts.collect()
    }

    #[test]
    fn a_line_is_made_of_coloured_pieces() {
        let text = ".é { colour: 1px }\n\nb";
        let marks = [Mark { at: 6..12, class: "x" }];
        let swatches = [Swatch { from: 14, to: 17, color: "red".into(), variable: None }];
        let all = lines(text, &Tree::parse(text), &[], &marks, &swatches);
        assert_eq!(all.iter().map(shown).collect::<Vec<_>>(), [
            ".[-]é[9] [-]{[f] [-]colour[6!]:[f] [-]<red 13>1[b]px[a] [-]}[f]", "", "b[8]",
        ]);
        assert_eq!(all.iter().map(|line| (line.from, line.number)).collect::<Vec<_>>(), [(0, 1), (20, 2), (21, 3)]);
    }

    #[test]
    fn folded_lines_are_one() {
        let text = "a {\n\tb: c;\n}\nd {}";
        let tree = Tree::parse(text);
        let fold = foldable(text, &tree, 0).unwrap();
        assert_eq!(fold, 3..11);
        let all = lines(text, &tree, &[fold], &[], &[]);
        assert_eq!(all.iter().map(shown).collect::<Vec<_>>(), ["a[8] [-]{[f]…}[f]", "d[8] [-]{[f]}[f]"]);
        assert_eq!(all[1].number, 4);
        assert_eq!(foldable(text, &tree, 13), None);
    }

    #[test]
    fn regions_fold() {
        let text = "/* #region a */\n/*#region*/\n/* #endregion */\nx{}\n/* #endregion */\n";
        let tree = Tree::parse(text);
        assert_eq!(foldable(text, &tree, 0), Some(15..text.len() - 1));
        assert_eq!(foldable(text, &tree, 16), Some(27..44));
        assert!(!is_region("/* #regional */", "#region"));
    }
}
