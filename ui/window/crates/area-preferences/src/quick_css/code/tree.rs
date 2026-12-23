// SPDX-License-Identifier: AGPL-3.0-or-later

//! What stands where in the CSS, with the names of the grammar that the original editor reads
//! (`@lezer/css`), and what is wrong with it.

use super::tokens::{tokens, Piece, Token};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    StyleSheet,
    RuleSet,
    /// One of the selectors between the commas of a rule.
    Selector,
    AtRule,
    Block,
    KeyframeList,
    Declaration,
    PropertyName,
    VariableName,
    AtKeyword,
    KeyframeName,
    KeyframeRangeName,
    TagName,
    ClassName,
    IdName,
    PseudoClassName,
    AttributeName,
    AttributeSelector,
    KeywordQuery,
    FeatureName,
    ValueName,
    NumberLiteral,
    Unit,
    ColorLiteral,
    StringLiteral,
    ParenthesizedContent,
    CallExpression,
    Callee,
    CallTag,
    QueryCallee,
    ArgList,
    Important,
    Comment,
    Operator,
    /// Brackets, commas, colons and semicolons.
    Punctuation,
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub kind: Kind,
    pub from: usize,
    pub to: usize,
    pub parent: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    Unknown,
    StrayBrace,
    OpenBlock,
    OpenString,
    MissingSemicolon,
    MissingColon,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Problem {
    pub fault: Fault,
    pub from: usize,
    pub to: usize,
}

/// Each node stands after the one it is in. The first is the whole sheet.
#[derive(Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub problems: Vec<Problem>,
}

impl Tree {
    pub fn parse(text: &str) -> Tree {
        let mut parser = Parser { text, pieces: tokens(text), at: 0, tree: Tree::default(), open: Vec::new() };
        parser.start(Kind::StyleSheet, 0);
        parser.block_content(true);
        parser.end(text.len());
        parser.tree
    }

    /// The innermost node that holds the text on that side of the place.
    pub fn at(&self, pos: usize, before: bool) -> usize {
        let mut found = 0;
        for (index, node) in self.nodes.iter().enumerate().skip(1) {
            if node.from > pos {
                break;
            }
            if if before { node.from < pos && pos <= node.to } else { node.from <= pos && pos < node.to } {
                found = index;
            }
        }
        found
    }
    /// The node and those it is in.
    pub fn up(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let mut next = Some(index);
        std::iter::from_fn(move || {
            let now = next?;
            next = (now > 0).then(|| self.nodes[now].parent);
            Some(now)
        })
    }
    pub fn child(&self, index: usize, kind: Kind) -> Option<usize> {
        self.children(index).find(|child| self.nodes[*child].kind == kind)
    }
    pub fn children(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let end = self.nodes[index].to;
        let inside = (index + 1..self.nodes.len()).take_while(move |child| self.nodes[*child].from < end);
        inside.filter(move |child| self.nodes[*child].parent == index)
    }
    pub fn kind(&self, index: usize) -> Kind {
        self.nodes[index].kind
    }
    pub fn text<'a>(&self, index: usize, text: &'a str) -> &'a str {
        &text[self.nodes[index].from..self.nodes[index].to]
    }
    /// The braces of a block hold declarations.
    pub fn block(&self, index: usize) -> Option<usize> {
        self.child(index, Kind::Block).or_else(|| self.child(index, Kind::KeyframeList))
    }
}

struct Parser<'a> {
    text: &'a str,
    pieces: Vec<Piece>,
    at: usize,
    tree: Tree,
    open: Vec<usize>,
}

