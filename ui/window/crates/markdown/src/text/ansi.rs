// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/common/AnsiConverter.ts

//! Colours of a terminal (code blocks marked `ansi`) as HTML.

const COLOURS: [&str; 8] = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
const FIRST_16: [u32; 16] = [
    0x1e1e1e, 0xf44747, 0x6a9955, 0xd7ba7d, 0x569cd6, 0xc586c0, 0x4ec9b0, 0xd4d4d4, 0x808080, 0xf44747, 0x6a9955,
    0xd7ba7d, 0x569cd6, 0xc586c0, 0x4ec9b0, 0xffffff,
];

fn colour_256(index: usize) -> String {
    let rgb = match index {
        0..16 => FIRST_16[index],
        16..232 => {
            let part = |step: usize| if step == 0 { 0 } else { 55 + step as u32 * 40 };
            let index = index - 16;
            part(index / 36) << 16 | part(index / 6 % 6) << 8 | part(index % 6)
        }
        _ => (8 + (index as u32 - 232) * 10) * 0x010101,
    };
    format!("#{rgb:06x}")
}

/// One of the 16 named colours (with a class of its own), or any other.
#[derive(Clone, PartialEq)]
enum Colour {
    Named(usize),
    Any(String),
}

impl Colour {
    fn class(&self, background: bool) -> Option<String> {
        let Self::Named(index) = self else { return None };
        let bright = if *index >= 8 { "bright-" } else { "" };
        Some(format!("ansi-{}{bright}{}", if background { "bg-" } else { "" }, COLOURS[index % 8]))
    }
}

#[derive(Clone, Default, PartialEq)]
struct AnsiState {
    bold: bool,
    blink: bool,
    conceal: bool,
    dim: bool,
    double_underline: bool,
    italic: bool,
    inverse: bool,
    underline: bool,
    strikethrough: bool,
    front: Option<Colour>,
    back: Option<Colour>,
}

fn push_escaped(html: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '"' => html.push_str("&quot;"),
            _ => html.push(c),
        }
    }
}

impl AnsiState {
    fn open_tag(&self) -> String {
        let mut classes: Vec<String> = [
            (self.bold, "ansi-bold"),
            (self.blink, "ansi-blink"),
            (self.conceal, "ansi-conceal"),
            (self.dim, "ansi-dim"),
            (self.double_underline, "ansi-double-underline"),
            (self.italic, "ansi-italic"),
            (self.inverse, "ansi-inverse"),
            (self.underline, "ansi-underline"),
            (self.strikethrough, "ansi-strikethrough"),
        ]
        .into_iter()
        .filter_map(|(on, class)| on.then(|| class.to_owned()))
        .collect();
        let or = |colour: &Option<Colour>, other: &str| colour.clone().or_else(|| Some(Colour::Any(other.into())));
        let (mut front, back) = if self.inverse {
            (or(&self.back, "var(--bg-code-block)"), or(&self.front, "var(--text-primary)"))
        } else {
            (self.front.clone(), self.back.clone())
        };
        if self.conceal {
            front = Some(Colour::Any("transparent".into()));
        }
        classes.extend(front.as_ref().and_then(|colour| colour.class(false)));
        classes.extend(back.as_ref().and_then(|colour| colour.class(true)));
        let mut styles = Vec::new();
        for (name, colour) in [("color", front), ("background-color", back)] {
            if let Some(Colour::Any(colour)) = colour {
                styles.push(format!("{name}:{colour}"));
            }
        }
        let attribute = |name: &str, value: String| {
            if value.is_empty() {
                value
            } else {
                format!(" {name}=\"{value}\"")
            }
        };
        format!("<span{}{}>", attribute("class", classes.join(" ")), attribute("style", styles.join(";")))
    }

