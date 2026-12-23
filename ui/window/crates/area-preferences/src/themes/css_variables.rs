// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/appearance_tab/theme/ThemeUtils.ts

//! The theme's variables that quick CSS sets in its `:root { .. }` blocks, and colours as `#RRGGBB`.

use std::collections::BTreeMap;
use std::ops::Range;
use ui_base::theme::theme_variable;
use view::prelude::*;
use view::web::{CanvasRenderingContext2d, HtmlCanvasElement};

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}
fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// `/:root\s*\{([^{}]*)\}/g`: each block and what stands between its braces.
fn root_blocks(css: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let mut blocks = Vec::new();
    let mut at = 0;
    while let Some(start) = css[at..].find(":root").map(|found| at + found) {
        at = start + ":root".len();
        let after = css[at..].trim_start_matches(is_space);
        let Some(inside) = after.strip_prefix('{') else { continue };
        let from = css.len() - inside.len();
        let Some(length) = inside.find(['{', '}']).filter(|end| inside.as_bytes()[*end] == b'}') else { continue };
        at = from + length + 1;
        blocks.push((start..at, from..from + length));
    }
    blocks
}

struct Declaration<'a> {
    whole: Range<usize>,
    name: &'a str,
    value: &'a str,
}

/// Those that end with a semicolon and set a variable of the theme.
fn declarations(body: &str) -> Vec<Declaration<'_>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = body[at..].find("--").map(|found| at + found) {
        let name_end = body[start..].find(|c| !is_name(c)).map_or(body.len(), |end| start + end);
        at = name_end;
        if name_end - start < 3 || body[..start].ends_with(is_name) {
            continue;
        }
        let Some(rest) = body[name_end..].trim_start_matches(is_space).strip_prefix(':') else { continue };
        let value_start = body.len() - rest.len();
        let Some(length) = rest.find(';') else { break };
        if length == 0 {
            continue;
        }
        at = value_start + length + 1;
        let name = &body[start..name_end];
        if theme_variable(name).is_some() {
            let value = rest[..length].trim_matches(is_space);
            found.push(Declaration { whole: start..at, name, value });
        }
    }
    found
}

/// `replace` answers what stands there instead, or nothing to leave the declaration as it is.
fn replace_declarations(css: &str, mut replace: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut copied = 0;
    for (_, body) in root_blocks(css) {
        for declaration in declarations(&css[body.clone()]) {
            if let Some(new) = replace(declaration.name) {
                out += &css[copied..body.start + declaration.whole.start];
                out += &new;
                copied = body.start + declaration.whole.end;
            }
        }
    }
    out + &css[copied..]
}

fn remove_empty_root_blocks(css: &str) -> String {
    let mut out = String::new();
    let mut copied = 0;
    for (block, body) in root_blocks(css) {
        if css[body].chars().all(is_space) {
            out += &css[copied..block.start];
            copied = block.end;
        }
    }
    out += &css[copied..];
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim_matches(is_space).to_owned()
}

pub fn extract_theme_variable_overrides(css: &str) -> BTreeMap<String, String> {
    let blocks = root_blocks(css);
    let all = blocks.iter().flat_map(|(_, body)| declarations(&css[body.clone()]));
    all.map(|declaration| (declaration.name.to_owned(), declaration.value.to_owned())).collect()
}

pub fn remove_theme_variable_overrides(css: &str) -> String {
    remove_empty_root_blocks(&replace_declarations(css, |_| Some(String::new())))
}

/// The CSS with the variable set to the value, or without it.
pub fn update_css_for_variable(css: &str, variable: &str, value: Option<&str>) -> String {
    let Some(value) = value else {
        return remove_empty_root_blocks(&replace_declarations(css, |name| (name == variable).then(String::new)));
    };
    let mut replaced = false;
    let updated = replace_declarations(css, |name| {
        let first = !replaced && name == variable;
        replaced |= first;
        first.then(|| format!("{variable}: {value};"))
    });
    if replaced {
        return updated;
    }
    let css = remove_empty_root_blocks(css);
    let line_break = if css.is_empty() { "" } else { "\n" };
    format!("{css}{line_break}:root {{ {variable}: {value}; }}\n")
}

/// Without `!important`.
pub fn strip_css_color_priority(color: &str) -> &str {
    let color = color.trim_matches(is_space);
    let Some(at) = color.len().checked_sub("!important".len()).filter(|at| color.is_char_boundary(*at)) else { return color };
    if color[at..].eq_ignore_ascii_case("!important") { color[..at].trim_matches(is_space) } else { color }
}

fn parse_hex_color(color: &str) -> Option<u32> {
    let digits = color.strip_prefix('#').filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()))?;
    let digits = match digits.len() {
        3 | 4 => digits.chars().take(3).flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits[..6].to_owned(),
        _ => return None,
    };
    u32::from_str_radix(&digits, 16).ok()
}

