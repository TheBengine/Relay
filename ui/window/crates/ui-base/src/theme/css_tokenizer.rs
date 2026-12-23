// SPDX-License-Identifier: AGPL-3.0-or-later
// From @csstools/css-tokenizer 4.0.3 (dist/index.mjs)

//! CSS cut into tokens as the standard says. Places count bytes.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TokenType {
    Comment,
    AtKeyword,
    BadString,
    BadUrl,
    Cdc,
    Cdo,
    Colon,
    Comma,
    Delim,
    Dimension,
    Eof,
    Function,
    Hash,
    Ident,
    Number,
    Percentage,
    Semicolon,
    String,
    Url,
    Whitespace,
    OpenParen,
    CloseParen,
    OpenSquare,
    CloseSquare,
    OpenCurly,
    CloseCurly,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Token {
    pub kind: TokenType,
    pub from: usize,
    /// Behind its last character; the end of the text for the last token.
    pub to: usize,
    /// The name of a function, at-keyword or identifier, the text of a string or URL, without escapes.
    pub value: String,
}

fn is_newline(c: Option<char>) -> bool {
    matches!(c, Some('\n' | '\r' | '\u{c}'))
}
fn is_whitespace(c: Option<char>) -> bool {
    matches!(c, Some(' ' | '\t' | '\n' | '\r' | '\u{c}'))
}
fn is_digit(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit())
}
fn is_non_ascii_ident(c: char) -> bool {
    matches!(u32::from(c), 0 | 183 | 8204 | 8205 | 8255 | 8256 | 192..=214 | 216..=246 | 248..=893 | 895..=8191
        | 8304..=8591 | 11264..=12271 | 12289..=55295 | 63744..=64975 | 65008..=65533 | 65536..)
}
fn is_ident_start(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || is_non_ascii_ident(c))
}
fn is_ident(c: Option<char>) -> bool {
    is_ident_start(c) || is_digit(c) || c == Some('-')
}
fn is_non_printable(c: char) -> bool {
    matches!(u32::from(c), 0..=8 | 11 | 14..=31 | 127)
}

struct Tokenizer<'a> {
    css: &'a str,
    at: usize,
}

/// Every token of the text; the last one is always [`TokenType::Eof`].
pub fn tokenize(css: &str) -> Vec<Token> {
    let mut tokenizer = Tokenizer { css, at: 0 };
    let mut tokens = Vec::new();
    while tokenizer.at < css.len() {
        let from = tokenizer.at;
        let (kind, value) = tokenizer.next();
        tokens.push(Token { kind, from, to: tokenizer.at, value });
    }
    tokens.push(Token { kind: TokenType::Eof, from: css.len(), to: css.len(), value: String::new() });
    tokens
}