    fn apply(&mut self, codes: &[f64]) {
        let mut at = 0;
        while let Some(code) = codes.get(at) {
            // Not a whole number below 256: no code means that.
            let code = if (0.0..256.0).contains(code) { *code as usize } else { 255 };
            match code {
                0 => *self = Self::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => (self.double_underline, self.underline) = (false, true),
                5 | 6 => self.blink = true,
                7 => self.inverse = true,
                8 => self.conceal = true,
                9 => self.strikethrough = true,
                21 => (self.double_underline, self.underline) = (true, false),
                22 => (self.bold, self.dim) = (false, false),
                23 => self.italic = false,
                24 => (self.double_underline, self.underline) = (false, false),
                25 => self.blink = false,
                27 => self.inverse = false,
                28 => self.conceal = false,
                29 => self.strikethrough = false,
                30..=37 => self.front = Some(Colour::Named(code - 30)),
                90..=97 => self.front = Some(Colour::Named(code - 90 + 8)),
                40..=47 => self.back = Some(Colour::Named(code - 40)),
                100..=107 => self.back = Some(Colour::Named(code - 100 + 8)),
                39 => self.front = None,
                49 => self.back = None,
                38 | 48 => {
                    let (colour, used) = extended_colour(&codes[at + 1..]);
                    if colour.is_some() {
                        *(if code == 38 { &mut self.front } else { &mut self.back }) = colour;
                    }
                    at += used;
                }
                _ => {}
            }
            at += 1;
        }
    }
}

/// The colour after 38 or 48, and how many codes tell it.
fn extended_colour(codes: &[f64]) -> (Option<Colour>, usize) {
    match codes {
        [5.0, index, ..] => ((*index < 256.0).then(|| Colour::Any(colour_256(*index as usize))), 2),
        [2.0, r, g, b, ..] => {
            let [r, g, b] = [r, g, b].map(|part| part.min(255.0));
            (Some(Colour::Any(format!("rgb({r},{g},{b})"))), 4)
        }
        _ => (None, 1),
    }
}

/// The next `ESC [ ... m`: where it starts, its numbers, where it ends.
fn next_escape(text: &str) -> Option<(usize, &str, usize)> {
    text.char_indices().find_map(|(at, c)| {
        let rest = match c {
            '\u{1B}' | '\u{241B}' => text[at + c.len_utf8()..].strip_prefix('[')?,
            '\u{9B}' => &text[at + c.len_utf8()..],
            _ => return None,
        };
        let numbers = &rest[..rest.find(|c: char| !matches!(c, '0'..='9' | ';' | ':'))?];
        rest[numbers.len()..].starts_with('m').then(|| (at, numbers, text.len() - rest.len() + numbers.len() + 1))
    })
}

pub fn convert_ansi_to_html(text: &str) -> String {
    let mut state = AnsiState::default();
    let mut html = String::with_capacity(text.len());
    let (mut open, mut rest) = (false, text);
    while let Some((start, numbers, end)) = next_escape(rest) {
        push_escaped(&mut html, &rest[..start]);
        if open {
            html.push_str("</span>");
        }
        let codes: Vec<f64> = if numbers.is_empty() {
            vec![0.0]
        } else {
            numbers.split([';', ':']).filter_map(|number| number.parse().ok()).collect()
        };
        state.apply(&codes);
        open = state != AnsiState::default();
        if open {
            html.push_str(&state.open_tag());
        }
        rest = &rest[end..];
    }
    push_escaped(&mut html, rest);
    if open {
        html.push_str("</span>");
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(convert_ansi_to_html("a\u{1B}[1;31mb<\u{1B}[mc"), r#"a<span class="ansi-bold ansi-red">b&lt;</span>c"#);
        assert_eq!(convert_ansi_to_html("\u{241B}[38;5;196mx"), r#"<span style="color:#ff0000">x</span>"#);
        assert_eq!(convert_ansi_to_html("\u{1B}[7;32mx"), r#"<span class="ansi-inverse ansi-bg-green" style="color:var(--bg-code-block)">x</span>"#);
        assert_eq!(convert_ansi_to_html("\u{1B}[1x"), "\u{1B}[1x");
    }
}
