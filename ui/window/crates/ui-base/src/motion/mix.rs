// SPDX-License-Identifier: AGPL-3.0-or-later
// After motion-dom/src/utils/mix and value/types

//! Blending two values: numbers, lengths, colours and texts with numbers in them.

use super::Val;

pub(crate) enum Mix {
    Number(f64, f64),
    Unit(f64, f64, String),
    Text { from: Vec<Part>, to: Vec<Part>, between: Vec<String> },
    /// The second as soon as it moves.
    At(Val, Val),
    /// `visibility` and `display`: shown for as long as it moves.
    Shown { from: Val, to: Val, hides: bool },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Part {
    Number(f64),
    Color([f64; 4]),
    Var(String),
}

/// JavaScript's `Math.round(v * 100000) / 100000`.
fn short(value: f64) -> f64 {
    (value * 100000.0 + 0.5).floor() / 100000.0
}
fn blend(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

impl Mix {
    pub(crate) fn new(from: &Val, to: &Val) -> Self {
        let (a, b) = match (from, to) {
            (Val::Num(a), Val::Num(b)) => return Mix::Number(*a, *b),
            (Val::Text(a), Val::Text(b)) => (a.as_str(), b.as_str()),
            _ => return Mix::At(from.clone(), to.clone()),
        };
        if let (Some((x, unit)), Some((y, other))) = (with_unit(a), with_unit(b)) {
            if unit == other {
                return Mix::Unit(x, y, unit.to_owned());
            }
        }
        if a.starts_with("var(") {
            return Mix::At(from.clone(), to.clone());
        }
        let ((start, _), (end, between)) = (parts(a), parts(b));
        let count = |list: &[Part], kind: fn(&Part) -> bool| list.iter().filter(|part| kind(part)).count();
        let (color, var, number): (fn(&Part) -> bool, fn(&Part) -> bool, fn(&Part) -> bool) = (
            |part| matches!(part, Part::Color(_)),
            |part| matches!(part, Part::Var(_)),
            |part| matches!(part, Part::Number(_)),
        );
        if count(&start, var) != count(&end, var)
            || count(&start, color) != count(&end, color)
            || count(&start, number) < count(&end, number)
        {
            return Mix::At(from.clone(), to.clone());
        }
        let hidden = |text: &str| matches!(text, "none" | "hidden");
        if (hidden(a) && end.is_empty()) || (hidden(b) && start.is_empty()) {
            return Mix::Shown { from: from.clone(), to: to.clone(), hides: !hidden(a) };
        }
        // The first number goes to the first number, whatever stands between.
        let mut left = start;
        let ordered = end
            .iter()
            .map(|want| {
                let place = left.iter().position(|have| std::mem::discriminant(have) == std::mem::discriminant(want));
                place.map_or_else(|| want.clone(), |place| left.remove(place))
            })
            .collect();
        Mix::Text { from: ordered, to: end, between }
    }

    pub(crate) fn at(&self, p: f64) -> Val {
        match self {
            Mix::Number(a, b) => Val::Num(blend(*a, *b, p)),
            Mix::Unit(a, b, unit) => Val::Text(format!("{}{unit}", short(blend(*a, *b, p))).into()),
            Mix::At(a, b) => if p > 0.0 { b.clone() } else { a.clone() },
            Mix::Shown { from, to, hides } => {
                if if *hides { p >= 1.0 } else { p > 0.0 } { to.clone() } else { from.clone() }
            }
            Mix::Text { from, to, between } => {
                let mut text = String::new();
                for (place, before) in between.iter().enumerate() {
                    text.push_str(before);
                    match (from.get(place), to.get(place)) {
                        (Some(Part::Number(a)), Some(Part::Number(b))) => {
                            text.push_str(&short(blend(*a, *b, p)).to_string());
                        }
                        (Some(Part::Color(a)), Some(Part::Color(b))) => text.push_str(&color_at(a, b, p)),
                        (_, Some(Part::Var(var))) => text.push_str(var),
                        _ => {}
                    }
                }
                Val::Text(text.into())
            }
        }
    }
}

fn color_at(a: &[f64; 4], b: &[f64; 4], p: f64) -> String {
    let channel = |n: usize| {
        let (a, b) = (a[n] * a[n], b[n] * b[n]);
        ((p * (b - a) + a).max(0.0).sqrt()).clamp(0.0, 255.0).round()
    };
    format!("rgba({}, {}, {}, {})", channel(0), channel(1), channel(2), short(blend(a[3], b[3], p).clamp(0.0, 1.0)))
}

/// The number at the start of the text and how many bytes it takes; `1e3` counts as one.
fn number_at(text: &str) -> Option<(f64, usize)> {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from.min(bytes.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let mut end = usize::from(bytes.first() == Some(&b'-'));
    let whole = digits(end);
    end += whole;
    if bytes.get(end) == Some(&b'.') && digits(end + 1) > 0 {
        end += 1 + digits(end + 1);
    } else if whole == 0 {
        return None;
    }
    if bytes.get(end).is_some_and(|byte| byte.eq_ignore_ascii_case(&b'e')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'-' | b'+')));
        if digits(end + 1 + sign) > 0 {
            end += 1 + sign + digits(end + 1 + sign);
        }
    }
    Some((text.get(..end)?.parse().ok()?, end))
}

