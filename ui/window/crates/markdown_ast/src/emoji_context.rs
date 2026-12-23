// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the parser must be told about a text: where its emojis are, which
//! shortcodes exist, and which addresses count as links without `https://`.

use base::unicode_emojis::{to_code_points, unicode_emojis, SKIN_TONE_SURROGATES};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt::Write;
use std::rc::Rc;

const PLAINTEXT_SYMBOLS: [&str; 6] = ["™", "™️", "©", "©️", "®", "®️"];
const SPECIAL_SHORTCODES: [&str; 3] = ["tm", "copyright", "registered"];

type Bases = Rc<dyn Fn() -> Vec<String>>;

thread_local! {
    static BARE_LINK_BASES: RefCell<Option<Bases>> = const { RefCell::new(None) };
}

/// `setBareLinkBaseSource`: asked anew for every text.
pub fn set_bare_link_bases(bases: impl Fn() -> Vec<String> + 'static) {
    BARE_LINK_BASES.with(|known| *known.borrow_mut() = Some(Rc::new(bases)));
}

pub fn build(input: &str) -> String {
    let mut context = String::new();
    if let Some(bases) = BARE_LINK_BASES.with(|known| known.borrow().clone()) {
        for base in bases() {
            let _ = writeln!(context, "L\t{base}");
        }
    }
    let emojis = unicode_emojis();
    for found in emojis.match_surrogates(input, 0) {
        let raw = &input[found.start..found.end];
        let Some(name) = found.name.filter(|_| !PLAINTEXT_SYMBOLS.contains(&raw)) else { continue };
        let _ = writeln!(context, "S\t{}\t{}\t{raw}\t{name}\t{}", found.start, raw.len(), to_code_points(raw));
    }
    let mut seen = HashSet::new();
    for name in shortcodes(input) {
        if SPECIAL_SHORTCODES.contains(&name) || !seen.insert(name) {
            continue;
        }
        if let Some(emoji) = emojis.find_by_shortcode_name(name) {
            let _ = writeln!(context, "C\t{name}\t{}\t{}", emoji.surrogates, to_code_points(emoji.surrogates));
        }
        for (tone, surrogate) in SKIN_TONE_SURROGATES.into_iter().enumerate() {
            if let Some(emoji) = emojis.find_with_skin_tone(name, surrogate) {
                let raw = emoji.surrogates;
                let _ = writeln!(context, "K\t{name}\t{}\t{raw}\t{}", tone + 1, to_code_points(raw));
            }
        }
    }
    context
}

/// `/:([\p{L}\p{N}_+-]+):/gu`.
fn shortcodes(input: &str) -> impl Iterator<Item = &str> {
    let mut rest = input;
    std::iter::from_fn(move || loop {
        let after = &rest[rest.find(':')? + 1..];
        let end = after
            .find(|c: char| !(c.is_alphabetic() || c.is_numeric() || matches!(c, '_' | '+' | '-')))
            .unwrap_or(after.len());
        if end > 0 && after[end..].starts_with(':') {
            rest = &after[end + 1..];
            return Some(&after[..end]);
        }
        rest = after;
    })
}
