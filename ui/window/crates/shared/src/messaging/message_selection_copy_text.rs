// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageSelectionCopyUtils.ts

//! The half of it that works on text alone: the author and time before the text of a copied message.

use markdown_ast::js::{is_space, one_line, trim};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeaderStyle {
    Block,
    Inline,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    /// Without line breaks, never empty; so is the time.
    pub username: String,
    pub timestamp: String,
    pub style: HeaderStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedRowText {
    pub text: String,
    pub is_group_start: bool,
    pub can_override_single_row_copy: bool,
}

pub fn collapse_whitespace(value: &str) -> String {
    trim(&one_line(value)).to_owned()
}

fn trim_start(text: &str) -> &str {
    text.trim_start_matches(is_space)
}

fn is_dash(c: char) -> bool {
    matches!(c, '-' | '—')
}

/// `replace(/[ \t]+\n/gu, '\n')`
pub fn trim_line_ends(text: &str) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for line in &mut lines[..last] {
        *line = line.trim_end_matches([' ', '\t']);
    }
    lines.join("\n")
}

pub fn sanitise_copied_text(text: &str) -> String {
    let text = trim_line_ends(&text.replace("\r\n", "\n").replace('\u{a0}', " "));
    text.trim_end_matches(is_space).to_owned()
}

/// `(?:[-—]\s*)*<timestamp>\s*` at the beginning of `text`: what follows it. As many dashes as leave the time.
fn after_dashes_and_timestamp<'a>(text: &'a str, timestamp: &str) -> Option<&'a str> {
    let mut starts = vec![text];
    let mut rest = text;
    while let Some(more) = rest.strip_prefix(is_dash) {
        rest = trim_start(more);
        starts.push(rest);
    }
    starts.iter().rev().find_map(|start| start.strip_prefix(timestamp)).map(trim_start)
}

/// `^\s*<username>[^\n]*?(?:\n\s*)?(?:[-—]\s*)*<timestamp>\s*`
fn after_header<'a>(text: &'a str, username: &str, timestamp: &str) -> Option<&'a str> {
    let rest = trim_start(text).strip_prefix(username)?;
    for (at, c) in rest.char_indices() {
        let here = &rest[at..];
        if c == '\n' {
            return after_dashes_and_timestamp(trim_start(here), timestamp);
        }
        if let Some(found) = after_dashes_and_timestamp(here, timestamp) {
            return Some(found);
        }
    }
    None
}

fn line_contains_timestamp(line: &str, timestamp: &str) -> bool {
    let mut rest = line;
    while let Some(more) = rest.strip_prefix(is_dash) {
        rest = trim_start(more);
    }
    rest.contains(timestamp)
}

/// `^\s*(?:[-—]\s*)+`, or the same with colons; without one the text stays whole.
fn strip_leading(value: &str, is_separator: fn(char) -> bool) -> &str {
    let mut rest = trim_start(value);
    let mut found = None;
    while let Some(more) = rest.strip_prefix(is_separator) {
        rest = trim_start(more);
        found = Some(rest);
    }
    found.unwrap_or(value)
}

pub fn remove_header_prefix(row_text: &str, header: &Header) -> String {
    let text = row_text.replace("\r\n", "\n");
    if header.style == HeaderStyle::Inline {
        let rest = after_inline_header(&text, header).unwrap_or(&text);
        return strip_leading(rest.trim_start_matches('\n'), |c| c == ':').to_owned();
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let Some(first) = lines.iter().position(|line| !trim(line).is_empty()) else { return String::new() };
    let username = collapse_whitespace(&header.username);
    let timestamp = collapse_whitespace(&header.timestamp);
    let first_line = collapse_whitespace(lines[first]);
    let second = lines.get(first + 1).copied().unwrap_or_default();
    let body = |line: &str, after: usize| {
        let mut all = vec![line];
        all.extend(lines.iter().skip(after));
        let text = all.join("\n");
        strip_leading(text.trim_start_matches('\n'), is_dash).to_owned()
    };
    if first_line.contains(&username) && line_contains_timestamp(&first_line, &timestamp) {
        return body(after_header(lines[first], &username, &timestamp).unwrap_or(lines[first]), first + 1);
    }
    if first_line.contains(&username) && line_contains_timestamp(&collapse_whitespace(second), &timestamp) {
        let rest = after_dashes_and_timestamp(trim_start(second), &timestamp).unwrap_or(second);
        return body(rest, first + 2);
    }
    let rest = after_header(&text, &username, &timestamp).unwrap_or(&text);
    strip_leading(rest.trim_start_matches('\n'), is_dash).to_owned()
}

/// `^\s*(?:<timestamps>)\s*(?:\n\s*)*[^\n]*?<username>\s*(?::\s*)?`
fn after_inline_header<'a>(text: &'a str, header: &Header) -> Option<&'a str> {
    let username = collapse_whitespace(&header.username);
    let rest = trim_start(text);
    timestamp_alternatives(&header.timestamp).iter().find_map(|timestamp| {
        let rest = trim_start(rest.strip_prefix(timestamp.as_str())?);
        let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
        let after = trim_start(&rest[line.find(&username)? + username.len()..]);
        Some(after.strip_prefix(':').map_or(after, trim_start))
    })
}

/// With brackets and without.
fn timestamp_alternatives(timestamp: &str) -> Vec<String> {
    let collapsed = collapse_whitespace(timestamp);
    let inner = collapsed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')).unwrap_or(&collapsed).to_owned();
    let bracketed = format!("[{inner}]");
    let mut all = Vec::new();
    for one in [collapsed, inner, bracketed] {
        if !one.is_empty() && !all.contains(&one) {
            all.push(one);
        }
    }
    all
}

pub fn format_header_with_body(header: &Header, body: &str) -> String {
    let Header { username, timestamp, style } = header;
    match (style, body.is_empty()) {
        (HeaderStyle::Inline, true) => format!("{timestamp} {username}:"),
        (HeaderStyle::Inline, false) => format!("{timestamp} {username}: {body}"),
        (HeaderStyle::Block, true) => format!("{username} — {timestamp}"),
        (HeaderStyle::Block, false) => format!("{username} — {timestamp}\n{body}"),
    }
}

pub fn join_prepared_rows(rows: &[PreparedRowText]) -> String {
    let mut result = String::new();
    for row in rows.iter().filter(|row| !trim(&row.text).is_empty()) {
        if !result.is_empty() {
            result.push_str(if row.is_group_start { "\n\n" } else { "\n" });
        }
        result.push_str(&row.text);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(style: HeaderStyle) -> Header {
        Header { username: "Alex".into(), timestamp: "10:00".into(), style }
    }

    #[test]
    fn header_goes_from_the_text() {
        let block = header(HeaderStyle::Block);
        assert_eq!(remove_header_prefix("Alex — 10:00 hello", &block), "hello");
        assert_eq!(remove_header_prefix("Alex\n — 10:00\nhello\nyou", &block), "hello\nyou");
        assert_eq!(remove_header_prefix("hello", &block), "hello");
        assert_eq!(remove_header_prefix("\n \n", &block), "");
        let inline = header(HeaderStyle::Inline);
        assert_eq!(remove_header_prefix("[10:00] BOT Alex: hello", &inline), "hello");
        assert_eq!(remove_header_prefix("10:00\n Alex hello", &inline), "hello");
    }
}
