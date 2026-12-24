// SPDX-License-Identifier: AGPL-3.0-or-later

//! No text from somebody else may stop the window.

use base::random_text::survives;
use base::text::{byte_of_utf16, decode_uri_component, encode_uri_component, utf16_len, utf16_of_byte, utf16_slice, utf16_truncate};
use base::unicode_emojis::{shortcode_prefix, to_code_points, unicode_emojis, UnicodeEmojis};
use base::wire::When;

#[test]
fn emojis_in_any_text() {
    const PIECES: &[&str] = &[":smile:", ":thumbsup::skin-tone-3:", "::skin-tone-9:", "::skin-tone-", ":", "👍", "👍🏽", "🏽", "❤", "❤️", "#️⃣", "1️⃣", "🏴󠁧󠁢󠁥󠁮󠁧󠁿", "👩‍❤️‍💋‍👨", ":)", ":-(", "<3", "D:", ":flag_dk:", ":+1:"];
    let emojis = unicode_emojis();
    survives(3_000, PIECES, 12, |text, random| {
        to_code_points(text);
        shortcode_prefix(text);
        emojis.emoticon_prefix(text);
        emojis.normalize_name_to_surrogate(text);
        emojis.shortcode_text_to_surrogates(text);
        emojis.surrogate_text_to_shortcodes(text);
        let at = byte_of_utf16(text, random.below(utf16_len(text) + 3));
        UnicodeEmojis::is_inside_regional_indicator_pair(text, at);
        emojis.match_surrogates(text, at);
    });
}

#[test]
fn places_in_any_text() {
    survives(3_000, &["%", "%C3%A6", "%E4%B8", "%FF", "%zz", "a/b?c"], 12, |text, random| {
        let (from, to) = (random.below(utf16_len(text) + 3), random.below(utf16_len(text) + 3));
        utf16_slice(text, from, to);
        utf16_truncate(text, to);
        utf16_of_byte(text, byte_of_utf16(text, from));
        assert_eq!(decode_uri_component(&encode_uri_component(text)).as_deref(), Some(text));
        decode_uri_component(text);
    });
}

#[test]
fn any_time() {
    const PIECES: &[&str] = &["2026-12-23", "T", "22:36:31", ".123456", "Z", "+01:00", "-", "+", "99999999999999999999", "0000-13-32", ":", "2026-12-23T22:36", "2026-12-23T22:36:31.1"];
    survives(3_000, PIECES, 5, |text, _| {
        if let Some(time) = When::parse(text) {
            time.iso();
        }
    });
}
