// SPDX-License-Identifier: AGPL-3.0-or-later

//! CSS in pieces, for the code editor. Places are bytes of the text.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    Space,
    /// Whether it is closed.
    Comment(bool),
    Name,
    /// `--name`
    Variable,
    /// A name with `(` right after it, which is its own token.
    Function,
    AtKeyword,
    Hash,
    /// Where the unit starts.
    Number(usize),
    Str,
    /// Only the quote of a string that is never closed.
    OpenQuote,
    Char(char),
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub token: Token,
    pub from: usize,
    pub to: usize,
}

fn starts_name(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c >= '\u{a1}'
}
fn in_name(c: char) -> bool {
    starts_name(c) || c == '-' || c.is_ascii_digit()
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }
    fn after(&self, count: usize) -> Option<char> {
        self.text[self.at..].chars().nth(count)
    }
    fn skip(&mut self) {
        self.at += self.peek().map_or(0, char::len_utf8);
    }
    fn skip_while(&mut self, matches: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&matches) {
            self.skip();
        }
    }

    /// Also when it starts with dashes; no name there leaves the place as it was.
    fn name(&mut self) -> bool {
        let start = self.at;
        self.skip_while(|c| c == '-');
        let dashes = self.at - start;
        let mut any = false;
        loop {
            match self.peek() {
                Some('\\') if self.after(1).is_some_and(|c| c != '\n') => {
                    self.skip();
                    if self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                        self.skip_while(|c| c.is_ascii_hexdigit());
                        if self.peek() == Some(' ') {
                            self.skip();
                        }
                    } else {
                        self.skip();
                    }
                }
                Some(c) if starts_name(c) || ((any || dashes >= 2) && in_name(c)) => self.skip(),
                _ => break,
            }
            any = true;
        }
        if !any && dashes < 2 {
            self.at = start;
        }
        self.at > start
    }

    fn number(&mut self) -> bool {
        let rest = &self.text[self.at..];
        let signed = usize::from(rest.starts_with(['+', '-']));
        let digits = |from: usize| rest[from..].bytes().take_while(u8::is_ascii_digit).count();
        let mut end = signed + digits(signed);
        if rest[end..].starts_with('.') && (end > signed || digits(end + 1) > 0) {
            end += 1 + digits(end + 1);
        }
        if end == signed {
            return false;
        }
        if rest[end..].starts_with(['e', 'E']) {
            let sign = usize::from(rest[end + 1..].starts_with(['+', '-']));
            let exponent = digits(end + 1 + sign);
            if exponent > 0 {
                end += 1 + sign + exponent;
            }
        }
        self.at += end;
        true
    }

    fn string(&mut self, quote: char) -> Token {
        let start = self.at;
        self.skip();
        while let Some(c) = self.peek() {
            self.skip();
            match c {
                '\\' => self.skip(),
                '\n' => break,
                c if c == quote => return Token::Str,
                _ => {}
            }
        }
        self.at = start + 1;
        Token::OpenQuote
    }

    fn next(&mut self, c: char) -> Token {
        if c.is_whitespace() {
            self.skip_while(char::is_whitespace);
            return Token::Space;
        }
        if self.text[self.at..].starts_with("/*") {
            let end = self.text[self.at + 2..].find("*/").map(|end| self.at + end + 4);
            self.at = end.unwrap_or(self.text.len());
            return Token::Comment(end.is_some());
        }
        if c == '"' || c == '\'' {
            return self.string(c);
        }
        if self.number() {
            let unit = self.at;
            if self.peek() == Some('%') {
                self.skip();
            } else if self.peek().is_some_and(|c| c.is_ascii_alphabetic() || c >= '\u{a1}') {
                self.skip_while(|c| c.is_ascii_alphanumeric() || c >= '\u{a1}');
            }
            return Token::Number(unit);
        }
        let start = self.at;
        if c == '#' || c == '@' {
            self.skip();
            let first = self.at;
            self.skip_while(|c| in_name(c) && (c.is_ascii() || start_is_hash(self.text, start)));
            if self.at > first {
                return if c == '#' { Token::Hash } else { Token::AtKeyword };
            }
            return Token::Char(c);
        }
        if self.name() {
            return match self.peek() {
                _ if self.text[start..self.at].starts_with("--") => Token::Variable,
                Some('(') => Token::Function,
                _ => Token::Name,
            };
        }
        self.skip();
        Token::Char(c)
    }
}

fn start_is_hash(text: &str, start: usize) -> bool {
    text[start..].starts_with('#')
}

pub fn tokens(text: &str) -> Vec<Piece> {
    let mut reader = Reader { text, at: 0 };
    let mut pieces = Vec::with_capacity(text.len() / 4);
    while let Some(c) = reader.peek() {
        let from = reader.at;
        let token = reader.next(c);
        pieces.push(Piece { token, from, to: reader.at });
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> Vec<(Token, &str)> {
        let pieces = tokens(text).into_iter().filter(|piece| piece.token != Token::Space);
        pieces.map(|piece| (piece.token, &text[piece.from..piece.to])).collect()
    }

    #[test]
    fn pieces_of_css() {
        assert_eq!(all("a-b --x rgb("), [
            (Token::Name, "a-b"), (Token::Variable, "--x"), (Token::Function, "rgb"), (Token::Char('('), "("),
        ]);
        assert_eq!(all("-1.5em .5 1e3 -webkit"), [
            (Token::Number(4), "-1.5em"), (Token::Number(9), ".5"), (Token::Number(13), "1e3"), (Token::Name, "-webkit"),
        ]);
        assert_eq!(all("'a\\'b' \"x\n/* y"), [
            (Token::Str, "'a\\'b'"), (Token::OpenQuote, "\""), (Token::Name, "x"), (Token::Comment(false), "/* y"),
        ]);
        assert_eq!(all("#fff@media - é"), [
            (Token::Hash, "#fff"), (Token::AtKeyword, "@media"), (Token::Char('-'), "-"), (Token::Name, "é"),
        ]);
    }
}