/// `12px`, `-50%`, `3`: a number and only a unit after it.
pub(crate) fn with_unit(text: &str) -> Option<(f64, &str)> {
    let (number, end) = number_at(text)?;
    let unit = text.get(end..)?;
    unit.bytes().all(|byte| byte.is_ascii_alphabetic() || byte == b'%').then_some((number, unit))
}

/// Up to the parenthesis that closes the first one.
fn call_end(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, letter) in text.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' if depth == 1 => return Some(at + 1),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn color_start(text: &str) -> Option<([f64; 4], usize)> {
    if let Some(hex) = text.strip_prefix('#') {
        let count = hex.bytes().take_while(u8::is_ascii_hexdigit).count().min(8);
        if count < 3 {
            return None;
        }
        let size = if count > 4 { 2 } else { 1 };
        let channel = |n: usize| {
            let digits = hex.get(n * size..((n + 1) * size).min(count)).filter(|digits| !digits.is_empty())?;
            let digits = if size == 1 { digits.repeat(2) } else { digits.to_owned() };
            i64::from_str_radix(&digits, 16).ok().map(|value| value as f64)
        };
        let alpha = channel(3).map_or(1.0, |alpha| alpha / 255.0);
        return Some(([channel(0)?, channel(1)?, channel(2).unwrap_or(0.0), alpha], count + 1));
    }
    let hsl = text.starts_with("hsl");
    if !hsl && !text.starts_with("rgb") {
        return None;
    }
    let end = call_end(text)?;
    let inside = text.get(..end)?.split_once('(')?.1;
    let mut numbers = Vec::new();
    let mut rest = inside;
    while let Some(letter) = rest.chars().next() {
        match number_at(rest) {
            Some((number, size)) => {
                numbers.push(number);
                rest = rest.get(size..)?;
            }
            None => rest = rest.get(letter.len_utf8()..)?,
        }
    }
    let [a, b, c, ref more @ ..] = numbers[..] else { return None };
    let alpha = more.first().copied().unwrap_or(1.0);
    Some((if hsl { from_hsl(a, b, c, alpha) } else { [a, b, c, alpha] }, end))
}

fn from_hsl(hue: f64, saturation: f64, lightness: f64, alpha: f64) -> [f64; 4] {
    let (h, s, l) = (hue / 360.0, saturation / 100.0, lightness / 100.0);
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let channel = |t: f64| {
        let t = if t < 0.0 { t + 1.0 } else if t > 1.0 { t - 1.0 } else { t };
        let value = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (value * 255.0).round()
    };
    [channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0), alpha]
}

/// The numbers, colours and variables of a text, and what stands before, between and after them.
pub(crate) fn parts(text: &str) -> (Vec<Part>, Vec<String>) {
    let (mut found, mut between, mut plain) = (Vec::new(), Vec::new(), String::new());
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let part = if rest.starts_with("var(") {
            call_end(rest).map(|end| (Part::Var(rest.get(..end).unwrap_or_default().to_owned()), end))
        } else if let Some((color, end)) = color_start(rest) {
            Some((Part::Color(color), end))
        } else {
            number_at(rest).filter(|(_, end)| {
                // `translate3d(`: part of a name.
                let after = rest.get(*end..).unwrap_or_default();
                !after.trim_start_matches(|letter: char| letter.is_ascii_alphabetic()).starts_with('(')
            }).map(|(number, end)| (Part::Number(number), end))
        };
        match part {
            Some((part, end)) => {
                found.push(part);
                between.push(std::mem::take(&mut plain));
                rest = rest.get(end..).unwrap_or_default();
            }
            None => {
                plain.push(letter);
                rest = rest.get(letter.len_utf8()..).unwrap_or_default();
            }
        }
    }
    between.push(plain);
    (found, between)
}

/// Whether it has a number or a colour in it: only then there is something between it and another.
pub(crate) fn can_move(value: &Val) -> bool {
    match value {
        Val::Num(_) | Val::Frames(_) => true,
        Val::Text(text) => {
            text == "0"
                || (text.parse::<f64>().is_err()
                    && !text.starts_with("url(")
                    && parts(text).0.iter().any(|part| !matches!(part, Part::Var(_))))
        }
    }
}

/// The same text with every number 0 and every colour see-through; a filter keeps `brightness(100%)` and the like.
pub(crate) fn nothing_like(name: &str, text: &str) -> String {
    if name == "filter" {
        return text.split_inclusive(')').map(plain_filter).collect();
    }
    let (found, between) = parts(text);
    let mut made = String::new();
    for (place, before) in between.iter().enumerate() {
        made.push_str(before);
        match found.get(place) {
            Some(Part::Number(number)) if before.trim_end().ends_with('/') => made.push_str(&number.to_string()),
            Some(Part::Number(_)) => made.push('0'),
            Some(Part::Color([r, g, b, _])) => made.push_str(&format!("rgba({r}, {g}, {b}, 0)")),
            Some(Part::Var(var)) => made.push_str(var),
            None => {}
        }
    }
    made
}
fn plain_filter(one: &str) -> String {
    let Some((name, inside)) = one.split_once('(') else { return one.to_owned() };
    let Some((_, end)) = number_at(inside).filter(|_| name.trim() != "drop-shadow") else { return one.to_owned() };
    let unit = inside.get(end..).unwrap_or_default();
    let full = matches!(name.trim(), "brightness" | "contrast" | "saturate" | "opacity");
    format!("{name}({}{unit}", if !full { "0" } else if unit.starts_with('%') { "100" } else { "1" })
}