impl Tokenizer<'_> {
    fn rest(&self) -> &str {
        self.css.get(self.at..).unwrap_or_default()
    }
    /// The next three characters.
    fn peek(&self) -> [Option<char>; 3] {
        let mut chars = self.rest().chars();
        [chars.next(), chars.next(), chars.next()]
    }
    fn first(&self) -> Option<char> {
        self.rest().chars().next()
    }
    fn skip(&mut self, c: Option<char>) {
        self.at += c.map_or(0, char::len_utf8);
    }
    fn skip_newline(&mut self) {
        self.at += if self.rest().starts_with("\r\n") { 2 } else { 1 };
    }
    fn skip_whitespace(&mut self) {
        while is_whitespace(self.first()) {
            self.at += 1;
        }
    }
    fn skip_digits(&mut self) {
        while is_digit(self.first()) {
            self.at += 1;
        }
    }

    fn starts_ident(&self) -> bool {
        match self.peek() {
            [Some('-'), Some('-'), _] => true,
            [Some('-'), Some('\\'), third] => !is_newline(third),
            [Some('-'), second, _] => is_ident_start(second),
            [Some('\\'), second, _] => !is_newline(second),
            [first, ..] => is_ident_start(first),
        }
    }
    fn starts_number(&self) -> bool {
        match self.peek() {
            [Some('+' | '-'), Some('.'), third] => is_digit(third),
            [Some('+' | '-' | '.'), second, _] => is_digit(second),
            [first, ..] => is_digit(first),
        }
    }

    fn next(&mut self) -> (TokenType, String) {
        use TokenType::{AtKeyword, Cdc, Cdo, CloseCurly, CloseParen, CloseSquare, Colon, Comma, Comment, Delim, Hash};
        use TokenType::{OpenCurly, OpenParen, OpenSquare, Semicolon, Whitespace};
        let first = self.first();
        let kind = match first {
            Some('/') if self.rest().starts_with("/*") => {
                let end = self.rest().get(2..).and_then(|rest| rest.find("*/"));
                self.at = end.map_or(self.css.len(), |end| self.at + end + 4);
                return (Comment, String::new());
            }
            _ if is_ident_start(first) => return self.ident_like(),
            Some('0'..='9') => return self.number(),
            Some(',') => Comma,
            Some(':') => Colon,
            Some(';') => Semicolon,
            Some('(') => OpenParen,
            Some(')') => CloseParen,
            Some('[') => OpenSquare,
            Some(']') => CloseSquare,
            Some('{') => OpenCurly,
            Some('}') => CloseCurly,
            Some(quote @ ('"' | '\'')) => return self.string(quote),
            Some('#') => {
                self.at += 1;
                let [next, second, _] = self.peek();
                if is_ident(next) || (next == Some('\\') && !is_newline(second)) {
                    return (Hash, self.ident());
                }
                return (Delim, "#".into());
            }
            Some('+' | '.' | '-') if self.starts_number() => return self.number(),
            Some('-') if self.rest().starts_with("-->") => {
                self.at += 3;
                return (Cdc, String::new());
            }
            Some('-') if self.starts_ident() => return self.ident_like(),
            Some('<') if self.rest().starts_with("<!--") => {
                self.at += 4;
                return (Cdo, String::new());
            }
            Some('@') => {
                self.at += 1;
                return if self.starts_ident() { (AtKeyword, self.ident()) } else { (Delim, "@".into()) };
            }
            Some('\\') if self.starts_ident() => return self.ident_like(),
            _ if is_whitespace(first) => {
                self.skip_whitespace();
                return (Whitespace, String::new());
            }
            _ => Delim,
        };
        self.skip(first);
        (kind, if kind == Delim { first.map(String::from).unwrap_or_default() } else { String::new() })
    }

    fn ident(&mut self) -> String {
        let mut value = String::new();
        loop {
            let [first, second, _] = self.peek();
            match first {
                Some('\0') => {
                    value.push('\u{fffd}');
                    self.at += 1;
                }
                Some(c) if is_ident(first) => {
                    value.push(c);
                    self.skip(first);
                }
                Some('\\') if !is_newline(second) => {
                    self.at += 1;
                    value.push(self.escaped());
                }
                _ => return value,
            }
        }
    }

    /// What stands behind a backslash.
    fn escaped(&mut self) -> char {
        const REPLACEMENT: char = '\u{fffd}';
        let first = self.first();
        let Some(c) = first else { return REPLACEMENT };
        if !c.is_ascii_hexdigit() {
            self.skip(first);
            return if c == '\0' { REPLACEMENT } else { c };
        }
        let mut code = 0;
        for _ in 0..6 {
            let Some(digit) = self.first().and_then(|c| c.to_digit(16)) else { break };
            code = code * 16 + digit;
            self.at += 1;
        }
        if is_whitespace(self.first()) {
            self.skip_newline();
        }
        char::from_u32(code).filter(|c| *c != '\0').unwrap_or(REPLACEMENT)
    }

    fn string(&mut self, quote: char) -> (TokenType, String) {
        self.at += 1;
        let mut value = String::new();
        loop {
            let first = self.first();
            match first {
                None => return (TokenType::String, value),
                _ if is_newline(first) => return (TokenType::BadString, String::new()),
                Some('\\') => {
                    self.at += 1;
                    let next = self.first();
                    if is_newline(next) {
                        self.skip_newline();
                    } else if next.is_some() {
                        value.push(self.escaped());
                    }
                    continue;
                }
                Some(c) => {
                    self.skip(first);
                    if c == quote {
                        return (TokenType::String, value);
                    }
                    value.push(if c == '\0' { '\u{fffd}' } else { c });
                }
            }
        }
    }

    fn number(&mut self) -> (TokenType, String) {
        if matches!(self.first(), Some('+' | '-')) {
            self.at += 1;
        }
        self.skip_digits();
        if let [Some('.'), second, _] = self.peek() {
            if is_digit(second) {
                self.at += 1;
                self.skip_digits();
            }
        }
        match self.peek() {
            [Some('e' | 'E'), second, _] if is_digit(second) => {
                self.at += 1;
                self.skip_digits();
            }
            [Some('e' | 'E'), Some('+' | '-'), third] if is_digit(third) => {
                self.at += 2;
                self.skip_digits();
            }
            _ => {}
        }
        if self.starts_ident() {
            return (TokenType::Dimension, self.ident());
        }
        if self.first() == Some('%') {
            self.at += 1;
            return (TokenType::Percentage, String::new());
        }
        (TokenType::Number, String::new())
    }

    fn ident_like(&mut self) -> (TokenType, String) {
        let name = self.ident();
        if self.first() != Some('(') {
            return (TokenType::Ident, name);
        }
        self.at += 1;
        if !name.eq_ignore_ascii_case("url") {
            return (TokenType::Function, name);
        }
        let start = self.at;
        self.skip_whitespace();
        if matches!(self.first(), Some('"' | '\'')) {
            self.at = start;
            return (TokenType::Function, name);
        }
        self.url()
    }

    fn url(&mut self) -> (TokenType, String) {
        let mut value = String::new();
        loop {
            let [first, second, _] = self.peek();
            match first {
                None => return (TokenType::Url, value),
                Some(')') => {
                    self.at += 1;
                    return (TokenType::Url, value);
                }
                _ if is_whitespace(first) => {
                    self.skip_whitespace();
                    match self.first() {
                        None => return (TokenType::Url, value),
                        Some(')') => {
                            self.at += 1;
                            return (TokenType::Url, value);
                        }
                        _ => return self.bad_url(),
                    }
                }
                Some('\\') if !is_newline(second) => {
                    self.at += 1;
                    value.push(self.escaped());
                }
                Some('"' | '\'' | '(' | '\\') => return self.bad_url(),
                Some(c) if is_non_printable(c) => return self.bad_url(),
                Some(c) => {
                    value.push(c);
                    self.skip(first);
                }
            }
        }
    }

    fn bad_url(&mut self) -> (TokenType, String) {
        loop {
            let [first, second, _] = self.peek();
            self.skip(first);
            match first {
                None | Some(')') => return (TokenType::BadUrl, String::new()),
                Some('\\') if !is_newline(second) => {
                    self.escaped();
                }
                _ => {}
            }
        }
    }
}