/// The three parts before the slash, each from 0 to `scale`.
fn channels(body: &str, scale: f64) -> Option<[f64; 3]> {
    let body = body.split('/').next()?.trim_matches(is_space);
    let parts: Vec<&str> = if body.contains(',') { body.split(',').collect() } else { body.split_whitespace().collect() };
    let channel = |at: usize| {
        let part = parts.get(at)?.trim_matches(is_space);
        let number = part.strip_suffix('%').unwrap_or(part).parse::<f64>().ok().filter(|number| number.is_finite())?;
        Some(if part.ends_with('%') { number / 100.0 * scale } else { number })
    };
    Some([channel(0)?, channel(1)?, channel(2)?])
}

fn parse_normalized_css_color(color: &str) -> Option<u32> {
    let color = color.trim_matches(is_space);
    if let Some(parsed) = parse_hex_color(color) {
        return Some(parsed);
    }
    let lower = color.to_ascii_lowercase();
    let (name, body) = lower.strip_suffix(')')?.split_once('(')?;
    let parts = match name {
        "rgb" | "rgba" => channels(body, 255.0)?,
        "color" => channels(body.trim_start().strip_prefix("srgb ")?, 1.0)?.map(|part| part * 255.0),
        _ => return None,
    };
    Some(parts.into_iter().fold(0, |all, part| all << 8 | part.round().clamp(0.0, 255.0) as u32))
}

/// As the page would draw it, with its variables.
fn resolve_css_color_with_element(color: &str) -> Option<String> {
    let probe: HtmlElement = dom::document().create_element("span").ok()?.unchecked_into();
    let style = probe.style();
    for (name, value) in
        [("position", "absolute"), ("pointer-events", "none"), ("visibility", "hidden"), ("background-color", color)]
    {
        let _ = style.set_property(name, value);
    }
    if style.get_property_value("background-color").unwrap_or_default().is_empty() {
        return None;
    }
    dom::document().body()?.append_child(&probe).ok()?;
    let resolved = dom::window().get_computed_style(&probe).ok().flatten();
    let resolved = resolved.and_then(|style| style.get_property_value("background-color").ok());
    probe.remove();
    resolved.filter(|color| !color.trim().is_empty())
}

fn resolve_css_color_with_canvas(color: &str) -> Option<String> {
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.unchecked_into();
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    // What is no colour leaves the one from before.
    let read = |before: &str| {
        context.set_fill_style_str(before);
        context.set_fill_style_str(color);
        context.fill_style().as_string().unwrap_or_default()
    };
    let (first, second) = (read("#010203"), read("#040506"));
    (first != "#010203" || second != "#040506").then_some(second)
}

/// `#RRGGBB` of any colour CSS knows.
pub fn css_color_string_to_hex(color: &str) -> Option<String> {
    let color = strip_css_color_priority(color);
    let parsed = parse_normalized_css_color(color)
        .or_else(|| parse_normalized_css_color(&resolve_css_color_with_element(color)?))
        .or_else(|| parse_normalized_css_color(&resolve_css_color_with_canvas(color)?));
    parsed.map(|number| format!("#{number:06X}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "--alert-note-color";

    #[test]
    fn variables_are_read_from_root_blocks_only() {
        let css = ":root { --alert-note-color: red; --mine: 1; --alert-tip-color: blue }\n.a { --alert-note-color: green; }";
        let found = extract_theme_variable_overrides(css);
        assert_eq!(found.into_iter().collect::<Vec<_>>(), [(NAME.to_owned(), "red".to_owned())]);
    }

    #[test]
    fn a_variable_is_set_replaced_and_removed() {
        let set = update_css_for_variable(".a { color: red; }", NAME, Some("#112233"));
        assert_eq!(set, ".a { color: red; }\n:root { --alert-note-color: #112233; }\n");
        let replaced = update_css_for_variable(&set, NAME, Some("blue"));
        assert_eq!(replaced, ".a { color: red; }\n:root { --alert-note-color: blue; }\n");
        assert_eq!(update_css_for_variable(&replaced, NAME, None), ".a { color: red; }");
        assert_eq!(update_css_for_variable("", NAME, Some("1")), ":root { --alert-note-color: 1; }\n");
        assert_eq!(remove_theme_variable_overrides(":root{--alert-note-color:red;--mine:1;}"), ":root{--mine:1;}");
    }

    #[test]
    fn colours_are_read() {
        assert_eq!(parse_normalized_css_color("#abc"), Some(0xaabbcc));
        assert_eq!(parse_normalized_css_color("#11223344"), Some(0x112233));
        assert_eq!(parse_normalized_css_color("rgba(255, 0, 16, 0.5)"), Some(0xff0010));
        assert_eq!(parse_normalized_css_color("rgb(100% 0% 0% / 50%)"), Some(0xff0000));
        assert_eq!(parse_normalized_css_color("color(srgb 1 0 0.5)"), Some(0xff0080));
        assert_eq!(parse_normalized_css_color("red"), None);
        assert_eq!(strip_css_color_priority(" red  !IMPORTANT "), "red");
    }
}
