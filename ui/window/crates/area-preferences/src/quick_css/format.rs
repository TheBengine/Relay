// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssFormat.ts; the rules are prettier's (MIT)

//! CSS tidied up as prettier does it for the present window.

use super::code::tokens::{tokens, Piece, Token};
use super::format_print::{group, indent, text, Doc, Printer};

/// The tidy CSS. Only for CSS without errors in it.
pub fn format_css(css: &str, unit: &str, tab_width: usize) -> String {
    let mut formatter = Formatter { css, pieces: tokens(css), at: 0, printer: Printer::new(unit.to_owned(), tab_width) };
    formatter.block(0);
    let mut out = formatter.printer.out;
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// The place in the tidy CSS that has as many letters before it, spaces not counted.
pub fn same_place(from: &str, place: usize, to: &str) -> usize {
    let counts = |c: &char| !c.is_whitespace() && !matches!(c, ';' | '"' | '\'');
    let count = from[..place].chars().filter(counts).count();
    if count == 0 {
        return 0;
    }
    let found = to.char_indices().filter(|(_, c)| counts(c)).nth(count - 1);
    found.map_or(to.len(), |(at, c)| at + c.len_utf8())
}

struct Formatter<'a> {
    css: &'a str,
    pieces: Vec<Piece>,
    at: usize,
    printer: Printer,
}

impl Formatter<'_> {
    fn is(&self, c: char) -> bool {
        self.pieces.get(self.at).is_some_and(|piece| piece.token == Token::Char(c))
    }

    /// Up to the closing brace, or the end. Answers whether something is in it.
    fn block(&mut self, depth: usize) -> bool {
        let mut end = None::<usize>;
        while self.at < self.pieces.len() && !self.is('}') {
            let piece = self.pieces[self.at];
            if piece.token == Token::Space || self.is(';') {
                self.at += 1;
                continue;
            }
            if let Some(end) = end {
                let between = &self.css[end..piece.from];
                if matches!(piece.token, Token::Comment(_)) && !between.contains('\n') {
                    self.printer.write(" ");
                } else {
                    if between.matches('\n').count() > 1 {
                        self.printer.new_line(0);
                    }
                    self.printer.new_line(depth);
                }
            } else if depth > 0 {
                self.printer.new_line(depth);
            }
            if matches!(piece.token, Token::Comment(_)) {
                self.printer.write(&self.css[piece.from..piece.to]);
                self.at += 1;
            } else {
                self.statement(depth);
            }
            end = Some(self.pieces[self.at - 1].to);
        }
        end.is_some()
    }

    fn statement(&mut self, depth: usize) {
        let start = self.at;
        let mut brackets = 0usize;
        while let Some(piece) = self.pieces.get(self.at) {
            match piece.token {
                Token::Char('(' | '[') => brackets += 1,
                Token::Char(')' | ']') => brackets = brackets.saturating_sub(1),
                Token::Char('{' | '}' | ';') if brackets == 0 => break,
                _ => {}
            }
            self.at += 1;
        }
        let pieces = trimmed(&self.pieces[start..self.at]).to_vec();
        let has_block = self.is('{');
        let is_at_rule = pieces.first().is_some_and(|piece| piece.token == Token::AtKeyword);
        let doc = if is_at_rule {
            at_rule(self.css, &pieces)
        } else if has_block {
            selectors(self.css, &pieces, in_keyframes(self.css, start, &self.pieces))
        } else {
            declaration(self.css, &pieces)
        };
        let after = if !has_block { ";" } else if pieces.is_empty() { "{" } else { " {" };
        self.printer.print(depth, &Doc::All(vec![doc, text(after)]));
        if has_block {
            self.at += 1;
            self.block(depth + 1);
            self.printer.new_line(depth);
            self.printer.write("}");
        }
        if self.at < self.pieces.len() && (has_block || self.is(';')) {
            self.at += 1;
        }
    }
}

