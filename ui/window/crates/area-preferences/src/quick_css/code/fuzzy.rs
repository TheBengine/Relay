// SPDX-License-Identifier: AGPL-3.0-or-later
// From @codemirror/autocomplete (MIT, Marijn Haverbeke and others)

//! How well a word fits what is typed; a lower score is worse.

pub struct Fit {
    pub score: i32,
    /// The letters that fit, as places in the word.
    pub matched: Vec<(usize, usize)>,
}

const GAP: i32 = -1100;
const NOT_START: i32 = -700;
const CASE_FOLD: i32 = -200;
const BY_WORD: i32 = -100;
const NOT_FULL: i32 = -100;

fn folded(c: char) -> char {
    let upper = c.to_uppercase().next().unwrap_or(c);
    if upper == c { c.to_lowercase().next().unwrap_or(c) } else { upper }
}
fn joined(places: &[usize]) -> Vec<(usize, usize)> {
    let mut all: Vec<(usize, usize)> = Vec::new();
    for place in places {
        match all.last_mut().filter(|last| last.1 == *place) {
            Some(last) => last.1 = place + 1,
            None => all.push((*place, place + 1)),
        }
    }
    all
}

pub fn fit(pattern: &str, word: &str) -> Option<Fit> {
    let chars: Vec<char> = pattern.chars().collect();
    let word: Vec<char> = word.chars().collect();
    let is = |score, matched| Some(Fit { score, matched });
    let length = word.len() as i32;
    let wanted = chars.len();
    if wanted == 0 {
        return is(NOT_FULL, Vec::new());
    }
    if word.len() < wanted {
        return None;
    }
    let full = |to: usize| if to == word.len() { 0 } else { NOT_FULL };
    let same = |c: char, at: usize| c == chars[at] || c == folded(chars[at]);
    if wanted == 1 {
        let fold = if word[0] == chars[0] { 0 } else { CASE_FOLD };
        return if same(word[0], 0) { is(full(1) + fold, vec![(0, 1)]) } else { None };
    }
    let direct = word.windows(wanted).position(|part| part == chars);
    if direct == Some(0) {
        return is(full(wanted), vec![(0, wanted)]);
    }
    let mut any = Vec::new();
    if direct.is_none() {
        for (at, c) in word.iter().enumerate().take(200) {
            if any.len() < wanted && same(*c, any.len()) {
                any.push(at);
            }
        }
        if any.len() < wanted {
            return None;
        }
    }
    let (mut by_word, mut by_word_folded, mut word_adjacent) = (Vec::new(), false, true);
    let (mut adjacent, mut adjacent_start, mut adjacent_end) = (0, 0, 0);
    let has_lower = word.iter().any(char::is_ascii_lowercase);
    #[derive(PartialEq, Clone, Copy)]
    enum Type { NonWord, Upper, Lower }
    let mut before = Type::NonWord;
    for (at, c) in word.iter().enumerate().take(200) {
        if by_word.len() == wanted {
            break;
        }
        if direct.is_none() && adjacent < wanted {
            if same(*c, adjacent) {
                if adjacent == 0 {
                    adjacent_start = at;
                }
                adjacent_end = at + 1;
                adjacent += 1;
            } else {
                adjacent = 0;
            }
        }
        let kind = if c.is_uppercase() { Type::Upper } else if c.is_lowercase() || c.is_ascii_digit() { Type::Lower } else { Type::NonWord };
        if at == 0 || (kind == Type::Upper && has_lower) || (before == Type::NonWord && kind != Type::NonWord) {
            let next = chars[by_word.len()];
            if next == *c {
                by_word.push(at);
            } else if folded(next) == *c {
                by_word_folded = true;
                by_word.push(at);
            } else if !by_word.is_empty() {
                word_adjacent = false;
            }
        }
        before = kind;
    }
    let fold = if by_word_folded { CASE_FOLD } else { 0 };
    let is_by_word = by_word.len() == wanted;
    if is_by_word && by_word[0] == 0 && word_adjacent {
        return is(BY_WORD + fold - length, joined(&by_word));
    }
    let is_adjacent = direct.is_none() && adjacent == wanted;
    if is_adjacent && adjacent_start == 0 {
        return is(CASE_FOLD - length + full(adjacent_end), vec![(0, adjacent_end)]);
    }
    if let Some(at) = direct {
        return is(NOT_START - length, vec![(at, at + wanted)]);
    }
    if is_adjacent {
        return is(CASE_FOLD + NOT_START - length, vec![(adjacent_start, adjacent_end)]);
    }
    if is_by_word {
        let gap = if word_adjacent { 0 } else { GAP };
        return is(BY_WORD + fold + NOT_START + gap - length, joined(&by_word));
    }
    if wanted == 2 {
        return None;
    }
    let start = if any[0] > 0 { NOT_START } else { 0 };
    is(start + CASE_FOLD + GAP - length, joined(&any))
}

#[cfg(test)]
mod tests {
    use super::fit;

    fn of(pattern: &str, word: &str) -> Option<(i32, Vec<(usize, usize)>)> {
        fit(pattern, word).map(|fit| (fit.score, fit.matched))
    }

    #[test]
    fn as_in_the_original() {
        assert_eq!(of("col", "color"), Some((-100, vec![(0, 3)])));
        assert_eq!(of("color", "color"), Some((0, vec![(0, 5)])));
        assert_eq!(of("c", "color"), Some((-100, vec![(0, 1)])));
        assert_eq!(of("o", "color"), None);
        assert_eq!(of("bc", "background-color"), Some((-116, vec![(0, 1), (11, 12)])));
        assert_eq!(of("color", "background-color"), Some((-716, vec![(11, 16)])));
        assert_eq!(of("COL", "color"), Some((-305, vec![(0, 3)])));
        assert_eq!(of("bkgd", "background"), Some((-1310, vec![(0, 1), (3, 5), (9, 10)])));
        assert_eq!(of("xy", "color"), None);
    }
}
