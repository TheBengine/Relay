// SPDX-License-Identifier: AGPL-3.0-or-later
// From the npm package remove-accents 0.5.0 (MIT)

use std::collections::HashMap;

const SINGLE: &[(&str, &str)] = &[
    ("A", "ÀÁÂÃÄÅẤẮẲẴẶẦẰȂẢẠẨẪẬĀĂĄǍǺȀ"),
    ("AE", "ÆǼ"),
    ("C", "ÇḈĆĈĊČ"),
    ("E", "ÈÉÊËẾḖỀḔḜȆẺẼẸỂỄỆĒĔĖĘĚȄȨ"),
    ("I", "ÌÍÎÏḮȊỈỊĨĪĬĮİǏȈ"),
    ("D", "ÐĎĐḐ"),
    ("N", "ÑŃŅŇǸ"),
    ("O", "ÒÓÔÕÖØỐṌṒȎỎỌỔỖỘỜỞỠỚỢŌŎŐƠǑǾỒṐȌ"),
    ("U", "ÙÚÛÜỦỤỬỮỰŨŪŬŮŰŲȖƯǓǕǗǙǛỨṸỪȔ"),
    ("Y", "ÝŶŸỲ"),
    ("a", "àáâãäåấắẳẵặầằȃảạẩẫậāăąǎǻȁ"),
    ("ae", "æǽ"),
    ("c", "çḉćĉċč"),
    ("e", "èéêëếḗềḕḝȇẻẽẹểễệēĕėęěȅȩ"),
    ("i", "ìíîïḯȋỉịĩīĭįıǐȉ"),
    ("d", "ðďđḑ"),
    ("n", "ñńņňŉǹ"),
    ("o", "òóôõöøốṍṓȏỏọổỗộờởỡớợōŏőơǒǿồṑȍ"),
    ("u", "ùúûüủụửữựũūŭůűųȗưǔǖǘǚǜứṹừȕ"),
    ("y", "ýÿŷỳ"),
    ("G", "ĜǴĞĠĢǦ"),
    ("g", "ĝǵğġģǧ"),
    ("H", "ĤĦḪȞḨ"),
    ("h", "ĥħḫȟḩ"),
    ("IJ", "Ĳ"),
    ("ij", "ĳ"),
    ("J", "Ĵ"),
    ("j", "ĵǰ"),
    ("K", "ĶḰǨ"),
    ("k", "ķḱǩ"),
    ("L", "ĹĻĽĿ"),
    ("l", "ĺļľŀŁł"),
    ("M", "Ḿ"),
    ("m", "ḿ"),
    ("OE", "Œ"),
    ("oe", "œ"),
    ("R", "ŔŖŘȒȐ"),
    ("r", "ŕŗřȓȑ"),
    ("S", "ŚŜŞȘŠṤṦ"),
    ("s", "śŝșşšſṥṧ"),
    ("T", "ŢȚŤŦ"),
    ("t", "ţțťŧ"),
    ("W", "ŴẂẀ"),
    ("w", "ŵẃẁ"),
    ("Z", "ŹŻŽ"),
    ("z", "źżž"),
    ("f", "ƒ"),
    ("TH", "Þ"),
    ("th", "þ"),
    ("P", "Ṕ"),
    ("p", "ṕ"),
    ("Г", "Ѓ"),
    ("г", "ѓ"),
    ("К", "Ќ"),
    ("к", "ќ"),
    ("и", "й"),
    ("И", "Й"),
    ("е", "ё"),
    ("Е", "Ё"),
];
/// A combining mark, the letters it is taken from, and what they become.
const MARKED: &[(char, &str, &str)] = &[
    ('\u{306}', "CcKkMmNnPpRrTtVvXxYy", "CcKkMmNnPpRrTtVvXxYy"),
    ('\u{301}', "Xx", "Xx"),
    ('\u{30b}', "AaEeIi", "AaEeIi"),
    ('\u{30c}', "BbFfJMmPpQqVvWwXxYy", "BbFfJMmPpQqVvWwXxYy"),
    ('\u{327}', "AaBbƐɛIiƗɨMmOoQqUuXxZz", "AaBbEeIiIiMmOoQqUuXxZz"),
];

/// `Čapek` as `Capek`. The text is composed (NFC).
pub fn remove_accents(text: &str) -> String {
    thread_local! {
        static PLAIN: HashMap<char, &'static str> =
            SINGLE.iter().flat_map(|(plain, letters)| letters.chars().map(|letter| (letter, *plain))).collect();
    }
    if text.is_ascii() {
        return text.to_owned();
    }
    let marked = |letter: char, mark: char| {
        let (_, letters, plain) = MARKED.iter().find(|(known, ..)| *known == mark)?;
        letters.chars().zip(plain.chars()).find(|(known, _)| *known == letter).map(|(_, plain)| plain)
    };
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(letter) = rest.next() {
        if let Some(found) = rest.peek().and_then(|mark| marked(letter, *mark)) {
            rest.next();
            plain.push(found);
        } else {
            match PLAIN.with(|all| all.get(&letter).copied()) {
                Some(found) => plain.push_str(found),
                None => plain.push(letter),
            }
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_package_does() {
        for (from, to) in TEXTS {
            assert_eq!(remove_accents(from), *to);
        }
    }
    const TEXTS: &[(&str, &str)] = &[
        ("Čapek Ærø Straße", "Capek AEro Straße"),
        ("Ɛ̧ M̧ x̧ Ê̌ Č̣ Ř̩", "E M x Ě C̣ R̩"),
        ("łódź Ёлка й", "lodz Елка и"),
        ("Ǽ þ Đ ﬀ 日本 a", "AE th D ﬀ 日本 a"),
    ];
}