fn trimmed(mut pieces: &[Piece]) -> &[Piece] {
    while let Some((Piece { token: Token::Space, .. }, rest)) = pieces.split_first() {
        pieces = rest;
    }
    while let Some((Piece { token: Token::Space, .. }, rest)) = pieces.split_last() {
        pieces = rest;
    }
    pieces
}
fn source<'a>(css: &'a str, pieces: &[Piece]) -> &'a str {
    match (pieces.first(), pieces.last()) {
        (Some(first), Some(last)) => &css[first.from..last.to],
        _ => "",
    }
}
fn has_comment(pieces: &[Piece]) -> bool {
    pieces.iter().any(|piece| matches!(piece.token, Token::Comment(_)))
}
/// The pieces between the commas that are in no brackets.
fn split_commas(pieces: &[Piece]) -> Vec<&[Piece]> {
    let mut depth = 0usize;
    let parts = pieces.split(|piece| {
        match piece.token {
            Token::Char('(' | '[' | '{') => depth += 1,
            Token::Char(')' | ']' | '}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && piece.token == Token::Char(',')
    });
    parts.map(trimmed).collect()
}
/// The place of the bracket that closes the one at `open`.
fn closing(pieces: &[Piece], open: usize) -> usize {
    let mut depth = 0usize;
    for (at, piece) in pieces.iter().enumerate().skip(open) {
        match piece.token {
            Token::Char('(' | '[' | '{') => depth += 1,
            Token::Char(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
    }
    pieces.len()
}

/// In double quotes, unless that needs more backslashes.
fn quoted(string: &str) -> String {
    let Some(inside) = string.strip_prefix('\'').and_then(|string| string.strip_suffix('\'')) else { return string.to_owned() };
    if inside.contains('"') { string.to_owned() } else { format!("\"{}\"", inside.replace("\\'", "'")) }
}
/// `+.50e3PX` as `+0.5e3px`.
fn number(css: &str, piece: Piece, unit: usize) -> String {
    let (digits, unit) = (css[piece.from..unit].to_ascii_lowercase(), &css[unit..piece.to]);
    let sign = &digits[..digits.len() - digits.trim_start_matches(['+', '-']).len()];
    let (value, power) = digits[sign.len()..].split_once('e').map_or((&digits[sign.len()..], None), |(value, power)| (value, Some(power)));
    let (whole, part) = value.split_once('.').unwrap_or((value, ""));
    let part = part.trim_end_matches('0');
    let mut out = format!("{sign}{}", if whole.is_empty() { "0" } else { whole });
    if !part.is_empty() {
        out = format!("{out}.{part}");
    }
    if let Some(power) = power {
        out = format!("{out}e{}", power.trim_start_matches('+'));
    }
    let lower = unit.to_ascii_lowercase();
    out + match lower.as_str() {
        "q" => "Q",
        "hz" => "Hz",
        "khz" => "kHz",
        "em" | "rem" | "ex" | "rex" | "cap" | "rcap" | "ch" | "rch" | "ic" | "ric" | "lh" | "rlh" | "vw" | "svw" | "lvw" | "dvw" | "vh"
        | "svh" | "lvh" | "dvh" | "vi" | "vb" | "vmin" | "vmax" | "cm" | "mm" | "in" | "pt" | "pc" | "px" | "deg" | "grad" | "rad"
        | "turn" | "s" | "ms" | "dpi" | "dpcm" | "dppx" | "x" | "cqw" | "cqh" | "cqi" | "cqb" | "cqmin" | "cqmax" | "fr" => &lower,
        _ => unit,
    }
}

// Declarations

fn declaration(css: &str, pieces: &[Piece]) -> Doc {
    let Some(colon) = pieces.iter().position(|piece| piece.token == Token::Char(':')) else { return text(source(css, pieces)) };
    let name = source(css, trimmed(&pieces[..colon]));
    let is_variable = name.starts_with("--");
    let name = if is_variable { name.to_owned() } else { name.to_ascii_lowercase() };
    let mut value = trimmed(&pieces[colon + 1..]);
    if value.is_empty() {
        return text(format!("{name}:"));
    }
    if has_comment(value) || value[0].token == Token::Char('{') || source(css, value).starts_with("progid:") {
        return text(format!("{name}: {}", source(css, value)));
    }
    if name == "unicode-range" {
        let mut docs = Vec::new();
        for range in split_commas(value) {
            if let Some(Doc::Text(last)) = docs.last_mut() {
                last.push(',');
                docs.push(Doc::Line);
            }
            docs.push(text(source(css, range)));
        }
        return Doc::All(vec![text("unicode-range: "), indent(group(Doc::All(vec![Doc::SoftLine, Doc::Fill(docs)])))]);
    }
    let mut important = None;
    if let Some(at) = value.iter().rposition(|piece| piece.token == Token::Char('!')) {
        important = Some(text(format!(" !{}", source(css, trimmed(&value[at + 1..])).to_ascii_lowercase())));
        value = trimmed(&value[..at]);
    }
    let is_grid = matches!(
        &*name,
        "grid" | "grid-area" | "grid-template" | "grid-template-areas" | "grid-template-columns" | "grid-template-rows"
    );
    let words = Words { css, is_grid, is_math: false };
    let parts = split_commas(value);
    let value = if parts.len() == 1 {
        words.doc(parts[0])
    } else {
        let is_list = !is_variable && parts.iter().any(|part| words.count(part) > 1);
        let last = parts.len() - 1;
        let mut docs = Vec::new();
        for (at, part) in parts.into_iter().enumerate() {
            let doc = words.doc(part);
            docs.push(if at < last { Doc::All(vec![doc, text(",")]) } else { doc });
            if at < last {
                docs.push(if is_list { Doc::HardLine } else { Doc::Line });
            }
        }
        if is_list {
            docs.insert(0, Doc::HardLine);
            indent(Doc::All(docs))
        } else {
            indent(group(Doc::All(vec![Doc::SoftLine, Doc::Fill(docs)])))
        }
    };
    let mut docs = vec![text(format!("{name}: ")), value];
    docs.extend(important);
    Doc::All(docs)
}

#[derive(Clone, Copy)]
struct Words<'a> {
    css: &'a str,
    is_grid: bool,
    /// `calc()` and its like: `+ - * /` stand between spaces.
    is_math: bool,
}

impl Words<'_> {
    /// How many there are, with operators.
    fn count(&self, pieces: &[Piece]) -> usize {
        let (mut count, mut at) = (0, 0);
        while at < pieces.len() {
            at = match pieces[at].token {
                Token::Space => {
                    at += 1;
                    continue;
                }
                Token::Function => closing(pieces, at + 1) + 1,
                Token::Char('(' | '[') => closing(pieces, at) + 1,
                _ => at + 1,
            };
            count += 1;
        }
        count
    }

    fn doc(&self, pieces: &[Piece]) -> Doc {
        let mut docs: Vec<Doc> = Vec::new();
        let mut word: Vec<Doc> = Vec::new();
        let mut breaks = false;
        let mut at = 0;
        let mut word_start = pieces.first().map_or(0, |piece| piece.from);
        let finish = |word: &mut Vec<Doc>, docs: &mut Vec<Doc>, between: Doc| {
            if !word.is_empty() {
                docs.push(Doc::All(std::mem::take(word)));
                docs.push(between);
            }
        };
        while let Some(piece) = pieces.get(at) {
            let written = &self.css[piece.from..piece.to];
            match piece.token {
                Token::Space => {
                    let new_line = self.is_grid && self.css[word_start..piece.to].contains('\n');
                    word_start = piece.to;
                    breaks |= new_line;
                    finish(&mut word, &mut docs, if new_line { Doc::HardLine } else if self.is_grid { text(" ") } else { Doc::Line });
                }
                Token::Function => {
                    let end = closing(pieces, at + 1);
                    word.push(self.function(written, &pieces[at + 2..end.min(pieces.len())]));
                    at = end;
                }
                Token::Char('(') => {
                    let end = closing(pieces, at);
                    word.push(self.arguments("", &pieces[at + 1..end.min(pieces.len())]));
                    at = end;
                }
                Token::Char('[') => {
                    let end = closing(pieces, at).min(pieces.len() - 1);
                    word.push(text(source(self.css, &pieces[at..=end]).split_whitespace().collect::<Vec<_>>().join(" ")));
                    at = end;
                }
                Token::Char(operator @ ('+' | '-' | '*' | '/')) if self.is_math => {
                    // It stays with what stands before it.
                    if word.is_empty() && docs.pop().is_some() {
                        word.extend(docs.pop());
                    }
                    word.push(text(if word.is_empty() { operator.to_string() } else { format!(" {operator}") }));
                    finish(&mut word, &mut docs, Doc::Line);
                }
                Token::Number(unit) => {
                    // `1px+2px` has no operator, but two numbers.
                    word.push(text(number(self.css, *piece, unit)));
                }
                Token::Str => word.push(text(quoted(written))),
                Token::Hash => word.push(text(written.to_ascii_lowercase())),
                _ => word.push(text(written)),
            }
            at += 1;
        }
        if !word.is_empty() {
            docs.push(Doc::All(word));
        } else {
            docs.pop();
        }
        if docs.len() == 1 {
            return docs.remove(0);
        }
        if breaks {
            docs.insert(0, Doc::HardLine);
        }
        if self.is_grid {
            return indent(Doc::All(docs));
        }
        group(indent(Doc::Fill(docs)))
    }
    fn function(&self, name: &str, inside: &[Piece]) -> Doc {
        if name.eq_ignore_ascii_case("url") {
            let inside = trimmed(inside);
            let address = source(self.css, inside);
            let address = if inside.len() == 1 && inside[0].token == Token::Str { quoted(address) } else { address.to_owned() };
            return text(format!("{name}({address})"));
        }
        let lower = name.to_ascii_lowercase();
        let is_math = self.is_math && lower != "var"
            || matches!(&*lower, "calc" | "clamp" | "max" | "min" | "round" | "mod" | "rem" | "sin" | "cos" | "tan" | "pow" | "sqrt" | "hypot" | "abs" | "sign");
        Words { is_math, is_grid: false, ..*self }.arguments(name, inside)
    }
    fn arguments(&self, name: &str, inside: &[Piece]) -> Doc {
        let words = Words { is_grid: false, ..*self };
        if trimmed(inside).is_empty() {
            return text(format!("{name}()"));
        }
        let parts = split_commas(inside);
        let last = parts.len() - 1;
        let mut docs = vec![Doc::SoftLine];
        for (at, part) in parts.into_iter().enumerate() {
            docs.push(words.doc(part));
            if at < last {
                docs.push(text(","));
                docs.push(Doc::Line);
            }
        }
        group(Doc::All(vec![text(format!("{name}(")), indent(Doc::All(docs)), Doc::SoftLine, text(")")]))
    }
}

// Rules

fn in_keyframes(css: &str, start: usize, pieces: &[Piece]) -> bool {
    let mut depth = 0usize;
    for at in (0..start).rev() {
        match pieces[at].token {
            Token::Char('}') => depth += 1,
            Token::Char('{') if depth > 0 => depth -= 1,
            Token::Char('{') => {
                let before = pieces[..at].iter().rposition(|piece| matches!(piece.token, Token::Char('{' | '}' | ';')) || piece.token == Token::AtKeyword);
                return before.is_some_and(|at| {
                    let word = &css[pieces[at].from..pieces[at].to];
                    pieces[at].token == Token::AtKeyword && word.to_ascii_lowercase().ends_with("keyframes")
                });
            }
            _ => {}
        }
    }
    false
}

fn selectors(css: &str, pieces: &[Piece], is_keyframe: bool) -> Doc {
    if has_comment(pieces) {
        return text(source(css, pieces));
    }
    let mut docs = Vec::new();
    for part in split_commas(pieces) {
        if !docs.is_empty() {
            docs.extend([text(","), Doc::HardLine]);
        }
        if is_keyframe {
            docs.push(text(source(css, part).to_ascii_lowercase()));
        } else {
            docs.push(selector(css, part));
        }
    }
    Doc::All(docs)
}
/// How many parts it has: names, conditions, and what stands between them.
fn part_count(pieces: &[Piece]) -> usize {
    let (mut count, mut at) = (0, 0);
    while let Some(piece) = pieces.get(at) {
        let before = at.checked_sub(1).map(|at| pieces[at].token);
        let is_combinator = |token: Option<Token>| matches!(token, Some(Token::Char('>' | '+' | '~')));
        count += usize::from(match piece.token {
            Token::Space => !is_combinator(before) && !is_combinator(pieces.get(at + 1).map(|piece| piece.token)),
            Token::Char(':') | Token::Name | Token::Function => !matches!(before, Some(Token::Char(':' | '.'))),
            _ => true,
        });
        at = match piece.token {
            Token::Function => closing(pieces, at + 1),
            Token::Char('[') => closing(pieces, at),
            _ => at,
        } + 1;
    }
    count
}
fn selector(css: &str, pieces: &[Piece]) -> Doc {
    let docs = Doc::All(selector_parts(css, pieces));
    group(if part_count(pieces) > 2 { indent(docs) } else { docs })
}
fn selector_parts(css: &str, pieces: &[Piece]) -> Vec<Doc> {
    let mut docs: Vec<Doc> = Vec::new();
    let mut at = 0;
    let mut after_combinator = true;
    while let Some(piece) = pieces.get(at) {
        let written = &css[piece.from..piece.to];
        let starts = std::mem::replace(&mut after_combinator, false);
        match piece.token {
            Token::Space => {
                let next = pieces.get(at + 1).map(|piece| piece.token);
                if starts || matches!(next, Some(Token::Char('>' | '+' | '~'))) {
                    after_combinator = starts;
                } else {
                    docs.push(Doc::Line);
                    after_combinator = true;
                }
            }
            Token::Char(combinator @ ('>' | '+' | '~')) => {
                if !docs.is_empty() {
                    docs.push(Doc::Line);
                }
                docs.push(text(format!("{combinator} ")));
                after_combinator = true;
            }
            Token::Char('[') => {
                let end = closing(pieces, at).min(pieces.len() - 1);
                docs.push(text(attribute(css, &pieces[at..=end])));
                at = end;
            }
            Token::Char(':') => docs.push(text(":")),
            Token::Function => {
                let end = closing(pieces, at + 1);
                let inside = trimmed(&pieces[at + 2..end.min(pieces.len())]);
                let name = written.to_ascii_lowercase();
                if name.starts_with("nth-") {
                    docs.push(text(format!("{name}({})", nth(source(css, inside)))));
                } else {
                    let mut args = vec![Doc::SoftLine];
                    for (index, part) in split_commas(inside).into_iter().enumerate() {
                        if index > 0 {
                            args.extend([text(","), Doc::Line]);
                        }
                        args.push(selector(css, part));
                    }
                    docs.push(group(Doc::All(vec![text(format!("{name}(")), indent(Doc::All(args)), Doc::SoftLine, text(")")])));
                }
                at = end;
            }
            Token::Name if at > 0 && pieces[at - 1].token == Token::Char(':') => docs.push(text(written.to_ascii_lowercase())),
            _ => docs.push(text(written)),
        }
        at += 1;
    }
    docs
}
fn nth(value: &str) -> String {
    let (formula, of) = value.split_once(" of ").map_or((value, None), |(formula, of)| (formula, Some(of)));
    let formula: String = formula.to_ascii_lowercase().split_whitespace().collect();
    let mut out = String::new();
    for (at, c) in formula.char_indices() {
        if at > 0 && matches!(c, '+' | '-') && formula[..at].contains('n') {
            out += &format!(" {c} ");
        } else {
            out.push(c);
        }
    }
    of.map_or(out.clone(), |of| format!("{out} of {}", of.trim()))
}
/// `[name=value i]` with quotes around the value.
fn attribute(css: &str, pieces: &[Piece]) -> String {
    let inside = trimmed(&pieces[1..pieces.len() - 1]);
    let Some(equals) = inside.iter().position(|piece| piece.token == Token::Char('=')) else { return format!("[{}]", source(css, inside)) };
    let name: String = source(css, &inside[..=equals]).split_whitespace().collect();
    let value = trimmed(&inside[equals + 1..]);
    let split = value.iter().position(|piece| piece.token == Token::Space).unwrap_or(value.len());
    let (value, flag) = value.split_at(split);
    let value = match value {
        [Piece { token: Token::Str, .. }] => quoted(source(css, value)),
        value => format!("\"{}\"", source(css, value)),
    };
    let flag = source(css, trimmed(flag));
    if flag.is_empty() { format!("[{name}{value}]") } else { format!("[{name}{value} {flag}]") }
}

fn at_rule(css: &str, pieces: &[Piece]) -> Doc {
    let name = css[pieces[0].from..pieces[0].to].to_ascii_lowercase();
    let rest = trimmed(&pieces[1..]);
    if rest.is_empty() {
        return text(name);
    }
    let written = source(css, rest);
    if has_comment(rest) {
        return text(format!("{name} {written}"));
    }
    if name == "@supports" {
        let mut depth = 0usize;
        let words = rest.split(|piece| {
            match piece.token {
                Token::Char('(') => depth += 1,
                Token::Char(')') => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && piece.token == Token::Space
        });
        let mut docs = vec![text(format!("{name} "))];
        let words = words.flat_map(|word| [Doc::Line, text(query(css, word))]).skip(1).collect();
        docs.push(indent(Doc::Fill(words)));
        return group(Doc::All(docs));
    }
    let params = match &*name {
        "@media" | "@custom-media" | "@import" => query(css, rest),
        "@charset" => written.to_owned(),
        _ => written.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    text(format!("{name} {params}"))
}
fn query(css: &str, pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut functions: Vec<bool> = Vec::new();
    for (at, piece) in pieces.iter().enumerate() {
        let written = &css[piece.from..piece.to];
        match piece.token {
            Token::Space => {
                let next = pieces.get(at + 1).map(|piece| piece.token);
                if !out.ends_with([' ', '(']) && !matches!(next, Some(Token::Char(')' | ':' | ','))) {
                    out.push(' ');
                }
            }
            Token::Char(c @ (':' | ',')) => {
                out.push(c);
                if !matches!(functions.last(), Some(true)) || c == ',' {
                    out.push(' ');
                }
            }
            Token::Char('(') => {
                functions.push(at > 0 && pieces[at - 1].token == Token::Function && pieces[at - 1].to == piece.from);
                out.push('(');
            }
            Token::Char(')') => {
                functions.pop();
                out.push(')');
            }
            Token::Number(unit) => out += &number(css, *piece, unit),
            Token::Str => out += &quoted(written),
            Token::Name if !functions.is_empty() => out += &written.to_ascii_lowercase(),
            _ => out += written,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(css: &str) -> String {
        format_css(css, "  ", 2)
    }

    #[test]
    fn puts_every_declaration_on_a_line() {
        assert_eq!(format(".a{color:RED;margin:0 auto}"), ".a {\n  color: RED;\n  margin: 0 auto;\n}\n");
        assert_eq!(format(".b .c,#d{top:0}"), ".b .c,\n#d {\n  top: 0;\n}\n");
    }

    #[test]
    fn indents_what_stands_inside() {
        assert_eq!(
            format("@media (max-width:600px){.a{color:#00f8}}"),
            "@media (max-width: 600px) {\n  .a {\n    color: #00f8;\n  }\n}\n"
        );
    }

    #[test]
    fn leaves_what_is_tidy_alone() {
        let tidy = "/* mine */\n.a {\n  color: red;\n}\n\n.b {\n  top: 1px;\n}\n";
        assert_eq!(format(tidy), tidy);
    }
}