impl Parser<'_> {
    fn start(&mut self, kind: Kind, from: usize) {
        let parent = self.open.last().copied().unwrap_or(0);
        self.open.push(self.tree.nodes.len());
        self.tree.nodes.push(Node { kind, from, to: from, parent });
    }
    fn end(&mut self, to: usize) {
        if let Some(index) = self.open.pop() {
            self.tree.nodes[index].to = to;
        }
    }
    fn leaf(&mut self, kind: Kind, from: usize, to: usize) {
        self.start(kind, from);
        self.end(to);
    }
    /// The piece as one node; goes on to the next.
    fn take(&mut self, kind: Kind) {
        let Piece { from, to, .. } = self.pieces[self.at];
        self.leaf(kind, from, to);
        self.at += 1;
    }
    fn problem(&mut self, fault: Fault, from: usize, to: usize) {
        self.tree.problems.push(Problem { fault, from, to });
    }
    fn wrong(&mut self) {
        let Piece { token, from, to } = self.pieces[self.at];
        self.problem(if token == Token::OpenQuote { Fault::OpenString } else { Fault::Unknown }, from, to);
        self.at += 1;
    }

    /// The next piece that means something; comments on the way become nodes.
    fn peek(&mut self) -> Option<Piece> {
        loop {
            let piece = *self.pieces.get(self.at)?;
            match piece.token {
                Token::Space => self.at += 1,
                Token::Comment(_) => self.take(Kind::Comment),
                _ => return Some(piece),
            }
        }
    }
    /// The end of what was read last.
    fn last_end(&self) -> usize {
        let before = self.pieces[..self.at].iter().rev();
        let mut before = before.filter(|piece| !matches!(piece.token, Token::Space | Token::Comment(_)));
        before.next().map_or(0, |piece| piece.to)
    }
    /// From here to the end of the statement: what ends it (`{`, `;` or `}`), and the piece it is.
    fn ending(&self) -> Option<(char, usize)> {
        let mut depth = 0;
        for (index, piece) in self.pieces.iter().enumerate().skip(self.at) {
            match piece.token {
                Token::Char('(' | '[') => depth += 1,
                Token::Char(')' | ']') => depth -= 1,
                Token::Char('}') => return Some(('}', index)),
                Token::Char(c @ ('{' | ';')) if depth <= 0 => return Some((c, index)),
                _ => {}
            }
        }
        None
    }

    fn block(&mut self, kind: Kind) {
        let Some(Piece { from, to, .. }) = self.peek() else { return };
        self.start(kind, from);
        self.take(Kind::Punctuation);
        if kind == Kind::KeyframeList {
            self.keyframes();
        } else {
            self.block_content(false);
        }
        match self.peek() {
            Some(end) => {
                self.take(Kind::Punctuation);
                self.end(end.to);
            }
            None => {
                self.problem(Fault::OpenBlock, from, to);
                self.end(self.text.len());
            }
        }
    }

    /// Up to the brace that closes the block, or the end of the text.
    fn block_content(&mut self, top: bool) {
        while let Some(piece) = self.peek() {
            match piece.token {
                Token::Char('}') if top => {
                    self.problem(Fault::StrayBrace, piece.from, piece.to);
                    self.at += 1;
                }
                Token::Char('}') => return,
                Token::Char(';') if top => self.wrong(),
                Token::Char(';') => self.take(Kind::Punctuation),
                Token::AtKeyword => self.at_rule(),
                Token::Name | Token::Variable if !top && self.is_declaration(piece.token) => self.declaration(),
                _ => self.rule(top),
            }
        }
    }

    /// `name:` that is no selector as in `a:hover { }`.
    fn is_declaration(&self, token: Token) -> bool {
        let mut after = self.pieces[self.at + 1..].iter().map(|piece| piece.token);
        let next = after.find(|token| !matches!(token, Token::Space | Token::Comment(_)));
        if next != Some(Token::Char(':')) {
            return false;
        }
        let spaced = matches!(after.next(), Some(Token::Space) | None);
        token == Token::Variable || spaced || self.ending().is_none_or(|(end, _)| end != '{')
    }

    fn declaration(&mut self) {
        let first = self.pieces[self.at];
        self.start(Kind::Declaration, first.from);
        self.take(if first.token == Token::Variable { Kind::VariableName } else { Kind::PropertyName });
        self.peek();
        self.take(Kind::Punctuation);
        let braces = first.token == Token::Variable;
        // Where each value starts and ends.
        let mut values: Vec<(usize, usize)> = Vec::new();
        while let Some(piece) = self.peek() {
            match piece.token {
                Token::Char(';' | '}') => break,
                Token::Char(',') => self.take(Kind::Punctuation),
                Token::Char(':') => {
                    let before = values.len().checked_sub(2).map(|index| values[index]);
                    match before.filter(|(_, to)| self.text[*to..piece.from].contains('\n')) {
                        Some((from, to)) => self.problem(Fault::MissingSemicolon, from, to),
                        None => self.problem(Fault::Unknown, piece.from, piece.to),
                    }
                    self.at += 1;
                    self.skip_statement();
                    break;
                }
                Token::Char('!') => {
                    self.start(Kind::Important, piece.from);
                    self.at += 1;
                    match self.peek().filter(|word| self.text[word.from..word.to].eq_ignore_ascii_case("important")) {
                        Some(word) => {
                            self.at += 1;
                            self.end(word.to);
                        }
                        None => {
                            self.problem(Fault::Unknown, piece.from, piece.to);
                            self.end(piece.to);
                        }
                    }
                }
                Token::Char('{') if !braces => {
                    self.wrong();
                    self.skip_statement();
                    break;
                }
                _ => {
                    self.value();
                    values.push((piece.from, self.last_end()));
                }
            }
        }
        self.end(self.last_end());
    }

    /// Up to what ends the statement, which stays.
    fn skip_statement(&mut self) {
        while self.peek().is_some_and(|piece| !matches!(piece.token, Token::Char(';' | '}'))) {
            self.at += 1;
        }
    }

    fn value(&mut self) {
        let Piece { token, from, to } = self.pieces[self.at];
        match token {
            Token::Name => self.take(Kind::ValueName),
            Token::Variable => self.take(Kind::VariableName),
            Token::Number(unit) => {
                self.start(Kind::NumberLiteral, from);
                if unit < to {
                    self.leaf(Kind::Unit, unit, to);
                }
                self.at += 1;
                self.end(to);
            }
            Token::Str => self.take(Kind::StringLiteral),
            Token::Hash if is_hex_color(&self.text[from..to]) => self.take(Kind::ColorLiteral),
            Token::Function => self.call(),
            Token::Char('(' | '[' | '{') => self.in_brackets(Parser::value),
            Token::Char('+' | '-' | '*' | '/') => self.take(Kind::Operator),
            Token::Char('.') => self.at += 1,
            _ => self.wrong(),
        }
    }

    /// The bracket here, its content and the one that closes it.
    fn in_brackets(&mut self, content: fn(&mut Self)) {
        let close = match self.pieces[self.at].token {
            Token::Char('(') => ')',
            Token::Char('[') => ']',
            _ => '}',
        };
        self.take(Kind::Punctuation);
        while let Some(piece) = self.peek() {
            match piece.token {
                Token::Char(c) if c == close => return self.take(Kind::Punctuation),
                Token::Char('}') => break,
                Token::Char(';') if close == ')' => break,
                Token::Char(',' | ':' | ';') => self.take(Kind::Punctuation),
                _ => content(self),
            }
        }
        let at = self.last_end();
        self.problem(Fault::Unknown, at.saturating_sub(1), at);
    }

    fn call(&mut self) {
        let Piece { from, to, .. } = self.pieces[self.at];
        self.start(Kind::CallExpression, from);
        if ["url", "url-prefix", "domain", "regexp"].contains(&&self.text[from..to]) {
            self.take(Kind::CallTag);
            self.take(Kind::Punctuation);
            self.address();
        } else {
            self.take(Kind::Callee);
            self.start(Kind::ArgList, to);
            self.in_brackets(Parser::value);
            self.end(self.last_end());
        }
        self.end(self.last_end());
    }
    /// What stands in `url( )` without quotes is one piece.
    fn address(&mut self) {
        while self.pieces.get(self.at).is_some_and(|piece| piece.token == Token::Space) {
            self.at += 1;
        }
        let Some(first) = self.pieces.get(self.at).copied() else { return };
        if first.token == Token::Str {
            self.take(Kind::StringLiteral);
        } else if first.token != Token::Char(')') {
            let end = self.text[first.from..].find([')', '\n']).map_or(self.text.len(), |end| first.from + end);
            self.leaf(Kind::ParenthesizedContent, first.from, end);
            // A comment or string may reach further than the bracket.
            let mut rest = tokens(&self.text[end..]);
            for piece in &mut rest {
                piece.from += end;
                piece.to += end;
                if let Token::Number(unit) = &mut piece.token {
                    *unit += end;
                }
            }
            if self.pieces.iter().skip(self.at).any(|piece| piece.from == end) {
                while self.pieces[self.at].from < end {
                    self.at += 1;
                }
            } else {
                self.pieces.truncate(self.at);
                self.pieces.extend(rest);
            }
        }
        match self.peek() {
            Some(Piece { token: Token::Char(')'), .. }) => self.take(Kind::Punctuation),
            _ => self.problem(Fault::Unknown, first.from, first.to),
        }
    }

    fn rule(&mut self, top: bool) {
        let first = self.pieces[self.at];
        let ending = self.ending();
        self.start(Kind::RuleSet, first.from);
        self.start(Kind::Selector, first.from);
        let faults = self.tree.problems.len();
        while let Some(piece) = self.peek() {
            match piece.token {
                Token::Char('{' | '}' | ';') => break,
                Token::Char(',') => {
                    self.end(self.last_end());
                    self.take(Kind::Punctuation);
                    let next = self.peek().map_or(piece.to, |next| next.from);
                    self.start(Kind::Selector, next);
                }
                _ => self.selector_part(),
            }
        }
        self.end(self.last_end());
        let end = self.last_end();
        match ending {
            Some(('{', _)) => self.block(Kind::Block),
            _ if self.tree.problems.len() > faults => {}
            Some((';', _)) if !top => {
                let line = self.text[first.from..].find('\n').map_or(self.text.len(), |line| first.from + line);
                self.problem(Fault::MissingColon, first.from, line);
            }
            Some((_, index)) => {
                let Piece { from, to, .. } = self.pieces[index];
                self.problem(Fault::Unknown, from, to);
            }
            // Text of which the line is not done yet.
            None => self.problem(Fault::Unknown, first.from, end),
        }
        self.end(self.last_end());
    }

    fn selector_part(&mut self) {
        let Piece { token, from, .. } = self.pieces[self.at];
        let next = self.pieces.get(self.at + 1).map(|piece| piece.token);
        match token {
            Token::Name | Token::Variable => self.take(Kind::TagName),
            Token::Hash => self.leaf_after_first(Kind::IdName),
            Token::Char('.') if matches!(next, Some(Token::Name | Token::Variable | Token::Function)) => {
                self.at += 1;
                self.take(Kind::ClassName);
            }
            Token::Char('.') => self.wrong(),
            Token::Char(':') => {
                self.take(Kind::Punctuation);
                if next == Some(Token::Char(':')) {
                    self.take(Kind::Punctuation);
                }
                match self.pieces.get(self.at).map(|piece| piece.token) {
                    Some(Token::Name) => self.take(Kind::PseudoClassName),
                    Some(Token::Function) => {
                        self.take(Kind::PseudoClassName);
                        self.start(Kind::ArgList, self.pieces[self.at].from);
                        self.in_brackets(Parser::selector_part);
                        self.end(self.last_end());
                    }
                    _ => self.problem(Fault::Unknown, from, self.last_end()),
                }
            }
            Token::Char('[') => {
                self.start(Kind::AttributeSelector, from);
                self.in_brackets(Parser::attribute_part);
                self.end(self.last_end());
            }
            Token::Char('*' | '&' | '>' | '+' | '~' | '|') => self.take(Kind::Operator),
            // `nth-child(2n + 1)`, and the steps of keyframes.
            Token::Number(_) | Token::Str => self.value(),
            Token::Char('(') => self.in_brackets(Parser::selector_part),
            _ => self.wrong(),
        }
    }
    fn leaf_after_first(&mut self, kind: Kind) {
        let Piece { from, to, .. } = self.pieces[self.at];
        self.leaf(kind, from, to);
        self.at += 1;
    }
    fn attribute_part(&mut self) {
        let named = self.open.last().is_some_and(|open| self.tree.child_of_last(*open, Kind::AttributeName));
        match self.pieces[self.at].token {
            Token::Name | Token::Variable if named => self.take(Kind::ValueName),
            Token::Name | Token::Variable => self.take(Kind::AttributeName),
            Token::Str => self.take(Kind::StringLiteral),
            Token::Number(_) => self.value(),
            Token::Char('=' | '~' | '^' | '|' | '*' | '$') => self.take(Kind::Operator),
            _ => self.wrong(),
        }
    }

    fn at_rule(&mut self) {
        let Piece { from, to, .. } = self.pieces[self.at];
        let keyframes = self.text[from..to].ends_with("keyframes");
        self.start(Kind::AtRule, from);
        self.take(Kind::AtKeyword);
        loop {
            let Some(piece) = self.peek() else {
                self.problem(Fault::Unknown, from, to);
                break;
            };
            match piece.token {
                Token::Char(';') => {
                    self.take(Kind::Punctuation);
                    break;
                }
                Token::Char('{') => {
                    self.block(if keyframes { Kind::KeyframeList } else { Kind::Block });
                    break;
                }
                Token::Char('}') => {
                    self.problem(Fault::Unknown, from, to);
                    break;
                }
                Token::Char(',') => self.take(Kind::Punctuation),
                Token::Name | Token::Str if keyframes => self.take(Kind::KeyframeName),
                _ => self.query_part(),
            }
        }
        self.end(self.last_end());
    }
    fn query_part(&mut self) {
        let Piece { token, from, to } = self.pieces[self.at];
        let in_brackets = self.at > 0 && self.pieces[self.at - 1].token == Token::Char('(');
        match token {
            Token::Name if ["and", "or"].contains(&&self.text[from..to]) => self.take(Kind::Operator),
            Token::Name | Token::Variable if in_brackets => self.take(Kind::FeatureName),
            Token::Name => self.take(Kind::KeywordQuery),
            Token::Function if ["url", "var", "calc"].contains(&&self.text[from..to]) => self.call(),
            Token::Function => {
                self.take(Kind::QueryCallee);
                self.start(Kind::ArgList, to);
                self.in_brackets(Parser::query_part);
                self.end(self.last_end());
            }
            Token::Char('(') => self.in_brackets(Parser::query_part),
            Token::Char('<' | '>' | '=' | '&' | '~' | '*') => self.take(Kind::Operator),
            Token::Char('.' | ':' | '[') | Token::Hash if token != Token::Char('.') || in_brackets => self.selector_part(),
            _ => self.value(),
        }
    }

    fn keyframes(&mut self) {
        while let Some(piece) = self.peek() {
            match piece.token {
                Token::Char('}') => return,
                Token::Char('{') => self.block(Kind::Block),
                Token::Char(',') => self.take(Kind::Punctuation),
                Token::Name => self.take(Kind::KeyframeRangeName),
                Token::Number(_) => self.value(),
                _ => self.wrong(),
            }
        }
    }
}

