// SPDX-License-Identifier: AGPL-3.0-or-later

//! Text as JavaScript counts it: in UTF-16 units. Lengths that are shown,
//! limited or sent, and positions the browser gives, are in these.

pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The place in the text (in bytes) of a UTF-16 position. Beyond the end it is
/// the end; inside a pair it is the start of that character.
pub fn byte_of_utf16(text: &str, at: usize) -> usize {
    let mut units = 0;
    for (byte, c) in text.char_indices() {
        units += c.len_utf16();
        if units > at {
            return byte;
        }
    }
    text.len()
}

/// The UTF-16 position of a place in bytes, which must be the start of a character.
pub fn utf16_of_byte(text: &str, byte: usize) -> usize {
    utf16_len(text.get(..byte).unwrap_or(text))
}

/// `text.slice(from, to)` with positions from the start; never cuts a character in two.
pub fn utf16_slice(text: &str, from: usize, to: usize) -> &str {
    let (from, to) = (byte_of_utf16(text, from), byte_of_utf16(text, to));
    if from < to {
        &text[from..to]
    } else {
        ""
    }
}

/// At most `most` units of the start.
pub fn utf16_truncate(text: &str, most: usize) -> &str {
    utf16_slice(text, 0, most)
}

/// `encodeURIComponent`
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `decodeURIComponent`; `None` where that would throw.
pub fn decode_uri_component(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let digits = [bytes.next()?, bytes.next()?].map(|digit| (digit as char).to_digit(16));
            out.push((digits[0]? * 16 + digits[1]?) as u8);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_like_javascript() {
        let text = "a😀é";
        assert_eq!(utf16_len(text), 4);
        assert_eq!([0, 1, 2, 3, 4, 9].map(|at| byte_of_utf16(text, at)), [0, 1, 1, 5, 7, 7]);
        assert_eq!(utf16_of_byte(text, 5), 3);
        assert_eq!(utf16_slice(text, 1, 3), "😀");
        assert_eq!(utf16_slice(text, 3, 1), "");
        assert_eq!(utf16_truncate(text, 2), "a");
    }

    #[test]
    fn uri_components() {
        assert_eq!(encode_uri_component("a b/é'"), "a%20b%2F%C3%A9'");
        assert_eq!(decode_uri_component("a%20b%2F%C3%A9'").as_deref(), Some("a b/é'"));
        assert_eq!((decode_uri_component("%"), decode_uri_component("%FF"), decode_uri_component("%+1")), (None, None, None));
    }
}
