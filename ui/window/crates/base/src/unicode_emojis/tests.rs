// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

fn found(text: &str) -> Vec<(usize, usize, Option<&'static str>)> {
    unicode_emojis().match_surrogates(text, 0).into_iter().map(|m| (m.start, m.end, m.name)).collect()
}

#[test]
fn finds_the_longest_emoji() {
    assert_eq!(found("a😀b"), [(1, 5, Some("grinning"))]);
    assert_eq!(found("👋🏻"), [(0, 8, Some("waving_hand::skin-tone-1"))]);
    assert_eq!(found("1 1️⃣ 1⃣"), [(2, 9, Some("one")), (10, 14, Some("one"))]);
    assert_eq!(found("no 1 # * emoji"), []);
}

#[test]
fn flags_are_pairs() {
    let text = "🇩🇰🇽🇽";
    let pairs = found(text);
    assert_eq!(pairs[0], (0, 8, Some("flag_dk")));
    assert_eq!(pairs.len(), 3, "a flag that does not exist is two letters: {pairs:?}");
    assert!(UnicodeEmojis::is_inside_regional_indicator_pair(text, 4));
    assert!(!UnicodeEmojis::is_inside_regional_indicator_pair(text, 8));
}

#[test]
fn names_shortcuts_and_shortcodes() {
    let emojis = unicode_emojis();
    assert_eq!(emojis.find_by_shortcode_name("cheery"), None);
    assert_eq!(emojis.find_by_name("cheery").map(|e| e.unique_name), Some("grinning"));
    assert_eq!(emojis.find_with_skin_tone("wave", "🏿").map(|e| e.surrogates), Some("👋🏿"));
    assert_eq!(emojis.display_name("👋🏿").as_deref(), Some("waving hand: dark skin tone"));
    assert_eq!(emojis.surrogate_text_to_shortcodes("hi 👋🏿!"), "hi :waving_hand::skin-tone-5:!");
    assert_eq!(emojis.shortcode_text_to_surrogates(":wave::skin-tone-5: you"), "👋🏿 you");
    assert_eq!(shortcode_prefix(":a::skin-tone-1"), Some("a"));
    assert_eq!(shortcode_prefix(": a:"), None);
    assert_eq!(to_code_points("👋🏻"), "1f44b-1f3fb");
    assert_eq!(to_code_points("❤️"), "2764");
}

/// Writes everything the table says, to compare with the TypeScript's answers:
/// `EMOJI_DUMP=/tmp/a cargo test -p base dump -- --ignored`.
#[test]
#[ignore]
fn dump() {
    let emojis = unicode_emojis();
    let mut out = Vec::new();
    for (name, emoji) in &emojis.by_name {
        let code = emojis.by_shortcode.contains_key(name);
        out.push(format!("name {name} {} {} {} {code} {} {:?}", emoji.name, emoji.unique_name, emoji.surrogates, emoji.index, emoji.skin_tone_index));
    }
    out.extend(emojis.surrogate_by_name.iter().map(|(name, s)| format!("surrogate {name} {s}")));
    for (s, name) in &emojis.name_by_surrogate {
        let shown = emojis.display_name(s);
        out.push(format!("of {s} {name} {} {} {}", emojis.surrogate_name(s).unwrap_or("-"), shown.as_deref().unwrap_or("-"), to_code_points(s)));
    }
    out.sort();
    let all: Vec<&str> = emojis.all().iter().flat_map(|e| std::iter::once(e.surrogates)).collect();
    let mut texts = vec![all.concat(), all.join("1"), "🇽🇽🇩🇰🇽 ©️™ 1️⃣2⃣#️⃣ 👩‍❤️‍👩👁️‍🗨️👁‍🗨🦰x🏻".to_owned()];
    let mut skins: Vec<&str> = emojis.name_by_surrogate.keys().map(|k| &**k).collect();
    skins.sort_by_key(|s| s.encode_utf16().collect::<Vec<_>>());
    texts.push(skins.concat());
    texts.push(skins.join("\u{FE0F}"));
    for text in texts {
        let (mut byte, mut unit) = (0, 0);
        for m in emojis.match_surrogates(&text, 0) {
            let start = unit + text[byte..m.start].encode_utf16().count();
            unit = start + text[m.start..m.end].encode_utf16().count();
            byte = m.end;
            out.push(format!("match {start} {unit} {}", m.name.unwrap_or("-")));
        }
        out.push(emojis.surrogate_text_to_shortcodes(&text));
    }
    std::fs::write(std::env::var("EMOJI_DUMP").unwrap(), out.join("\n") + "\n").unwrap();
}