impl Tree {
    /// While `open` is still being read.
    fn child_of_last(&self, open: usize, kind: Kind) -> bool {
        self.nodes[open..].iter().any(|node| node.parent == open && node.kind == kind)
    }
}

pub fn is_hex_color(text: &str) -> bool {
    matches!(text.len(), 4 | 5 | 7 | 9) && text[1..].bytes().all(|digit| digit.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faults(text: &str) -> Vec<(Fault, &str)> {
        Tree::parse(text).problems.iter().map(|problem| (problem.fault, &text[problem.from..problem.to])).collect()
    }
    fn found(text: &str, kind: Kind) -> Vec<&str> {
        let tree = Tree::parse(text);
        (0..tree.nodes.len()).filter(|index| tree.kind(*index) == kind).map(|index| tree.text(index, text)).collect()
    }

    #[test]
    fn good_css_has_no_problems() {
        for text in [
            "",
            "/* x */ a, .b > #c:not(.d, [e=\"f\"])::before { color: red !important; --x: { a: b }; width: calc(1px + 2%) }",
            "@media (max-width: 600px) and (width >= 3em), not print { :root { --a: 1; } }",
            "@import url(http://a.b/c?d=e) layer(x.y) supports(display: grid);\n@layer a, b.c;",
            "@keyframes spin { from, 20% { top: 0 } to { top: 1px; } }",
            ".a { &:hover { color: rgb(1 2 3 / 50%); } .b & { top: 0 } > c { left: -.5em } }",
            "@font-face { font-family: \"x\"; src: url(\"y\") format(woff2), local(z); }",
            ":nth-child(2n + 1) { grid-area: 1 / 2 / 3; transition: all .2s, top 1s }",
            "@supports (display: grid) { a { b: c } } @container side (width > 3px) { a { b: url() } }",
            "a{b:url(data:image/svg+xml;utf8,<svg>'/*x)}",
        ] {
            assert_eq!(faults(text), [], "{text}");
        }
    }

    #[test]
    fn faults_say_what_is_missing() {
        assert_eq!(faults(".a { color: red;"), [(Fault::OpenBlock, "{")]);
        assert_eq!(faults(".a { color: red; } }"), [(Fault::StrayBrace, "}")]);
        assert_eq!(faults(".a { color: red\n  width: 1px; }"), [(Fault::MissingSemicolon, "red")]);
        assert_eq!(faults(".a {\n  color red;\n}"), [(Fault::MissingColon, "color red;")]);
        assert_eq!(faults(".a { content: \"x; }").first(), Some(&(Fault::OpenString, "\"")));
    }

    #[test]
    fn nodes_have_the_names_of_the_grammar() {
        let text = ".a:hover, b { colour: var(--x, #fff); margin: 1.5em auto }";
        assert_eq!(found(text, Kind::ClassName), ["a"]);
        assert_eq!(found(text, Kind::Selector), [".a:hover", "b"]);
        assert_eq!(found(text, Kind::PseudoClassName), ["hover"]);
        assert_eq!(found(text, Kind::PropertyName), ["colour", "margin"]);
        assert_eq!(found(text, Kind::ArgList), ["(--x, #fff)"]);
        assert_eq!(found(text, Kind::ColorLiteral), ["#fff"]);
        assert_eq!(found(text, Kind::Unit), ["em"]);
        assert_eq!(found("[data-flx=\"a\" i]{}", Kind::AttributeName), ["data-flx"]);
        let tree = Tree::parse(text);
        let at = tree.at(text.find("auto").unwrap() + 4, true);
        assert_eq!(tree.up(at).map(|index| tree.kind(index)).collect::<Vec<_>>(), [
            Kind::ValueName, Kind::Declaration, Kind::Block, Kind::RuleSet, Kind::StyleSheet,
        ]);
    }

    #[test]
    fn any_start_of_a_text_can_be_read() {
        let text = "@media (a: b) { .c[d='é'] { --e: url(f'g) h(1px, \"i\\\"\") !important; } } /* j */ @k l;";
        for end in (0..=text.len()).filter(|end| text.is_char_boundary(*end)) {
            Tree::parse(&text[..end]);
            Tree::parse(&text[end..]);
        }
    }
}
